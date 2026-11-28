"""Chaîne de transcription : VAD / diarisation -> Whisper par tour de parole.

Stratégie pour le mélange de langues (« franglais ») :
on découpe d'abord l'audio en tours de parole (pyannote si diarisation, sinon Silero VAD),
puis chaque tour (≤ 30 s) est transcrit séparément par Whisper avec détection automatique de la
langue. La langue est donc ré-estimée à chaque prise de parole, et Whisper large-v3 conserve
les mots anglais insérés dans une phrase française. Le VAD évite aussi les hallucinations
classiques de Whisper sur les longs silences.
"""

from __future__ import annotations

import logging
import os
import re
import subprocess
from dataclasses import dataclass
from typing import Callable, Optional

import numpy as np
import torch

log = logging.getLogger("transcriber")

SR = 16_000
Progress = Callable[[float, str], None]

# Phrases fantômes fréquentes de Whisper sur du silence ou du bruit.
HALLUCINATIONS = re.compile(
    r"(sous-titr|amara\.org|merci d'avoir regard|thanks? for watching|abonnez-vous|"
    r"subtitles by|transcribed by|♪)",
    re.IGNORECASE,
)


def lang_code(lang: Optional[str]) -> Optional[str]:
    """« french » -> « fr » (la pipeline Whisper renvoie le nom complet)."""
    if not lang:
        return None
    lang = lang.strip("<|>").lower()
    try:
        from transformers.models.whisper.tokenization_whisper import TO_LANGUAGE_CODE

        return TO_LANGUAGE_CODE.get(lang, lang)
    except Exception:
        return lang


def device_info() -> tuple[str, str]:
    """(device torch, description lisible)."""
    if torch.cuda.is_available():
        name = torch.cuda.get_device_name(0)
        backend = "ROCm" if getattr(torch.version, "hip", None) else "CUDA"
        return "cuda", f"{name} ({backend})"
    return "cpu", "CPU"


