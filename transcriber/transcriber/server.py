"""Service HTTP de transcription.

Variables d'environnement :
  HOST / PORT            écoute (défaut 127.0.0.1:8765 ; 0.0.0.0 dans Docker)
  TRANSCRIBER_TOKEN      si défini, exige « Authorization: Bearer <token> »
  HF_TOKEN               jeton Hugging Face (requis pour la diarisation pyannote)
  WHISPER_MODEL          défaut openai/whisper-large-v3 (ou openai/whisper-large-v3-turbo, plus rapide)
  DIARIZATION_MODEL      défaut pyannote/speaker-diarization-3.1
  BATCH_SIZE             défaut 8
  PRELOAD                1 (défaut) = charge les modèles au démarrage
"""

from __future__ import annotations

import logging
import os
import queue
import shutil
import tempfile
import threading
import time
import traceback
import uuid
from typing import Optional

import uvicorn
from fastapi import Depends, FastAPI, File, Form, Header, HTTPException, UploadFile

from .pipeline import Pipeline

logging.basicConfig(level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")
log = logging.getLogger("transcriber")

TOKEN = os.environ.get("TRANSCRIBER_TOKEN", "").strip()
TMP = tempfile.mkdtemp(prefix="vocailo-")

app = FastAPI(title="Vocailo transcriber")
pipe = Pipeline()
jobs: dict[str, dict] = {}
jobs_lock = threading.Lock()
work: "queue.Queue[str]" = queue.Queue()
load_lock = threading.Lock()


def auth(authorization: Optional[str] = Header(default=None)) -> None:
    if TOKEN and authorization != f"Bearer {TOKEN}":
        raise HTTPException(status_code=401, detail="Jeton invalide")


def update(job_id: str, **kw) -> None:
    with jobs_lock:
        jobs[job_id].update(kw)


def ensure_loaded() -> None:
    with load_lock:
        if pipe.asr is None:
            pipe.load()


def worker() -> None:
    """Un seul worker : le GPU traite les tâches l'une après l'autre."""
    while True:
        job_id = work.get()
        job = jobs.get(job_id)
        if job is None:
            continue
        try:
            update(job_id, status="running", stage="chargement des modèles")
            ensure_loaded()
            result = pipe.run(
                job["path"],
                diarize=job["diarize"],
                min_spk=job["min_speakers"],
                max_spk=job["max_speakers"],
                progress=lambda p, s: update(job_id, progress=round(p, 3), stage=s),
            )
            update(job_id, status="done", progress=1.0, stage="terminé", result=result, finished=time.time())
        except Exception as e:
            log.error("Tâche %s en échec :\n%s", job_id, traceback.format_exc())
            update(job_id, status="error", error=str(e), finished=time.time())
        finally:
            try:
                os.remove(job["path"])
            except OSError:
                pass
            cleanup()


def cleanup() -> None:
    """Oublie les tâches terminées depuis plus d'une heure."""
    limit = time.time() - 3600
    with jobs_lock:
        for k in [k for k, j in jobs.items() if j.get("finished", time.time()) < limit]:
            del jobs[k]


@app.get("/v1/health", dependencies=[Depends(auth)])
def health():
    return {
        "ok": True,
        "device": pipe.device_name,
        "model": pipe.model_name,
        "loaded": pipe.asr is not None,
        "diarization": pipe.diar is not None if pipe.asr is not None else bool(pipe.hf_token),
        "diarization_error": pipe.diar_error,
        "queue": work.qsize(),
    }


@app.post("/v1/jobs", dependencies=[Depends(auth)])
def create_job(
    file: UploadFile = File(...),
    diarize: bool = Form(True),
    min_speakers: Optional[int] = Form(None),
    max_speakers: Optional[int] = Form(None),
):
    job_id = uuid.uuid4().hex
    suffix = os.path.splitext(file.filename or "")[1] or ".mp3"
    path = os.path.join(TMP, job_id + suffix)
    with open(path, "wb") as f:
        shutil.copyfileobj(file.file, f)
    with jobs_lock:
        jobs[job_id] = {
            "status": "queued",
            "progress": 0.0,
            "stage": "en file d'attente",
            "path": path,
            "diarize": diarize,
            "min_speakers": min_speakers,
            "max_speakers": max_speakers,
        }
    work.put(job_id)
    return {"id": job_id}


@app.get("/v1/jobs/{job_id}", dependencies=[Depends(auth)])
def get_job(job_id: str):
    with jobs_lock:
        job = jobs.get(job_id)
        if job is None:
            raise HTTPException(status_code=404, detail="Tâche inconnue")
        return {k: v for k, v in job.items() if k not in ("path",)}


def main() -> None:
    threading.Thread(target=worker, daemon=True).start()
    if os.environ.get("PRELOAD", "1") == "1":
        threading.Thread(target=ensure_loaded, daemon=True).start()
    host = os.environ.get("HOST", "127.0.0.1")
    port = int(os.environ.get("PORT", "8765"))
    if host not in ("127.0.0.1", "localhost") and not TOKEN:
        log.warning("Service exposé sur %s sans TRANSCRIBER_TOKEN : n'importe qui peut l'utiliser !", host)
    uvicorn.run(app, host=host, port=port, log_level="info")


if __name__ == "__main__":
    main()
