# RKT 安装、运行与卸载

RKT 为单个可执行文件 `rkt`。本文只说明环境要求、依赖、安装/更新/卸载与常见问题；功能与限制见 [README.md](README.md)，快捷键与实现细节见 [HELP.md](HELP.md)。

- 仓库：<https://github.com/seedcm/RKT>
- 发布页：<https://github.com/seedcm/RKT/releases>

## 1. 环境与依赖

### 运行要求

- **系统**：预编译发布文件仅提供 **Linux x86_64（glibc）**；其他系统可从源码构建。
- **终端**：支持 UTF-8 的终端。界面使用 RGB 颜色；`NO_COLOR` 环境变量存在时颜色输出会被关闭。界面按终端尺寸重排，宽屏布局要求面板区域宽度至少 76 列。
- **实时播放（可选）**：路径中存在 `paplay`、`pw-play` 或 `aplay` 之一即可出声，程序按此顺序查找并写入 raw PCM；三者都不可用或播放进程失败时自动静默运行，仍可编辑并使用示波器/导出。`--no-audio` 强制不启用播放进程。
- **MP3（可选）**：
  - 导入 MP3：需要 `ffmpeg`；
  - 导出 MP3：需要 `ffmpeg`（libmp3lame）或 `lame`。
- 其他格式（JSON/MOD/XM/IT/WAV/VGM）与编辑器不依赖外部命令。实时键盘输入依赖终端支持; 应用启用 Kitty 键盘增强协议；foot 会拦截 `Ctrl+0`，请使用 `Alt+0` 或 `Ctrl+Shift+0`。

### 从源码构建需要

- Rust 工具链 **1.85 或更高**（使用 Rust edition 2024；当前开发验证版本 1.100.1）
- Cargo、git、系统 C 链接器：
  - Debian/Ubuntu：`build-essential`
  - Arch：`base-devel`
  - Fedora：`gcc` 或 `gcc-c++`
- 首次构建需从 crates.io 获取依赖；已有 Cargo 缓存时可加 `--offline`。

## 2. 安装

### 方式 A：预编译发布文件（Linux x86_64）

发布页（v0.5.0）包含：

- `rkt-linux-x86_64`：可执行文件；
- `rkt-linux-x86_64.tar.gz`：可执行文件、文档与 `docs/screenshots/`；
- `rkt-linux-x86_64.tar.gz.sha256`：压缩包校验和；
- `rkt-screenshots.tar.gz` 与 `.sha256`：独立截图包。

```bash
mkdir -p ~/Downloads/rkt && cd ~/Downloads/rkt
curl -fLO https://github.com/seedcm/RKT/releases/latest/download/rkt-linux-x86_64.tar.gz
curl -fLO https://github.com/seedcm/RKT/releases/latest/download/rkt-linux-x86_64.tar.gz.sha256
sha256sum -c rkt-linux-x86_64.tar.gz.sha256
tar -xzf rkt-linux-x86_64.tar.gz
mkdir -p ~/.local/bin
install -m 755 rkt-linux-x86_64/rkt ~/.local/bin/rkt
```

也可以直接下载单文件 `rkt-linux-x86_64` 并执行 `chmod +x` / `install`。若运行提示 `GLIBC_2.xx not found`，说明系统 glibc 过旧，请改用源码构建。

### 方式 B：从源码构建

```bash
mkdir -p ~/src && cd ~/src
git clone https://github.com/seedcm/RKT.git
cd RKT
cargo test --offline
cargo build --release --offline
mkdir -p ~/.local/bin
install -m 755 target/release/rkt ~/.local/bin/rkt
```

若依赖未缓存，去掉 `--offline`。

## 3. 运行与基本使用

```bash
rkt                      # 默认示例曲 Neon Keygen
rkt --new                # 空白工程
rkt --no-audio           # 静音运行；渲染与示波器仍更新
rkt --lang auto|zh|en    # 界面语言
rkt --load FILE          # 导入 JSON/MOD/XM/IT/WAV/MP3/VGM
rkt --help               # 命令行选项与快捷键摘要
```