def load_audio(path: str) -> np.ndarray:
    """Décode n'importe quel fichier audio en mono float32 16 kHz."""
    try:
        import soundfile as sf
        from scipy.signal import resample_poly

        data, sr = sf.read(path, dtype="float32", always_2d=True)
        mono = data.mean(axis=1)
        if sr != SR:
            g = np.gcd(sr, SR)
            mono = resample_poly(mono, SR // g, sr // g).astype(np.float32)
        return mono
    except Exception as e:  # format non géré par libsndfile -> ffmpeg
        log.info("soundfile a échoué (%s), essai avec ffmpeg", e)
        out = subprocess.run(
            ["ffmpeg", "-nostdin", "-i", path, "-f", "s16le", "-ac", "1", "-ar", str(SR), "-"],
            capture_output=True,
            check=True,
        ).stdout
        return np.frombuffer(out, np.int16).astype(np.float32) / 32768.0


@dataclass
class Region:
    start: float
    end: float
    speaker: Optional[str]


def merge_regions(regions: list[Region], max_gap: float = 1.0, max_len: float = 28.0) -> list[Region]:
    """Fusionne les régions consécutives d'un même locuteur (pause courte, durée ≤ max_len)."""
    out: list[Region] = []
    for r in sorted(regions, key=lambda r: r.start):
        if r.end - r.start < 0.2:
            continue
        p = out[-1] if out else None
        if p and p.speaker == r.speaker and r.start - p.end <= max_gap and r.end - p.start <= max_len:
            p.end = max(p.end, r.end)
        else:
            out.append(Region(r.start, r.end, r.speaker))
    return out


class Pipeline:
    def __init__(self) -> None:
        self.device, self.device_name = device_info()
        self.dtype = torch.float16 if self.device == "cuda" else torch.float32
        self.model_name = os.environ.get("WHISPER_MODEL", "openai/whisper-large-v3")
        self.diar_model = os.environ.get("DIARIZATION_MODEL", "pyannote/speaker-diarization-3.1")
        self.hf_token = os.environ.get("HF_TOKEN") or None
        self.batch_size = int(os.environ.get("BATCH_SIZE", "8"))
        self.asr = None
        self.vad = None
        self.diar = None
        self.diar_error: Optional[str] = None

    # ------------------------------------------------------------ chargement

    def load(self) -> None:
        from transformers import AutoModelForSpeechSeq2Seq, AutoProcessor, pipeline

        log.info("Chargement de %s sur %s...", self.model_name, self.device_name)
        model = AutoModelForSpeechSeq2Seq.from_pretrained(
            self.model_name, torch_dtype=self.dtype, low_cpu_mem_usage=True, use_safetensors=True
        ).to(self.device)
        processor = AutoProcessor.from_pretrained(self.model_name)
        self.asr = pipeline(
            "automatic-speech-recognition",
            model=model,
            tokenizer=processor.tokenizer,
            feature_extractor=processor.feature_extractor,
            torch_dtype=self.dtype,
            device=self.device,
        )

        from silero_vad import load_silero_vad

        self.vad = load_silero_vad()

        if not self.hf_token:
            self.diar_error = "HF_TOKEN absent : diarisation désactivée"
            log.warning(self.diar_error)
        else:
            try:
                from pyannote.audio import Pipeline as PyannotePipeline

                self.diar = PyannotePipeline.from_pretrained(self.diar_model, use_auth_token=self.hf_token)
                if self.diar is None:
                    raise RuntimeError("accès refusé (acceptez les conditions du modèle sur huggingface.co)")
                self.diar.to(torch.device(self.device))
            except Exception as e:
                self.diar = None
                self.diar_error = f"Diarisation indisponible : {e}"
                log.exception("Chargement pyannote impossible")
        log.info("Modèles prêts.")

    # ------------------------------------------------------------ étapes

    def speech_regions(self, audio: np.ndarray) -> list[Region]:
        from silero_vad import get_speech_timestamps

        ts = get_speech_timestamps(
            torch.from_numpy(audio),
            self.vad,
            sampling_rate=SR,
            return_seconds=True,
            min_silence_duration_ms=600,
            speech_pad_ms=200,
        )
        return [Region(float(t["start"]), float(t["end"]), None) for t in ts]

    def diarize(self, audio: np.ndarray, min_spk, max_spk, progress: Progress) -> list[Region]:
        kwargs = {}
        if min_spk:
            kwargs["min_speakers"] = int(min_spk)
        if max_spk:
            kwargs["max_speakers"] = int(max_spk)

        def hook(step_name, step_artifact, file=None, total=None, completed=None):
            if total and completed is not None:
                progress(0.05 + 0.3 * completed / total, f"diarisation ({step_name})")

        wave = {"waveform": torch.from_numpy(audio)[None, :], "sample_rate": SR}
        ann = self.diar(wave, hook=hook, **kwargs)
        ann = getattr(ann, "speaker_diarization", ann)  # compat pyannote 4
        return [Region(float(seg.start), float(seg.end), str(spk)) for seg, _, spk in ann.itertracks(yield_label=True)]

    def run(self, path: str, diarize: bool, min_spk=None, max_spk=None, progress: Progress = lambda p, s: None):
        if self.asr is None:
            progress(0.0, "chargement des modèles")
            self.load()
        progress(0.02, "décodage audio")
        audio = load_audio(path)
        duration = len(audio) / SR

        if diarize and self.diar is not None:
            progress(0.05, "diarisation")
            regions = self.diarize(audio, min_spk, max_spk, progress)
        else:
            progress(0.05, "détection de la parole")
            regions = self.speech_regions(audio)
        regions = merge_regions(regions)
        log.info("%s : %.0f s d'audio, %d tours de parole", os.path.basename(path), duration, len(regions))

        segments = []
        total = max(1, len(regions))
        for i in range(0, len(regions), self.batch_size):
            batch = regions[i : i + self.batch_size]
            arrays = [audio[int(r.start * SR) : int(r.end * SR)] for r in batch]
            # Tours de parole <= 28 s : pas besoin de chunk_length_s. Décodage glouton explicite :
            # avec la config par défaut, transformers 4.57 part dans un beam search qui ne termine pas.
            outs = self.asr(
                arrays,
                batch_size=self.batch_size,
                return_timestamps=True,
                return_language=True,
                generate_kwargs={"task": "transcribe", "num_beams": 1},
            )
            for r, out in zip(batch, outs):
                for ch in out.get("chunks") or [{"timestamp": (0, None), "text": out.get("text", "")}]:
                    text = (ch.get("text") or "").strip()
                    if not text or HALLUCINATIONS.search(text):
                        continue
                    s, e = ch.get("timestamp") or (0, None)
                    start = r.start + (s or 0.0)
                    end = r.start + e if e is not None else r.end
                    segments.append(
                        {
                            "start": round(start, 2),
                            "end": round(min(end, r.end), 2),
                            "speaker": r.speaker,
                            "text": text,
                            "lang": lang_code(ch.get("language")),
                        }
                    )
            progress(0.35 + 0.65 * min(1.0, (i + len(batch)) / total), "transcription")

        langs = [s["lang"] for s in segments if s["lang"]]
        language = max(set(langs), key=langs.count) if langs else None
        return {"duration": duration, "language": language, "segments": segments}
