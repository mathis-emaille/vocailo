<p align="center">
  <img src="docs/assets/header.es.svg" alt="Vocailo: dictado por voz gratis y sin conexión, y transcripción de llamadas para Windows, con Whisper" width="100%">
</p>

<h1 align="center">Vocailo</h1>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.fr.md">Français</a> ·
  <b>Español</b> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português</a> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b>Dictado por voz gratis y sin conexión para Windows.</b><br>
  Pulsa un atajo, habla y tus palabras aparecen donde está el cursor, en cualquier aplicación. El
  reconocimiento de voz se ejecuta en tu PC con Whisper: tu voz nunca sale de tu ordenador.<br>
  También graba tus llamadas (Discord, Teams, Zoom, Google Meet) y las transcribe por hablante.
  Sin suscripción, sin cuenta.
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest">Descargar</a> ·
  <a href="#dictado-por-voz">Dictado</a> ·
  <a href="#grabación-de-llamadas">Llamadas</a> ·
  <a href="#compilar-desde-el-código-fuente">Compilar</a> ·
  <a href="docs/">Documentación</a> ·
  <a href="#apoyar">Apoyar</a>
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest"><img src="https://img.shields.io/github/v/release/mathis-emaille/vocailo?label=release" alt="Latest release"></a>
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License AGPL-3.0"></a>
  <a href="https://paypal.me/MathisEma"><img src="https://img.shields.io/badge/PayPal-Apoyar%20el%20proyecto-00457C?logo=paypal&logoColor=white" alt="Apoyar en PayPal"></a>
</p>

---

## Dictado por voz

Escribe correos, mensajes, documentos o prompts con la voz, en cualquier aplicación de Windows.

- **En todas partes**: pulsa el atajo, habla y el texto se pega donde está el cursor: navegador,
  Slack, Word, VS Code, ChatGPT...
- **Dos atajos**: mantén `Ctrl+Shift+Space` mientras hablas, o pulsa `Ctrl+Alt+Space` una vez para
  empezar y otra para terminar. `Esc` cancela. Ambos se pueden cambiar.
- **Texto al instante**: Vocailo transcribe mientras hablas, así el texto aparece en cuanto paras,
  incluso tras varios minutos de dictado.
- **Privado**: el reconocimiento de voz se ejecuta en tu PC. Tu voz nunca se envía a internet y no
  se paga por minuto.
- **Preciso**: Whisper sigue un habla rápida, añade la puntuación y entiende unos 100 idiomas,
  detectados automáticamente, incluso mezclados en una frase.
- **Siempre listo**: Vocailo se inicia con Windows, minimizado. Se puede desactivar.
- **Historial local**: tus dictados recientes se quedan en tu PC, listos para copiarlos de nuevo, y
  se borran automáticamente (a los 3 días por defecto).

## Grabación de llamadas

Graba una llamada y obtén una transcripción que muestra quién dijo qué.

- **Una pista por fuente**: tu micrófono y el audio de aplicaciones concretas (Discord, Teams, Zoom,
  navegador...) se graban por separado, sin cable de audio virtual.
- **Transcripción por hablante**: tu pista se atribuye a "Yo", las demás voces se separan
  automáticamente (diarización). Idioma detectado, se admite la mezcla de idiomas.
- **100 % local por defecto**: whisper.cpp y sherpa-onnx están integrados en la aplicación. Se usa
  la GPU si está disponible (Vulkan: NVIDIA, AMD, Intel), si no, el procesador.
- **Resistente a fallos**: el audio se escribe en disco de forma continua. Tras un cierre inesperado,
  se ofrece recuperar la grabación.
- **Sigue a tus aplicaciones**: si la aplicación grabada se cierra y se vuelve a abrir, la captura continúa.
- **Salidas sencillas**: un `mix.mp3`, un MP3 por pista y un `transcript.md` con marcas de tiempo y
  hablantes renombrables.
- **Motor a elegir**: local, tu propio servidor GPU o una API en la nube (Deepgram, ElevenLabs,
  OpenAI) con tu clave, guardada cifrada.

## Instalación