无界面导出：

```bash
rkt --export-wav out/a.wav
rkt --export-mod out/a.mod --export-xm out/a.xm --export-it out/a.it
rkt --export-vgm out/a.vgm --export-mp3 out/a.mp3 --save-project out/a.json
rkt --export-all out      # 导出 json/wav/mod/xm/it/vgm/mp3 到目录 out
rkt --load in.mod --export-wav out/mod.wav
```

- `--export-all <DIR>` 和界面导出面板均按曲名 slug 命名文件；界面导出面板固定写入当前工作目录的 `export/`。
- 界面快捷键见 [HELP.md](HELP.md)；程序内 `F12` 为教程，`Ctrl+F12` 为当前窗口可搜索帮助。

## 4. 更新

- **源码安装**：
  ```bash
  cd ~/src/RKT
  git pull
  cargo build --release --offline
  install -m 755 target/release/rkt ~/.local/bin/rkt
  ```
- **预编译安装**：重新下载并校验最新 `rkt-linux-x86_64.tar.gz` 后覆盖 `~/.local/bin/rkt`。
- 配置兼容：偏好保存在 `~/.config/rkt/config.json`，自定义布局在 `~/.config/rkt/layout.json`（遵循 `XDG_CONFIG_HOME`）。布局文件为当前版本的平铺分割树 JSON；旧版不兼容的布局文件会被忽略并回退自动布局，可在程序内按 `Ctrl+0` 重新调整保存。

## 5. 卸载

```bash
rm -f ~/.local/bin/rkt
# 可选：删除配置
rm -rf ~/.config/rkt
```

若安装到系统目录（如 `/usr/local/bin/rkt`），用对应权限删除该文件即可。

## 6. 文件与目录

```text
~/.local/bin/rkt               可执行文件（按实际安装位置为准）
~/.config/rkt/config.json      语言、按键发声、主题编号
~/.config/rkt/layout.json      Ctrl+0 保存的自定义平铺布局
export/                        界面导出面板的相对输出目录
```

工程文件由 `F3` 保存为 JSON；应用不自动保存工程，也没有磁盘最近文件列表（仅有最多 32 个内存项目快照）。

## 7. 常见问题

- **`cargo: command not found`**：安装 Rust 工具链（如 `rustup`）并重新加载 shell PATH。
- **edition 2024 不支持 / 需要更新 Rust**：升级到 Rust 1.85 或更高。
- **没有声音**：检查 `--no-audio` 是否启用、系统是否有 `paplay` / `pw-play` / `aplay` 之一且可访问音频服务；界面状态栏会显示使用的播放器或静默原因。没有后端时程序仍可运行与导出。
- **MP3 导出/导入失败**：安装 `ffmpeg`（导出需 `libmp3lame`，也可安装 `lame`）；导入 MP3 必须有 `ffmpeg`。
- **`GLIBC_2.xx not found`**：预编译文件与系统 glibc 不匹配，改用源码构建。
- **权限不足**：安装到用户目录 `~/.local/bin`，不要写入系统目录；`Permission denied` 时检查目标目录权限。
- **界面/颜色异常**：确认终端支持 UTF-8 与 RGB；检查是否设置了 `NO_COLOR`（会导致单色）；终端过窄时布局会切换为单列并压缩提示。
- **按键无效**：部分终端会拦截 `Ctrl+0`（foot）或不发送 Ctrl+数字键；布局模式可用 `Alt+0` / `Ctrl+Shift+0`；F1-F12 被终端占用时可在终端配置中改为直通。
- **离线构建失败**：先在线执行一次 `cargo fetch` 或 `cargo build --release` 填充缓存，再使用 `--offline`。
- **校验和不匹配**：重新下载压缩包及 `.sha256` 文件，确认在同一目录执行 `sha256sum -c`。
