<p align="center">
  <img src="docs/assets/header.zh-CN.svg" alt="Vocailo：适用于 Windows 的免费离线语音听写与通话转录，基于 Whisper" width="100%">
</p>

<h1 align="center">Vocailo</h1>

<p align="center">
  <a href="README.md">English</a> ·
  <a href="README.fr.md">Français</a> ·
  <a href="README.es.md">Español</a> ·
  <a href="README.de.md">Deutsch</a> ·
  <a href="README.pt-BR.md">Português</a> ·
  <b>简体中文</b>
</p>

<p align="center">
  <b>适用于 Windows 的免费语音听写工具，100% 本地运行。</b><br>
  按下快捷键，开口说话，文字就会出现在光标所在位置，适用于任何应用。
  语音识别由 Whisper 完全在你的电脑上运行，离线也能用：你的声音永远不会离开你的电脑。<br>
  还能录制通话（Discord、Teams、Zoom、Google Meet）并按说话人转录，同样在本地完成。无需订阅，无需账号。
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest">下载</a> ·
  <a href="#语音听写">听写</a> ·
  <a href="#通话录音">通话录音</a> ·
  <a href="#从源码构建">构建</a> ·
  <a href="docs/">文档</a> ·
  <a href="#支持">支持</a>
</p>

<p align="center">
  <a href="https://github.com/mathis-emaille/vocailo/releases/latest"><img src="https://img.shields.io/github/v/release/mathis-emaille/vocailo?label=release" alt="Latest release"></a>
  <a href="https://github.com/mathis-emaille/vocailo/releases"><img src="https://img.shields.io/github/downloads/mathis-emaille/vocailo/total?cacheSeconds=600" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10 and 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0-blue" alt="License AGPL-3.0"></a>
  <a href="https://paypal.me/MathisEma"><img src="https://img.shields.io/badge/PayPal-%E6%94%AF%E6%8C%81%E6%9C%AC%E9%A1%B9%E7%9B%AE-00457C?logo=paypal&logoColor=white" alt="通过 PayPal 支持"></a>
</p>

---

## 语音听写

在任何 Windows 应用中用语音写邮件、消息、文档或提示词。

- **随处可用**：按下快捷键，说话，文字会粘贴到光标所在位置：浏览器、Slack、Word、VS Code、ChatGPT...
- **两个快捷键**：说话时按住 `Ctrl+Shift+Space`，或按一次 `Ctrl+Alt+Space` 开始、再按一次结束。`Esc` 取消。两者都可以修改。
- **即时出字**：Vocailo 在你说话的同时转录，停下后文字立即出现，即使连续听写了好几分钟。
- **隐私**：语音识别在你的电脑上运行。你的声音不会被发送到网上，也没有按分钟计费。
- **准确**：Whisper 能跟上较快的语速，自动加标点，支持约 100 种语言并自动识别，同一句话中混说也可以。
- **随时可用**：Vocailo 随 Windows 启动并最小化。可以关闭。
- **本地历史**：最近的听写保存在你的电脑上，方便再次复制，并会自动清除（默认 3 天后）。

## 通话录音

录制通话，得到一份标明谁说了什么的转录。

- **每个音源一条音轨**：麦克风和指定应用（Discord、Teams、Zoom、浏览器...）的声音分开录制，无需虚拟声卡。
- **按说话人转录**：你的音轨标记为"我"，其他声音自动分离（说话人分离）。自动识别语言，支持多语混说。
- **默认完全本地**：whisper.cpp 和 ONNX Runtime 内置于应用中。有 GPU 时使用 GPU（Vulkan：NVIDIA、AMD、Intel），否则使用 CPU。
- **防崩溃**：音频持续写入磁盘。崩溃后可恢复录音。
- **跟随应用**：被录制的应用关闭后重新打开，录制会自动继续。
- **导入文件**：音频或视频文件（MP3、WAV、M4A、FLAC、OGG、MP4、MKV...）可作为会话导入，像录音一样转写。
- **输出简单**：一个 `mix.mp3`、每条音轨一个 MP3，以及带时间戳、说话人可重命名的 `transcript.md`。
- **引擎可选**：本地或云端 API（Deepgram、ElevenLabs、OpenAI），使用你自己的密钥并加密保存。

