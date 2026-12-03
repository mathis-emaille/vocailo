<p align="center">
  <img src="docs/assets/header.de.svg" alt="Vocailo: kostenloses Offline-Sprachdiktat und Anruftranskription für Windows, mit Whisper" width="100%">
</p>

<h1 align="center">Vocailo</h1>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <b>Deutsch</b> ·
  <a href="README.pt-BR.md">Português</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b>Kostenloses Offline-Sprachdiktat für Windows.</b><br>
  Tastenkürzel drücken, sprechen, und deine Worte erscheinen an der Cursorposition, in jeder App.
  Die Spracherkennung läuft mit Whisper auf deinem PC: deine Stimme verlässt nie deinen Rechner.<br>
  Nimmt außerdem deine Anrufe auf (Discord, Teams, Zoom, Google Meet) und transkribiert sie nach
  Sprechern. Ohne Abo, ohne Konto.
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest">Download</a> ·
  <a href="#sprachdiktat">Diktat</a> ·
  <a href="#anrufaufnahme">Anrufe</a> ·
  <a href="#aus-dem-quellcode-bauen">Bauen</a> ·
  <a href="docs/">Dokumentation</a> ·
  <a href="#unterstützen">Unterstützen</a>
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest"><img src="https://img.shields.io/github/v/release/mathis-emaille/vocailo?label=release" alt="Latest release"></a>
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License AGPL-3.0"></a>
  <a href="https://paypal.me/MathisEma"><img src="https://img.shields.io/badge/PayPal-Projekt%20unterst%C3%BCtzen-00457C?logo=paypal&logoColor=white" alt="Auf PayPal unterstützen"></a>
</p>

---

## Sprachdiktat

Schreibe E-Mails, Nachrichten, Dokumente oder Prompts mit deiner Stimme, in jeder Windows-Anwendung.

- **Überall**: Tastenkürzel drücken, sprechen, der Text wird an der Cursorposition eingefügt:
  Browser, Slack, Word, VS Code, ChatGPT...
- **Zwei Tastenkürzel**: halte `Ctrl+Shift+Space`, während du sprichst, oder drücke
  `Ctrl+Alt+Space` einmal zum Starten und einmal zum Beenden. `Esc` bricht ab. Beide sind änderbar.
- **Sofort Text**: Vocailo transkribiert, während du sprichst. Der Text erscheint, sobald du
  aufhörst, auch nach mehreren Minuten Diktat.
- **Privat**: die Spracherkennung läuft auf deinem PC. Deine Stimme wird nie ins Internet gesendet,
  und nichts wird pro Minute berechnet.
- **Genau**: Whisper kommt auch bei schnellem Sprechen mit, setzt Satzzeichen und versteht rund 100
  Sprachen, automatisch erkannt, auch gemischt in einem Satz.
- **Immer bereit**: Vocailo startet mit Windows, minimiert. Abschaltbar.
- **Lokaler Verlauf**: deine letzten Diktate bleiben auf deinem PC, zum erneuten Kopieren, und
  werden automatisch gelöscht (standardmäßig nach 3 Tagen).

## Anrufaufnahme

Nimm einen Anruf auf und erhalte ein Transkript, das zeigt, wer was gesagt hat.

- **Eine Spur pro Quelle**: dein Mikrofon und der Ton bestimmter Anwendungen (Discord, Teams, Zoom,
  Browser...) werden getrennt aufgenommen, ohne virtuelles Audiokabel.
- **Transkription nach Sprecher**: deine Spur wird "Ich" zugeordnet, andere Stimmen werden
  automatisch getrennt (Diarisierung). Sprache wird erkannt, gemischte Sprachen werden unterstützt.
- **Standardmäßig 100 % lokal**: whisper.cpp und sherpa-onnx sind in die App integriert. Die GPU wird
  genutzt, wenn vorhanden (Vulkan: NVIDIA, AMD, Intel), sonst die CPU.
- **Absturzsicher**: das Audio wird fortlaufend auf die Festplatte geschrieben. Nach einem Absturz
  wird die Aufnahme zur Wiederherstellung angeboten.
- **Folgt deinen Apps**: wird die aufgenommene Anwendung geschlossen und neu gestartet, läuft die
  Aufnahme weiter.
- **Einfache Ausgaben**: eine `mix.mp3`, eine MP3 pro Spur und eine `transcript.md` mit Zeitstempeln
  und umbenennbaren Sprechern.
- **Engine nach Wahl**: lokal, dein eigener GPU-Server oder eine Cloud-API (Deepgram, ElevenLabs,
  OpenAI) mit deinem eigenen, verschlüsselt gespeicherten Schlüssel.

## Installation