Descarga el instalador desde la [última versión](https://github.com/mathis-emaille/vocailo/releases/latest).

| Archivo | Tamaño | Para quién |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 MB | El modelo de transcripción se descarga en el primer uso, según tu hardware |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 MB | Equipos sin Internet: modelo Whisper Turbo incluido |

Requisitos: Windows 10 (versión 2004) o Windows 11. La aplicación se actualiza sola.

> [!IMPORTANT]
> Avisa a los participantes antes de grabar: la ley lo exige en muchos países.
> Usa auriculares, si no tu micrófono también capta a los demás.

## Cómo funciona la grabación de llamadas

```mermaid
flowchart LR
  A[Micrófono] --> R[Grabador<br>WAV continuo]
  B[Aplicación] --> R
  R --> M[MP3 por pista + mix.mp3]
  M --> T{Motor}
  T --> L[Local<br>whisper.cpp + diarización]
  T --> S[Servidor propio]
  T --> C[API en la nube]
  L & S & C --> MD[transcript.md]
```

1. **Captura**: en Windows, el *process loopback* de WASAPI captura solo el audio de un proceso y de
   sus hijos. Opción de respaldo: todo el audio del sistema.
2. **Escritura**: WAV mono a 48 kHz cuya cabecera se actualiza cada segundo. Las pistas se mantienen
   alineadas, los silencios se rellenan.
3. **Finalización**: al detener, cada pista y una mezcla se codifican en MP3.
4. **Transcripción**: detección de voz, separación de hablantes, Whisper y fusión cronológica de
   todas las pistas en `transcript.md`.

Las sesiones se guardan en `Documents\Vocailo\<fecha>\` (carpeta modificable).

## Motores de transcripción

| Motor | Dónde se calcula | Diarización | Coste |
|---|---|---|---|
| **En este PC** (por defecto) | Tu equipo | pyannote 3.0 + WeSpeaker | Gratis |
| Servidor remoto | Tu servidor GPU (NVIDIA o AMD) | pyannote 3.1 | Gratis |
| Deepgram | Nube | Nativa | Tu clave API |
| ElevenLabs | Nube | Nativa | Tu clave API |
| OpenAI | Nube | Nativa | Tu clave API (25 MB máx. por pista) |

### En este PC

El modelo se elige según el hardware y se puede cambiar en Ajustes.

| Hardware | Modelo | Descarga |
|---|---|---|
| GPU dedicada de 6 GB o más | Large v3 | 2,9 GB |
| GPU dedicada de 3 a 6 GB | Large v3 (comprimido) | 1 GB |
| GPU integrada, GPU pequeña o CPU de 8 hilos o más | Large v3 Turbo | 547 MB |
| Procesador modesto | Small | 181 MB |

### Servidor remoto (opcional)

Para delegar la transcripción a una máquina con GPU, la carpeta [`transcriber/`](transcriber/)
ofrece un servicio Python (FastAPI, Whisper large-v3, pyannote 3.1) protegido por token.

1. Crea un token de lectura en [Hugging Face](https://huggingface.co/settings/tokens) y acepta las
   condiciones de [speaker-diarization-3.1](https://huggingface.co/pyannote/speaker-diarization-3.1)
   y [segmentation-3.0](https://huggingface.co/pyannote/segmentation-3.0). Sin este token, la
   transcripción funciona sin separación de hablantes.
2. Configura el servicio:

   ```bash
   cd transcriber
   cp .env.example .env   # TRANSCRIBER_TOKEN=$(openssl rand -hex 32), HF_TOKEN=...
   ```

3. Inícialo según tu GPU:

   | GPU | Comando |
   |---|---|
   | AMD (ROCm, Linux) | `docker compose up -d --build` |
   | NVIDIA (Linux) | `docker build -f Dockerfile.cuda -t vocailo-transcriber . && docker run -d --gpus all --env-file .env -p 8765:8765 vocailo-transcriber` |
   | NVIDIA (Windows, sin Docker) | `./setup-windows.ps1` y luego `./run-local.ps1` |

4. En Vocailo: *Ajustes > Otros motores > Servidor remoto*, introduce `http://<servidor>:8765` y el
   token, y luego "Probar conexión".

> [!WARNING]
> Fuera de la red local, coloca el servicio detrás de un proxy inverso HTTPS o una VPN: si no, el
> token viaja sin cifrar.

<details>
<summary>API del servicio</summary>

```
GET  /v1/health              -> { ok, device, model, loaded, diarization }
POST /v1/jobs  (multipart)   file, diarize, min_speakers?, max_speakers?  -> { id }
GET  /v1/jobs/{id}           -> { status: queued|running|done|error, progress, stage, result?, error? }
     result = { duration, language, segments: [{ start, end, speaker, text, lang }] }
```

</details>

## Compilar desde el código fuente

```
app/          Aplicación de escritorio (Tauri 2: Rust + React, TypeScript, Tailwind)
transcriber/  Servicio de transcripción opcional (Python, FastAPI)
docs/         Documentación técnica (en francés)
```

Requisitos (Windows): Rust (toolchain MSVC), Node 20+, Visual Studio con las herramientas de C++ y
libclang para bindgen. Para la versión GPU: el [SDK de Vulkan](https://vulkan.lunarg.com/sdk/home).
Las rutas propias de tu equipo se configuran en `app/src-tauri/.cargo/config.toml`.

```powershell
cd app
npm install
npm run tauri dev     # desarrollo, CPU
npm run dev:gpu       # desarrollo, GPU (Vulkan)
npm run tauri build   # instalador NSIS
```

Detalles, pruebas sin interfaz y problemas conocidos: [`docs/build-and-release.md`](docs/build-and-release.md)
y [`docs/gotchas.md`](docs/gotchas.md).

## Plataformas

| Sistema | Estado |
|---|---|
| Windows 10 2004+ / 11 | Compatible |
| Linux (PulseAudio, PipeWire) | Captura escrita, aún sin compilar ni probar |
| macOS | Aún no compatible |

## Preguntas frecuentes

### ¿Es una alternativa gratuita a Wispr Flow o al dictado por voz de Windows?

Sí. Como Wispr Flow, Vocailo permite dictar en cualquier aplicación, pero el reconocimiento de voz
se ejecuta en tu PC: gratis, sin conexión y sin enviar tu voz a ningún servidor. A diferencia del
dictado de Windows (Win+H), funciona totalmente sin conexión con Whisper y entiende unos 100 idiomas.

### ¿Vocailo es gratis?

Sí. Vocailo es gratuito y de código abierto (AGPL-3.0), sin cuenta, sin suscripción y sin límite de uso.

### ¿Funciona sin conexión?

Sí. El dictado, la transcripción y la separación de hablantes se ejecutan en tu PC con whisper.cpp y
sherpa-onnx. Un instalador sin conexión incluye el modelo: no se descarga nada tras la instalación.

### ¿Puede grabar llamadas de Discord, Teams, Zoom o Google Meet?

Sí. Vocailo captura el audio de cualquier aplicación de Windows, sin cable de audio virtual ni bot
en la llamada. Tu micrófono y cada aplicación van en pistas separadas.

### ¿Qué idiomas admite?

Todos los de Whisper (unos 100), detectados automáticamente, incluidas llamadas que mezclan varios
idiomas.

### ¿Es una alternativa a Otter, Fireflies o Krisp?

Para grabar y transcribir llamadas, sí, con una diferencia: todo se queda en tu equipo.

### ¿Se recopilan mis datos?

Solo unas pequeñas estadísticas de uso, que puedes desactivar, para saber si la app se usa de
verdad. Vocailo envía dos veces al día la versión de la app, el idioma de la interfaz y un
identificador aleatorio creado en la instalación. Nada sobre tus grabaciones, transcripciones o
cuenta, y no se guarda ninguna dirección IP. Para
desactivarlas: Ajustes > Estadísticas de uso.

## Contribuir

Los issues y pull requests son bienvenidos. Empieza por [`docs/architecture.md`](docs/architecture.md)
para el mapa del código, y [`docs/ideas.md`](docs/ideas.md) para las ideas en curso (bot de Discord
multipista, resúmenes, eliminación del eco del micrófono).

## Apoyar

Vocailo es gratuito y de código abierto. Si te ahorra tiempo, puedes apoyar su desarrollo en
[PayPal](https://paypal.me/MathisEma). ¡Gracias!

## Agradecimientos

[whisper.cpp](https://github.com/ggerganov/whisper.cpp) ·
[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## Licencia

Vocailo está bajo la licencia [GNU AGPL-3.0](LICENSE). Puedes usarlo, modificarlo y compartirlo.
Toda versión modificada que distribuyas, o que ofrezcas como servicio en red, debe publicarse bajo
la misma licencia con su código fuente.

El nombre y el logotipo de Vocailo no están cubiertos por esta licencia.