会话保存在 `Documents\Vocailo\<日期>\`（文件夹可修改）。

## 安装

从[最新版本](https://github.com/mathis-emaille/vocailo/releases/latest)下载安装程序。

| 文件 | 大小 | 适用 |
|---|---|---|
| `Vocailo_x.y.z_x64-setup.exe` | ~40 MB | Windows：首次使用时根据硬件下载转录模型 |
| `Vocailo_x.y.z_x64-offline-setup.exe` | ~590 MB | 无网络的 Windows 电脑：内置 Whisper Turbo 与说话人分离模型 |
| `Vocailo_x.y.z_aarch64.dmg` | ~30 MB | macOS（Apple Silicon）：启用 Metal GPU，首次使用时下载模型 |
| `Vocailo_x.y.z_aarch64-offline.dmg` | ~600 MB | 无网络的 macOS 电脑：内置 Whisper Turbo 与说话人分离模型 |

系统要求：Windows 10（2004 版）/ Windows 11，或 macOS 14.2+（Apple Silicon）。应用会自动更新。
在 macOS（未签名构建）上：复制到「应用程序」后运行一次 `xattr -cr /Applications/Vocailo.app`，并允许麦克风、系统音频录制和辅助功能（自动粘贴）权限。

> [!IMPORTANT]
> 录音前请告知参与者：许多国家的法律要求这样做。
> 请使用耳机，否则麦克风也会录到对方的声音。

## 转录引擎

| 引擎 | 计算位置 | 说话人分离 | 费用 |
|---|---|---|---|
| **本机**（默认） | 你的电脑 | pyannote 3.0 + WeSpeaker | 免费 |
| Deepgram | 云端 | 原生 | 你的 API 密钥 |
| ElevenLabs | 云端 | 原生 | 你的 API 密钥 |
| OpenAI | 云端 | 原生 | 你的 API 密钥（每轨最大 25 MB） |

实验功能：转录也可以在你自己的 GPU 服务器上运行（[部署说明](transcriber/README.md)，英文）。

### 本机

根据硬件自动选择模型，可在设置中修改。

| 硬件 | 模型 | 下载大小 |
|---|---|---|
| 6 GB 及以上独立显卡 | Large v3 | 2.9 GB |
| 3 至 6 GB 独立显卡 | Large v3（压缩版） | 1 GB |
| 集成显卡、小显卡，或 8 线程以上 CPU | Large v3 Turbo | 547 MB |
| 低配 CPU | Small | 181 MB |

## 从源码构建

```
app/          桌面应用（Tauri 2：Rust + React、TypeScript、Tailwind）
transcriber/  可选的转录服务（Python、FastAPI）
docs/         技术文档（法语）
```

前置条件（Windows）：Rust（MSVC 工具链）、Node 20+、带 C++ 工具的 Visual Studio，以及供 bindgen 使用的 libclang。GPU 版本还需要 [Vulkan SDK](https://vulkan.lunarg.com/sdk/home)。本机相关路径在 `app/src-tauri/.cargo/config.toml` 中设置。

```powershell
cd app
npm install
npm run tauri dev     # 开发，CPU
npm run dev:gpu       # 开发，GPU（Vulkan）
npm run tauri build   # NSIS 安装程序
```

详细说明、无界面测试和已知问题：[`docs/build-and-release.md`](docs/build-and-release.md) 和 [`docs/gotchas.md`](docs/gotchas.md)。

## 平台

| 系统 | 状态 |
|---|---|
| Windows 10 2004+ / 11 | 已支持 |
| Linux（PulseAudio、PipeWire） | 采集代码已写，尚未构建和测试 |
| macOS 14.2+（Apple Silicon） | 已支持（Core Audio Process Taps、Metal GPU、DMG 安装包） |

## 常见问题

### 它能免费替代 Wispr Flow 或 Windows 语音输入吗？

可以。和 Wispr Flow 一样，Vocailo 可以在任何应用中听写，但语音识别在你的电脑上运行：免费、离线，你的声音不会被发送到任何服务器。与 Windows 语音输入（Win+H）不同，它借助 Whisper 完全离线运行，支持约 100 种语言。

### Vocailo 免费吗？

是的。Vocailo 免费且开源（AGPL-3.0），无需账号，无需订阅，没有使用限制。

### 可以离线使用吗？

可以。听写、转录和说话人分离通过 whisper.cpp 与 ONNX Runtime 在你的电脑上运行。离线安装包已内置模型，安装后无需再下载任何内容。

### 能录制 Discord、Teams、Zoom 或 Google Meet 通话吗？

能。Vocailo 可以捕获任何 Windows 应用的声音，无需虚拟声卡，也无需在通话中加入机器人。麦克风和每个应用分别录制在独立音轨上。

### 支持哪些语言？

支持 Whisper 的全部语言（约 100 种），自动识别，也能处理多种语言混杂的通话。

### 它能替代 Otter、Fireflies 或 Krisp 吗？

在录制和转录通话方面可以，区别在于：所有数据都留在你的电脑上。

### 会收集我的数据吗？

只有少量可关闭的使用统计，仅用于了解应用是否真的有人在用。Vocailo 每天发送两次应用版本、界面语言和安装时生成的随机 ID。不涉及你的录音、转录或账户，也不保存 IP 地址。关闭方法：设置 > 使用统计。

## 参与贡献

欢迎提交 issue 和 pull request。可先阅读 [`docs/architecture.md`](docs/architecture.md) 了解代码结构，以及 [`docs/ideas.md`](docs/ideas.md) 了解正在进行的想法（多轨 Discord 机器人、摘要、麦克风回声消除）。

## 支持

Vocailo 免费且开源。如果它为你节省了时间，欢迎通过 [PayPal](https://paypal.me/MathisEma) 支持开发。谢谢！

## 致谢

[whisper.cpp](https://github.com/ggerganov/whisper.cpp) ·
[ONNX Runtime](https://onnxruntime.ai) ·
[pyannote](https://github.com/pyannote/pyannote-audio) ·
[Tauri](https://tauri.app) ·
[LAME](https://lame.sourceforge.io)

## 许可证

Vocailo 采用 [GNU AGPL-3.0](LICENSE) 许可证。你可以使用、修改和分享它。任何分发的修改版本，
或作为网络服务运行的修改版本，都必须以相同许可证发布并公开源代码。

Vocailo 的名称和标志不在此许可证范围内。
