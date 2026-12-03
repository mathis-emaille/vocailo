# Remote transcription server (experimental)

Vocailo transcribes on your PC by default, and that is the recommended setup. This optional service
moves transcription to another machine with a GPU. It is experimental and has not been tested with
recent versions of the app.

The service is protected by a token and uses FastAPI, Whisper large-v3 and pyannote 3.1.

## Setup

1. Create a read token on [Hugging Face](https://huggingface.co/settings/tokens) and accept the terms
   of [speaker-diarization-3.1](https://huggingface.co/pyannote/speaker-diarization-3.1) and
   [segmentation-3.0](https://huggingface.co/pyannote/segmentation-3.0). Without this token,
   transcription works without speaker separation.
2. Configure the service, from this folder:

   ```bash
   cp .env.example .env   # TRANSCRIBER_TOKEN=$(openssl rand -hex 32), HF_TOKEN=...
   ```

3. Start it for your GPU:

   | GPU | Command |
   |---|---|
   | AMD (ROCm, Linux) | `docker compose up -d --build` |
   | NVIDIA (Linux) | `docker build -f Dockerfile.cuda -t vocailo-transcriber . && docker run -d --gpus all --env-file .env -p 8765:8765 vocailo-transcriber` |
   | NVIDIA (Windows, no Docker) | `./setup-windows.ps1` then `./run-local.ps1` |

4. In Vocailo: *Settings > Other engines > Remote server*, enter `http://<server>:8765` and the
   token, then "Test connection".

> [!WARNING]
> Outside your local network, put the service behind an HTTPS reverse proxy or a VPN: otherwise the
> token travels in clear text.

## API

```
GET  /v1/health              -> { ok, device, model, loaded, diarization }
POST /v1/jobs  (multipart)   file, diarize, min_speakers?, max_speakers?  -> { id }
GET  /v1/jobs/{id}           -> { status: queued|running|done|error, progress, stage, result?, error? }
     result = { duration, language, segments: [{ start, end, speaker, text, lang }] }
```

