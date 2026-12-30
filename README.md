# NeuTTS Mini Box

[下载发行版](https://github.com/ca-x/neutts-mini-box/releases) · [Docker](https://github.com/ca-x/neutts-mini-box/pkgs/container/neutts-mini-box) · [Rust SDK](https://github.com/lib-x/neutts-mini-1-rs) · [懒猫微服](https://github.com/lazycat-contrib/neutts-mini-box)

基于 NeuTTS Mini 1 的本地语音工作室。桌面 NSH / TypeScript，浏览器 TypeScript，Rust 共享推理、音色、下载和 HTTP 服务。支持简体中文和 English，浅色、深色、跟随系统。显示语言不决定朗读语言。

| 平台 | 桌面安装包 | 内嵌 Web 单文件服务器 |
|---|---|---|
| Linux x64（Ubuntu 24.04，桌面需 GTK4、ALSA） | `.deb` | `neutts-server-linux-x64` |
| Windows x64 | `setup.exe` | `neutts-server-windows-x64.exe` |
| macOS Apple Silicon | `.dmg` | `neutts-server-macos-arm64` |

安装包和服务器都内含官方 NeuTTS 2.0.1 原生运行时、内置音色、Q8_0 主模型、解码器和 Voice Encoder。首次运行解包到可写目录，无需 Python、独显或联网。单文件分发不是全静态二进制：仍依赖系统 ABI，x64 CPU 需要 AVX2、FMA、F16C。macOS 为 ad hoc 签名，Windows 未做商业代码签名，请核对 SHA256SUMS。

## 界面预览

桌面和手机浏览器中的同一套 Web 工作室。点击图片查看原图。

| 平台 | 合成与播放 | 制作音色（深色） | 模型校验 |
|---|---|---|---|
| 电脑 | [![电脑 · 语音合成](screenshots/pc-speech.png)](screenshots/pc-speech.png) | [![电脑 · 制作音色](screenshots/pc-studio.png)](screenshots/pc-studio.png) | [![电脑 · 模型管理](screenshots/pc-models.png)](screenshots/pc-models.png) |
| 手机 | [![手机 · 语音合成](screenshots/mobile-speech.png)](screenshots/mobile-speech.png) | [![手机 · 制作音色](screenshots/mobile-studio.png)](screenshots/mobile-studio.png) | [![手机 · 模型管理](screenshots/mobile-models.png)](screenshots/mobile-models.png) |

## 合成和制作音色

- **直接使用**：选 `wei` 朗读中文，`amelia` 朗读英语。输入与音色语言匹配的文本，点击「合成并播放」，可重播、停止、保存 WAV。日语需先下载词典。
- **新建音色**：选择「制作音色」，设置唯一 ID（1–48 个英文字母、数字、`_` 或 `-`）、录音语言和逐字原文。例如 `reader_01`、`zh`、`今天天气很好，我们沿着河边的小路，一直走到了公园。` 点击录音，在 5 秒内自然读完，不要配乐、混响或多人说话。首次使用先允许麦克风权限。
- 客户端直接采集，无需准备或上传文件。只录制本人或明确授权的声音。桌面本机编码；Web 会把采集到的 24 kHz 单声道 PCM 发送到当前部署的服务器，浏览器麦克风要求 `localhost` 或 HTTPS。服务不落盘原始录音，但**保存音色编码和明文原文**。注册成功后直接选用，也可将 ID 作为 API 的 `voice`。其他已打开的客户端需刷新音色列表或重启。
- **模型管理**：校验文件查看每个文件的状态。选择 ModelScope 或 Hugging Face，再点「下载与修复」，可勾选约 103 MB 日语词典。SDK 根据固定版本的长度和 SHA-256 校验，复用完整文件，临时文件校验通过才替换。官方源请先[接受条款](https://huggingface.co/neuphonic/neutts-mini-1)，在运行进程的环境变量中提供只读 `HF_TOKEN`。切换来源不会删除文件。

## 无界面服务器

下载与系统对应的 `neutts-server-*`。以 Linux 为例：

```sh
chmod +x neutts-server-linux-x64
./neutts-server-linux-x64
```

打开 <http://localhost:8787>。桌面版默认不开启 HTTP；在「API 服务」中启动后提供同一套 Web 和 API。独立服务器支持：

| 变量 | 默认值 / 说明 |
|---|---|
| `NEUTTS_BIND` | `127.0.0.1:8787`，非回环监听必须设至少 16 位密钥 |
| `NEUTTS_API_KEY` | 本机可选，远程请使用随机强密钥。Web 页展开 API Key 输入，密钥不写入浏览器存储 |
| `NEUTTS_DATA` | 可信、可写的绝对路径，默认平台本地应用数据目录下 `neutts-mini-box`，Linux 为 `~/.local/share/neutts-mini-box` |

同一密钥可合成、添加音色、下载模型。只部署在可信网络；跨主机时用 HTTPS 反向代理、鉴权和限流，不要直接暴露 HTTP。使用不同数据目录运行多个实例。

## Docker / Compose（linux/amd64）

**旧版升级**：先停止旧容器并备份卷，沿用原密钥。通过 `docker volume ls` 确认原卷名称，用 `NEUTTS_VOLUME` 指定 Compose 需要复用的卷，或在 `docker run` 中继续将原卷挂载到 `/data`。不要同时运行新旧实例。非容器版在新目录不存在时会复用原有数据目录。

```sh
export NEUTTS_API_KEY="$(openssl rand -hex 32)"  # 保存到你的密钥管理器，重建时复用
curl -fsSLO https://raw.githubusercontent.com/ca-x/neutts-mini-box/main/compose.yaml
docker compose up -d
# 或者不用 Compose：
docker run -d --name neutts -p 127.0.0.1:8787:8787 -e NEUTTS_API_KEY \
  -v neutts-mini-box-data:/data ghcr.io/ca-x/neutts-mini-box:latest
```

以上二选一。也可用 `:v0.2.0` 固定镜像。**整个 `/data` 挂命名卷** `neutts-mini-box-data`，包括 `/data/models` 和 `/data/voices`。容器以 UID/GID 10001 运行，使用宿主机绑定目录时要预先授予读写权限。更新：`docker compose pull && docker compose up -d`。不要使用 `down -v` 或删除卷。只在首次缺失时写入内置权重；重建不覆盖已有模型，额外词典也保留。运行时与许可证从受信任的二进制重新释放。

**数据和恢复**：只允许单个进程写同一数据目录，使用支持文件锁和原子重命名的本地磁盘。不要在运行中改文件。模型可重新下载，`voices/registry.json` 与其引用的 `.mtv` 是用户资产。停止实例后备份整个目录并加密，恢复到相同绝对路径（注册表使用绝对路径）。音色先编码再发布注册表，异常退出可能遗留未引用文件；重试前检查音色列表，不要覆盖同名音色。启动后校验模型并试听。工具不提供断电零丢失保证。

## OpenAI 格式接口

```sh
curl http://localhost:8787/v1/audio/speech \
  -H "Authorization: Bearer $NEUTTS_API_KEY" \
  --json '{"model":"neutts-mini-1","voice":"wei","input":"欢迎使用本地语音合成。","response_format":"wav"}' \
  --output speech.wav
```

`GET /v1/models`、`GET /api/voices` 返回可用模型与音色。`POST /v1/audio/speech` 支持 `mp3`（默认）、`wav`、`pcm`（24 kHz mono s16le），最多 4096 字符，`speed` 仅 1。`tts-1`、`tts-1-hd`、`gpt-4o-mini-tts` 是本地模型别名，不提供 OpenAI 原版音色或云端模型。非流式响应。推理、校验、下载和注册互斥，忙时返回 429，请退避重试。客户端超时不代表操作已取消。

### TinyASR 离线识别

「模型管理」将 **NeuTTS 语音合成** 和 **TinyASR 语音识别** 分开。识别语言包不随程序分发。选择语言包后点击「下载语言包」，从固定版本 GitHub 下载 `.tzf.gz`；压缩包和解压文件均校验长度与 SHA-256，校验通过后才替换 `models/asr/<包名>.tzf`。下载中断后再次点击可续传。离线时可按[清单](engine/src/tinyasr.json)将 `<包名>.tzf.gz` 放入该目录，再点击下载以优先校验并解压本地包；请移除损坏的离线包后再联网修复。合成不依赖这些语言包。

- 支持中文 `zh`（默认简体，也可用 `zh-Hant`）、粤语 `yue`、日语 `ja`、韩语 `ko`、英西意葡 `en/es/it/pt`、法德 `fr/de`。同组语言共享一个包。
- 制作音色时可勾选 **TinyASR 自动识别原文**，按录音语言选择已安装的包，同一段录音转写后直接用于编码。不会自动下载或发送至第三方。需要精准逐字原文时建议关闭自动识别，手动填写。粤语仅用于转写，不增加合成语言。
- `GET /v1/models` 列出 `neutts-mini-1` 和 `tinyasr` 两个引擎，不表示语言包已经安装。`POST /api/asr/models` 传 `{"language":"zh"}` 校验，增加 `"download":true` 下载或修复。识别与语言包管理使用独立任务锁，下载期间其他客户端仍能合成。

```sh
curl http://localhost:8787/v1/audio/transcriptions \
  -H "Authorization: Bearer $NEUTTS_API_KEY" \
  -F model=tinyasr -F language=zh -F file=@speech.wav -F response_format=json
```

仅支持非流式 WAV（最长 60 秒，请求总计不超过 12 MiB），自动混为单声道并转换为 16 kHz。返回 `{"text":"…"}` 或 `response_format=text` 纯文本。暂不支持 prompt、字幕、实时识别或翻译。

## 开发与发布

安装 Rust stable、NSH 0.11.1、protoc、Python 3.12（打包工具）及系统开发库，详见 `.github/workflows/binaries.yml`。Web 源文件为 `web/app.ts`，修改后用 `npx -p typescript@7.1.2 tsc -p web` 更新内嵌的 `app.js`。

```sh
python scripts/prepare.py  # 下载并校验 wheel 与权重，生成 bundle.tar
export NEUTTS_BUNDLE="$PWD/bundle.tar"
cargo build --locked --release --manifest-path engine/Cargo.toml --bin neutts-server
python scripts/smoke.py engine/target/release/neutts-server
docker build -t neutts-local .  # 使用上一步生成的 Linux amd64 二进制
nsh check && nsh test && nsh run
```

开发时也可以不嵌入 `bundle.tar`，用 `NEUTTS_RUNTIME` 指定受信任的官方 `neutts` 目录绝对路径，`NEUTTS_DATA` 下 `models/` 放模型。不要从不可信目录加载原生代码。SDK 使用 `model-files` 配合 NSH 兼容的 ureq 3.5 传输层。

只有推送 `v*` 标签触发 Actions：`Binaries` 在三个平台进行真实合成、音色注册、重启测试，成功打包后创建 GitHub Release；`Docker` 单独构建，重建容器并对比持久卷中文件的 inode 和时间戳，通过后推送 GHCR。普通 push 不触发。首次发布请检查 GitHub Packages 可见性。

## 许可

主程序代码 MIT。独立命令行程序 [neko-tinyasr](tinyasr-cli/) 为 GPL-3.0-or-later，通过标准输入输出通信，不链接到主程序。构建 bundle 时单独编译，并附带源码、Cargo.lock、许可证、Silero VAD 声明及语言包附加许可，见 `licenses/tinyasr-cli/`。无 bundle 开发模式可用 `NEUTTS_TINYASR` 指定受信任的 CLI 绝对路径。模型和运行时由 Neuphonic 提供，适用 [NeuTTS Open License 1.1](licenses/neutts-mini-1/LICENSE)，并非 MIT。年收入达到 100 万美元的商业使用应先联系权利人确认授权，注意输出使用限制。[模型第三方声明](licenses/neutts-mini-1/THIRD_PARTY_NOTICES.md)；运行时声明及音色来源见解包后的 `licenses/runtime/`、`runtime/voices/VOICES.md`。MP3 采用 [shine-rs 0.1.6](https://crates.io/crates/shine-rs/0.1.6)（[LGPL 2.0](licenses/shine-rs.txt)），可下载相应版本源码，通过 Cargo patch 替换库，按上述步骤重新链接。
