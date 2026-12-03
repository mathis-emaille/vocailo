<p align="center">
  <img src="docs/assets/header.pt-BR.svg" alt="Vocailo: ditado por voz grátis e offline e transcrição de chamadas para Windows, com Whisper" width="100%">
</p>

<h1 align="center">Vocailo</h1>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <b>Português</b> ·
  <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <b>Ditado por voz grátis e offline para Windows.</b><br>
  Aperte um atalho, fale e suas palavras aparecem onde está o cursor, em qualquer aplicativo. O
  reconhecimento de voz roda no seu PC com Whisper: sua voz nunca sai do seu computador.<br>
  Também grava suas chamadas (Discord, Teams, Zoom, Google Meet) e as transcreve por falante.
  Sem assinatura, sem conta.
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest">Baixar</a> ·
  <a href="#ditado-por-voz">Ditado</a> ·
  <a href="#gravação-de-chamadas">Chamadas</a> ·
  <a href="#compilar-a-partir-do-código-fonte">Compilar</a> ·
  <a href="docs/">Documentação</a> ·
  <a href="#apoiar">Apoiar</a>
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest"><img src="https://img.shields.io/github/v/release/mathis-emaille/vocailo?label=release" alt="Latest release"></a>
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License AGPL-3.0"></a>
  <a href="https://paypal.me/MathisEma"><img src="https://img.shields.io/badge/PayPal-Apoiar%20o%20projeto-00457C?logo=paypal&logoColor=white" alt="Apoiar no PayPal"></a>
</p>

---

## Ditado por voz

Escreva e-mails, mensagens, documentos ou prompts com a voz, em qualquer aplicativo do Windows.

- **Em qualquer lugar**: aperte o atalho, fale e o texto é colado onde está o cursor: navegador,
  Slack, Word, VS Code, ChatGPT...
- **Dois atalhos**: segure `Ctrl+Shift+Space` enquanto fala, ou aperte `Ctrl+Alt+Space` uma vez
  para começar e outra para terminar. `Esc` cancela. Os dois podem ser alterados.
- **Texto na hora**: o Vocailo transcreve enquanto você fala, então o texto aparece assim que você
  para, mesmo depois de vários minutos de ditado.
- **Privado**: o reconhecimento de voz roda no seu PC. Sua voz nunca é enviada para a internet, e
  não há cobrança por minuto.
- **Preciso**: o Whisper acompanha uma fala rápida, coloca pontuação e entende cerca de 100
  idiomas, detectados automaticamente, mesmo misturados numa frase.
- **Sempre pronto**: o Vocailo abre com o Windows, minimizado. Pode ser desativado.
- **Histórico local**: seus ditados recentes ficam no seu PC, prontos para copiar de novo, e são
  apagados automaticamente (após 3 dias por padrão).

## Gravação de chamadas

Grave uma chamada e receba uma transcrição que mostra quem disse o quê.

- **Uma faixa por fonte**: seu microfone e o áudio de aplicativos específicos (Discord, Teams, Zoom,
  navegador...) são gravados separadamente, sem cabo de áudio virtual.
- **Transcrição por pessoa**: sua faixa é atribuída a "Eu", as outras vozes são separadas
  automaticamente (diarização). Idioma detectado, mistura de idiomas suportada.
- **100% local por padrão**: whisper.cpp e sherpa-onnx vêm integrados ao aplicativo. A GPU é usada
  quando disponível (Vulkan: NVIDIA, AMD, Intel), senão o processador.
- **Resistente a falhas**: o áudio é gravado no disco continuamente. Após uma falha, a gravação é
  oferecida para recuperação.
- **Acompanha seus aplicativos**: se o aplicativo gravado for fechado e reaberto, a captura continua.
- **Saídas simples**: um `mix.mp3`, um MP3 por faixa e um `transcript.md` com marcações de tempo e
  nomes de pessoas editáveis.
- **Motor à escolha**: local, seu próprio servidor GPU ou uma API na nuvem (Deepgram, ElevenLabs,
  OpenAI) com sua chave, armazenada criptografada.

## Instalação