Lade das Installationsprogramm aus dem [neuesten Release](https://github.com/mathis-emaille/vocailo/releases/latest) herunter.

| Datei | Größe | Für wen |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 MB | Das Transkriptionsmodell wird bei der ersten Nutzung passend zur Hardware geladen |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 MB | Rechner ohne Internet: Whisper-Turbo-Modell enthalten |

Voraussetzungen: Windows 10 (Version 2004) oder Windows 11. Die App aktualisiert sich selbst.

> [!IMPORTANT]
> Informiere die Teilnehmer vor der Aufnahme: in vielen Ländern ist das gesetzlich vorgeschrieben.
> Nutze ein Headset, sonst nimmt dein Mikrofon auch die anderen auf.

## So funktioniert die Anrufaufnahme

```mermaid
flowchart LR
  A[Mikrofon] --> R[Recorder<br>fortlaufendes WAV]
  B[Anwendung] --> R
  R --> M[MP3 pro Spur + mix.mp3]
  M --> T{Engine}
  T --> L[Lokal<br>whisper.cpp + Diarisierung]
  T --> S[Eigener Server]
  T --> C[Cloud-API]
  L & S & C --> MD[transcript.md]
```

1. **Aufnahme**: unter Windows nimmt das WASAPI-*Process-Loopback* nur den Ton eines Prozesses und
   seiner Kindprozesse auf. Ausweichoption: der gesamte Systemton.
2. **Schreiben**: Mono-WAV mit 48 kHz, dessen Header jede Sekunde aktualisiert wird. Die Spuren
   bleiben synchron, Stille wird aufgefüllt.
3. **Abschluss**: beim Stoppen wird jede Spur und ein Mix als MP3 kodiert.
4. **Transkription**: Spracherkennung, Sprechertrennung, Whisper, dann chronologisches Zusammenführen
   aller Spuren in `transcript.md`.

Sitzungen werden in `Documents\Vocailo\<Datum>\` gespeichert (Ordner änderbar).

## Transkriptions-Engines

| Engine | Wo gerechnet wird | Diarisierung | Kosten |
|---|---|---|---|
| **Auf diesem PC** (Standard) | Dein Rechner | pyannote 3.0 + WeSpeaker | Kostenlos |
| Remote-Server | Dein GPU-Server (NVIDIA oder AMD) | pyannote 3.1 | Kostenlos |
| Deepgram | Cloud | Nativ | Dein API-Schlüssel |
| ElevenLabs | Cloud | Nativ | Dein API-Schlüssel |
| OpenAI | Cloud | Nativ | Dein API-Schlüssel (max. 25 MB pro Spur) |

### Auf diesem PC

Das Modell wird passend zur Hardware gewählt und kann in den Einstellungen geändert werden.

| Hardware | Modell | Download |
|---|---|---|
| Dedizierte GPU mit 6 GB oder mehr | Large v3 | 2,9 GB |
| Dedizierte GPU mit 3 bis 6 GB | Large v3 (komprimiert) | 1 GB |
| Integrierte GPU, kleine GPU oder CPU mit 8+ Threads | Large v3 Turbo | 547 MB |
| Schwache CPU | Small | 181 MB |

### Remote-Server (optional)

Um die Transkription auf einen Rechner mit GPU auszulagern, stellt der Ordner
[`transcriber/`](transcriber/) einen per Token geschützten Python-Dienst bereit (FastAPI,
Whisper large-v3, pyannote 3.1).

1. Erstelle ein Lese-Token auf [Hugging Face](https://huggingface.co/settings/tokens) und akzeptiere
   die Bedingungen von [speaker-diarization-3.1](https://huggingface.co/pyannote/speaker-diarization-3.1)
   und [segmentation-3.0](https://huggingface.co/pyannote/segmentation-3.0). Ohne dieses Token
   funktioniert die Transkription ohne Sprechertrennung.
2. Konfiguriere den Dienst:

   ```bash
   cd transcriber
   cp .env.example .env   # TRANSCRIBER_TOKEN=$(openssl rand -hex 32), HF_TOKEN=...
   ```

3. Starte ihn passend zu deiner GPU:

   | GPU | Befehl |
   |---|---|
   | AMD (ROCm, Linux) | `docker compose up -d --build` |
   | NVIDIA (Linux) | `docker build -f Dockerfile.cuda -t vocailo-transcriber . && docker run -d --gpus all --env-file .env -p 8765:8765 vocailo-transcriber` |
   | NVIDIA (Windows, ohne Docker) | `./setup-windows.ps1`, dann `./run-local.ps1` |

4. In Vocailo: *Einstellungen > Weitere Engines > Remote-Server*, `http://<server>:8765` und das
   Token eingeben, dann "Verbindung testen".

> [!WARNING]
> Außerhalb des lokalen Netzwerks den Dienst hinter einen HTTPS-Reverse-Proxy oder ein VPN stellen:
> sonst wird das Token im Klartext übertragen.

<details>
<summary>API des Dienstes</summary>

```
GET  /v1/health              -> { ok, device, model, loaded, diarization }
POST /v1/jobs  (multipart)   file, diarize, min_speakers?, max_speakers?  -> { id }
GET  /v1/jobs/{id}           -> { status: queued|running|done|error, progress, stage, result?, error? }
     result = { duration, language, segments: [{ start, end, speaker, text, lang }] }
```

</details>

## Aus dem Quellcode bauen

```
app/          Desktop-App (Tauri 2: Rust + React, TypeScript, Tailwind)
transcriber/  Optionaler Transkriptionsdienst (Python, FastAPI)
docs/         Technische Dokumentation (auf Französisch)
```

Voraussetzungen (Windows): Rust (MSVC-Toolchain), Node 20+, Visual Studio mit C++-Werkzeugen und
libclang für bindgen. Für den GPU-Build: das [Vulkan SDK](https://vulkan.lunarg.com/sdk/home).
Rechnerspezifische Pfade werden in `app/src-tauri/.cargo/config.toml` eingestellt.

```powershell
cd app
npm install
npm run tauri dev     # Entwicklung, CPU
npm run dev:gpu       # Entwicklung, GPU (Vulkan)
npm run tauri build   # NSIS-Installer
```

Details, Tests ohne Oberfläche und bekannte Fallstricke: [`docs/build-and-release.md`](docs/build-and-release.md)
und [`docs/gotchas.md`](docs/gotchas.md).

## Plattformen

| System | Status |
|---|---|
| Windows 10 2004+ / 11 | Unterstützt |
| Linux (PulseAudio, PipeWire) | Aufnahme geschrieben, noch nicht gebaut oder getestet |
| macOS | Noch nicht unterstützt |

## FAQ

### Ist es eine kostenlose Alternative zu Wispr Flow oder der Spracheingabe von Windows?

Ja. Wie mit Wispr Flow diktierst du in jeder Anwendung, aber die Spracherkennung läuft auf deinem
PC: kostenlos, offline, und deine Stimme wird nie an einen Server gesendet. Anders als die
Windows-Spracheingabe (Win+H) funktioniert es mit Whisper komplett offline und versteht rund 100
Sprachen.

### Ist Vocailo kostenlos?

Ja. Vocailo ist kostenlos und Open Source (AGPL-3.0), ohne Konto, ohne Abo und ohne Nutzungslimit.

### Funktioniert es offline?

Ja. Diktat, Transkription und Sprechertrennung laufen mit whisper.cpp und sherpa-onnx auf deinem PC. Ein
Offline-Installer enthält das Modell, nach der Installation wird nichts heruntergeladen.

### Kann es Anrufe in Discord, Teams, Zoom oder Google Meet aufnehmen?

Ja. Vocailo nimmt den Ton jeder Windows-Anwendung auf, ohne virtuelles Audiokabel und ohne Bot im
Anruf. Dein Mikrofon und jede Anwendung landen auf getrennten Spuren.

### Welche Sprachen werden unterstützt?

Alle Sprachen von Whisper (rund 100), automatisch erkannt, auch in Anrufen mit mehreren Sprachen.

### Ist es eine Alternative zu Otter, Fireflies oder Krisp?

Zum Aufnehmen und Transkribieren von Anrufen ja, mit einem Unterschied: alles bleibt auf deinem
Rechner.

### Werden meine Daten gesammelt?

Nur eine kleine, abschaltbare Nutzungsstatistik, die zeigen soll, ob die App wirklich genutzt wird.
Vocailo sendet zweimal täglich die App-Version, die Sprache der
Oberfläche und eine zufällige ID, die bei der Installation erzeugt wird. Nichts über deine
Aufnahmen, Transkripte oder dein Konto, und es wird keine IP-Adresse gespeichert.
Abschalten: Einstellungen > Nutzungsstatistik.

## Mitwirken

Issues und Pull Requests sind willkommen. Starte mit [`docs/architecture.md`](docs/architecture.md)
für einen Überblick über den Code und [`docs/ideas.md`](docs/ideas.md) für laufende Ideen
(Mehrspur-Discord-Bot, Zusammenfassungen, Entfernung des Mikrofon-Echos).

## Unterstützen

Vocailo ist kostenlos und Open Source. Wenn es dir Zeit spart, kannst du die Entwicklung auf
[PayPal](https://paypal.me/MathisEma) unterstützen. Danke!

## Danksagungen

[whisper.cpp](https://github.com/ggerganov/whisper.cpp) ·
[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## Lizenz

Vocailo steht unter der [GNU AGPL-3.0](LICENSE). Du darfst es nutzen, verändern und weitergeben.
Jede veränderte Version, die du verbreitest oder als Netzwerkdienst betreibst, muss unter derselben
Lizenz mit ihrem Quellcode veröffentlicht werden.

Der Name und das Logo von Vocailo sind nicht von dieser Lizenz abgedeckt.
