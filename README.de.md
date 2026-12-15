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
  <b>Kostenloses Sprachdiktat für Windows, 100 % lokal.</b><br>
  Tastenkürzel drücken, sprechen, und deine Worte erscheinen an der Cursorposition, in jeder App.
  Die Spracherkennung läuft mit Whisper komplett auf deinem PC, auch offline: deine Stimme verlässt
  nie deinen Rechner.<br>
  Nimmt außerdem deine Anrufe auf (Discord, Teams, Zoom, Google Meet) und transkribiert sie nach
  Sprechern, ebenfalls lokal. Ohne Abo, ohne Konto.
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
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total?cacheSeconds=600" alt="Downloads"></a>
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
- **Standardmäßig 100 % lokal**: whisper.cpp und ONNX Runtime sind in die App integriert. Die GPU wird
  genutzt, wenn vorhanden (Vulkan: NVIDIA, AMD, Intel), sonst die CPU.
- **Absturzsicher**: das Audio wird fortlaufend auf die Festplatte geschrieben. Nach einem Absturz
  wird die Aufnahme zur Wiederherstellung angeboten.
- **Folgt deinen Apps**: wird die aufgenommene Anwendung geschlossen und neu gestartet, läuft die
  Aufnahme weiter.
- **Dateien importieren**: eine Audio- oder Videodatei (MP3, WAV, M4A, FLAC, OGG, MP4, MKV...) wird
  zu einer Sitzung und wie eine Aufnahme transkribiert.
- **Einfache Ausgaben**: eine `mix.mp3`, eine MP3 pro Spur und eine `transcript.md` mit Zeitstempeln
  und umbenennbaren Sprechern.
- **Engine nach Wahl**: lokal oder eine Cloud-API (Deepgram, ElevenLabs, OpenAI) mit deinem eigenen,
  verschlüsselt gespeicherten Schlüssel.

Sitzungen werden in `Documents\Vocailo\<Datum>\` gespeichert (Ordner änderbar).

## Installation

Lade das Installationsprogramm aus dem [neuesten Release](https://github.com/mathis-emaille/vocailo/releases/latest) herunter.

| Datei | Größe | Für wen |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 MB | Windows: das Transkriptionsmodell wird bei der ersten Nutzung passend zur Hardware geladen |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 MB | Windows-Rechner ohne Internet: Whisper-Turbo- und Diarisierungsmodelle enthalten |
| `Vocailo_x.y.z_aarch64.dmg` | ~30 MB | macOS (Apple Silicon): Metal-GPU aktiv, Modelle werden bei der ersten Nutzung geladen |
| `Vocailo_x.y.z_aarch64-offline.dmg` | ~600 MB | macOS-Rechner ohne Internet: Whisper-Turbo- und Diarisierungsmodelle enthalten |

Voraussetzungen: Windows 10 (Version 2004) / Windows 11 oder macOS 14.2+ (Apple Silicon). Die App aktualisiert sich selbst.
Unter macOS (unsignierter Build): einmal `xattr -cr /Applications/Vocailo.app` nach dem Kopieren in Programme ausführen und Mikrofon, Systemaudio-Aufnahme sowie Bedienungshilfen (automatisches Einfügen) erlauben.

> [!IMPORTANT]
> Informiere die Teilnehmer vor der Aufnahme: in vielen Ländern ist das gesetzlich vorgeschrieben.
> Nutze ein Headset, sonst nimmt dein Mikrofon auch die anderen auf.

## Transkriptions-Engines

| Engine | Wo gerechnet wird | Diarisierung | Kosten |
|---|---|---|---|
| **Auf diesem PC** (Standard) | Dein Rechner | pyannote 3.0 + WeSpeaker | Kostenlos |
| Deepgram | Cloud | Nativ | Dein API-Schlüssel |
| ElevenLabs | Cloud | Nativ | Dein API-Schlüssel |
| OpenAI | Cloud | Nativ | Dein API-Schlüssel (max. 25 MB pro Spur) |

Experimentell: die Transkription kann auch auf deinem eigenen GPU-Server laufen ([Einrichtung](transcriber/README.md), auf Englisch).

### Auf diesem PC

Das Modell wird passend zur Hardware gewählt und kann in den Einstellungen geändert werden.

| Hardware | Modell | Download |
|---|---|---|
| Dedizierte GPU mit 6 GB oder mehr | Large v3 | 2,9 GB |
| Dedizierte GPU mit 3 bis 6 GB | Large v3 (komprimiert) | 1 GB |
| Integrierte GPU, kleine GPU oder CPU mit 8+ Threads | Large v3 Turbo | 547 MB |
| Schwache CPU | Small | 181 MB |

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
| macOS 14.2+ (Apple Silicon) | Unterstützt (Core Audio Process Taps, Metal-GPU, DMG) |

## FAQ

### Ist es eine kostenlose Alternative zu Wispr Flow oder der Spracheingabe von Windows?

Ja. Wie mit Wispr Flow diktierst du in jeder Anwendung, aber die Spracherkennung läuft auf deinem
PC: kostenlos, offline, und deine Stimme wird nie an einen Server gesendet. Anders als die
Windows-Spracheingabe (Win+H) funktioniert es mit Whisper komplett offline und versteht rund 100
Sprachen.

### Ist Vocailo kostenlos?

Ja. Vocailo ist kostenlos und Open Source (AGPL-3.0), ohne Konto, ohne Abo und ohne Nutzungslimit.

### Funktioniert es offline?

Ja. Diktat, Transkription und Sprechertrennung laufen mit whisper.cpp und ONNX Runtime auf deinem PC. Ein
Offline-Installer enthält die Modelle, nach der Installation wird nichts heruntergeladen.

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
[ONNX Runtime](https://onnxruntime.ai) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## Lizenz

Vocailo steht unter der [GNU AGPL-3.0](LICENSE). Du darfst es nutzen, verändern und weitergeben.
Jede veränderte Version, die du verbreitest oder als Netzwerkdienst betreibst, muss unter derselben
Lizenz mit ihrem Quellcode veröffentlicht werden.

Der Name und das Logo von Vocailo sind nicht von dieser Lizenz abgedeckt.