Baixe o instalador na [versão mais recente](https://github.com/mathis-emaille/vocailo/releases/latest).

| Arquivo | Tamanho | Para quem |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 MB | O modelo de transcrição é baixado no primeiro uso, escolhido conforme seu hardware |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 MB | Computador sem Internet: modelo Whisper Turbo incluído |

Requisitos: Windows 10 (versão 2004) ou Windows 11. O aplicativo se atualiza sozinho.

> [!IMPORTANT]
> Avise os participantes antes de gravar: a lei exige isso em muitos países.
> Use fone de ouvido, senão seu microfone também capta os outros.

## Como funciona a gravação de chamadas

```mermaid
flowchart LR
  A[Microfone] --> R[Gravador<br>WAV contínuo]
  B[Aplicativo] --> R
  R --> M[MP3 por faixa + mix.mp3]
  M --> T{Motor}
  T --> L[Local<br>whisper.cpp + diarização]
  T --> S[Servidor próprio]
  T --> C[API na nuvem]
  L & S & C --> MD[transcript.md]
```

1. **Captura**: no Windows, o *process loopback* do WASAPI captura apenas o áudio de um processo e
   de seus filhos. Opção alternativa: todo o áudio do sistema.
2. **Gravação**: WAV mono 48 kHz cujo cabeçalho é atualizado a cada segundo. As faixas ficam
   alinhadas, os silêncios são preenchidos.
3. **Finalização**: ao parar, cada faixa e uma mixagem são codificadas em MP3.
4. **Transcrição**: detecção de fala, separação de pessoas, Whisper e depois fusão cronológica de
   todas as faixas em `transcript.md`.

As sessões ficam em `Documents\Vocailo\<data>\` (pasta configurável).

## Motores de transcrição

| Motor | Onde roda | Diarização | Custo |
|---|---|---|---|
| **Neste PC** (padrão) | Seu computador | pyannote 3.0 + WeSpeaker | Grátis |
| Servidor remoto | Seu servidor GPU (NVIDIA ou AMD) | pyannote 3.1 | Grátis |
| Deepgram | Nuvem | Nativa | Sua chave de API |
| ElevenLabs | Nuvem | Nativa | Sua chave de API |
| OpenAI | Nuvem | Nativa | Sua chave de API (25 MB máx. por faixa) |

### Neste PC

O modelo é escolhido conforme o hardware e pode ser alterado nas Configurações.

| Hardware | Modelo | Download |
|---|---|---|
| GPU dedicada de 6 GB ou mais | Large v3 | 2,9 GB |
| GPU dedicada de 3 a 6 GB | Large v3 (comprimido) | 1 GB |
| GPU integrada, GPU pequena ou CPU com 8+ threads | Large v3 Turbo | 547 MB |
| Processador modesto | Small | 181 MB |

### Servidor remoto (opcional)

Para transferir a transcrição para uma máquina com GPU, a pasta [`transcriber/`](transcriber/)
fornece um serviço Python (FastAPI, Whisper large-v3, pyannote 3.1) protegido por token.

1. Crie um token de leitura no [Hugging Face](https://huggingface.co/settings/tokens) e aceite os
   termos de [speaker-diarization-3.1](https://huggingface.co/pyannote/speaker-diarization-3.1) e
   [segmentation-3.0](https://huggingface.co/pyannote/segmentation-3.0). Sem esse token, a
   transcrição funciona sem separação de pessoas.
2. Configure o serviço:

   ```bash
   cd transcriber
   cp .env.example .env   # TRANSCRIBER_TOKEN=$(openssl rand -hex 32), HF_TOKEN=...
   ```

3. Inicie conforme sua GPU:

   | GPU | Comando |
   |---|---|
   | AMD (ROCm, Linux) | `docker compose up -d --build` |
   | NVIDIA (Linux) | `docker build -f Dockerfile.cuda -t vocailo-transcriber . && docker run -d --gpus all --env-file .env -p 8765:8765 vocailo-transcriber` |
   | NVIDIA (Windows, sem Docker) | `./setup-windows.ps1` e depois `./run-local.ps1` |

4. No Vocailo: *Configurações > Outros motores > Servidor remoto*, informe `http://<servidor>:8765` e
   o token, depois "Testar conexão".

> [!WARNING]
> Fora da rede local, coloque o serviço atrás de um proxy reverso HTTPS ou de uma VPN: senão o token
> trafega sem criptografia.

<details>
<summary>API do serviço</summary>

```
GET  /v1/health              -> { ok, device, model, loaded, diarization }
POST /v1/jobs  (multipart)   file, diarize, min_speakers?, max_speakers?  -> { id }
GET  /v1/jobs/{id}           -> { status: queued|running|done|error, progress, stage, result?, error? }
     result = { duration, language, segments: [{ start, end, speaker, text, lang }] }
```

</details>

## Compilar a partir do código-fonte

```
app/          Aplicativo desktop (Tauri 2: Rust + React, TypeScript, Tailwind)
transcriber/  Serviço de transcrição opcional (Python, FastAPI)
docs/         Documentação técnica (em francês)
```

Requisitos (Windows): Rust (toolchain MSVC), Node 20+, Visual Studio com as ferramentas de C++ e
libclang para o bindgen. Para a versão GPU: o [SDK Vulkan](https://vulkan.lunarg.com/sdk/home).
Os caminhos específicos da sua máquina ficam em `app/src-tauri/.cargo/config.toml`.

```powershell
cd app
npm install
npm run tauri dev     # desenvolvimento, CPU
npm run dev:gpu       # desenvolvimento, GPU (Vulkan)
npm run tauri build   # instalador NSIS
```

Detalhes, testes sem interface e armadilhas conhecidas: [`docs/build-and-release.md`](docs/build-and-release.md)
e [`docs/gotchas.md`](docs/gotchas.md).

## Plataformas

| Sistema | Status |
|---|---|
| Windows 10 2004+ / 11 | Suportado |
| Linux (PulseAudio, PipeWire) | Captura escrita, ainda sem build nem testes |
| macOS | Ainda não suportado |

## Perguntas frequentes

### É uma alternativa gratuita ao Wispr Flow ou à digitação por voz do Windows?

Sim. Como no Wispr Flow, você dita em qualquer aplicativo, mas o reconhecimento de voz roda no seu
PC: grátis, offline, e sua voz nunca é enviada para um servidor. Diferente da digitação por voz do
Windows (Win+H), funciona totalmente offline com Whisper e entende cerca de 100 idiomas.

### O Vocailo é gratuito?

Sim. O Vocailo é gratuito e de código aberto (AGPL-3.0), sem conta, sem assinatura e sem limite de uso.

### Funciona offline?

Sim. O ditado, a transcrição e a separação de falantes rodam no seu PC com whisper.cpp e sherpa-onnx. Um
instalador offline inclui o modelo: nada é baixado depois da instalação.

### Ele grava chamadas do Discord, Teams, Zoom ou Google Meet?

Sim. O Vocailo captura o áudio de qualquer aplicativo do Windows, sem cabo de áudio virtual nem bot
na chamada. Seu microfone e cada aplicativo ficam em faixas separadas.

### Quais idiomas são suportados?

Todos os do Whisper (cerca de 100), detectados automaticamente, inclusive chamadas que misturam
vários idiomas.

### É uma alternativa ao Otter, Fireflies ou Krisp?

Para gravar e transcrever chamadas, sim, com uma diferença: tudo fica no seu computador.

### Meus dados são coletados?

Apenas pequenas estatísticas de uso, que você pode desativar, para saber se o app é realmente
usado. O Vocailo envia duas vezes por dia a versão do app, o idioma da interface e um
identificador aleatório criado na instalação. Nada sobre suas gravações, transcrições ou conta, e
nenhum endereço IP é armazenado. Para
desativar: Configurações > Estatísticas de uso.

## Contribuir

Issues e pull requests são bem-vindos. Comece por [`docs/architecture.md`](docs/architecture.md) para
o mapa do código e [`docs/ideas.md`](docs/ideas.md) para as ideias em andamento (bot multipista para
Discord, resumos, remoção do eco do microfone).

## Apoiar

O Vocailo é gratuito e de código aberto. Se ele economiza seu tempo, você pode apoiar o
desenvolvimento no [PayPal](https://paypal.me/MathisEma). Obrigado!

## Agradecimentos

[whisper.cpp](https://github.com/ggerganov/whisper.cpp) ·
[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## Licença

O Vocailo é licenciado sob a [GNU AGPL-3.0](LICENSE). Você pode usá-lo, modificá-lo e
compartilhá-lo. Qualquer versão modificada que você distribuir, ou executar como serviço de rede,
deve ser publicada sob a mesma licença com seu código-fonte.

O nome e o logotipo do Vocailo não são cobertos por esta licença.
