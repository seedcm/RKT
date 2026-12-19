# 下载、安装与更新指南

RKT（**RUST-KEYGEN-TUI**）是一个 8 通道终端 Tracker、多芯片合成器与实时示波器，项目地址：

- GitHub：<https://github.com/seedcm/RKT>
- Releases：<https://github.com/seedcm/RKT/releases>

本文说明如何在 Linux 上下载、安装、运行、更新和卸载 RKT。没有图形界面依赖，最终只需要一个名为 `rkt` 的可执行文件。

---

## 快速开始

### 方式 A：下载预编译二进制（最快，Linux x86_64）

```bash
mkdir -p ~/Downloads/rkt && cd ~/Downloads/rkt
curl -fLO https://github.com/seedcm/RKT/releases/latest/download/rkt-linux-x86_64.tar.gz
curl -fLO https://github.com/seedcm/RKT/releases/latest/download/rkt-linux-x86_64.tar.gz.sha256
sha256sum -c rkt-linux-x86_64.tar.gz.sha256
tar -xzf rkt-linux-x86_64.tar.gz
mkdir -p ~/.local/bin
install -m 755 rkt-linux-x86_64/rkt ~/.local/bin/rkt
rkt --help | head -5
```

> 预编译版适用于 **Linux x86_64 + glibc**。如果你的系统较旧（提示 `GLIBC_2.xx not found`）或不是 x86_64，请使用下面的源码安装方式。

### 方式 B：从源码构建安装（推荐，可随时更新）

```bash
mkdir -p ~/src && cd ~/src
git clone https://github.com/seedcm/RKT.git
cd RKT
cargo build --release
mkdir -p ~/.local/bin
install -m 755 target/release/rkt ~/.local/bin/rkt
```

首次构建会从 crates.io 下载依赖；如果依赖已缓存，可以使用 `cargo build --release --offline`。

---

## 1. 系统要求

- 操作系统：Linux（预编译版仅提供 Linux x86_64；源码可在其他类 Unix 系统尝试构建）
- 终端：支持 UTF-8、256 色或 truecolor 的终端（推荐使用 kitty / foot / Alacritty / WezTerm / tmux
  · 需要支持的终端宽度建议至少 80 列，完整体验推荐 120×40 以上）
- 源码构建：
  - Rust 工具链 **1.85 或更高**（项目使用 Rust edition 2024；当前验证版本为 1.100.1）
  - Cargo、git、C 链接器（Debian/Ubuntu 的 `build-essential`、Arch 的 `base-devel`、Fedora 的 `gcc`）
- 可选运行依赖：
  - 实时音频输出：`paplay`、`pw-play`、`aplay` 三者任意一个（按此优先级自动选择）
    - 没有音频后端时仍可运行，应用会自动静默时钟降级；也可以用 `--no-audio` 强制静音
  - MP3：
    - 导出：`ffmpeg`（需要 `libmp3lame`）或 `lame`
    - 导入：需要 `ffmpeg`
  - 其他格式（JSON / MOD / XM / IT / WAV / VGM）的导入导出全部由程序内置实现，不依赖外部命令

---

## 2. 下载

### 2.1 下载预编译 Release

进入 <https://github.com/seedcm/RKT/releases> 下载最新版本的：

- `rkt-linux-x86_64.tar.gz`
- `rkt-linux-x86_64.tar.gz.sha256`（校验和）
- `rkt-linux-x86_64`（可直接运行的单文件可执行程序）

也可以直接使用上面“快速开始 → 方式 A”的 `curl` 命令下载最新版。解压后目录包含：

```
rkt-linux-x86_64/
├── rkt          # 可执行文件
├── README.md
└── INSTALL.md
```

校验并安装：

```bash
cd ~/Downloads/rkt
sha256sum -c rkt-linux-x86_64.tar.gz.sha256
tar -xzf rkt-linux-x86_64.tar.gz
mkdir -p ~/.local/bin
install -m 755 rkt-linux-x86_64/rkt ~/.local/bin/rkt
```

也可以直接下载单文件可执行程序（无需解压）：

```bash
mkdir -p ~/Downloads/rkt && cd ~/Downloads/rkt
curl -fLO https://github.com/seedcm/RKT/releases/latest/download/rkt-linux-x86_64
chmod +x rkt-linux-x86_64
mkdir -p ~/.local/bin
install -m 755 rkt-linux-x86_64 ~/.local/bin/rkt
```

### 2.2 使用 git 克隆（推荐）

```bash
mkdir -p ~/src && cd ~/src
git clone https://github.com/seedcm/RKT.git
cd RKT
```

使用 SSH 时：

```bash
git clone git@github.com:seedcm/RKT.git
```

### 2.3 下载 ZIP / 源码压缩包

在 GitHub 仓库页面点击 **Code → Download ZIP**，或下载：

```bash
curl -fLO https://github.com/seedcm/RKT/archive/refs/heads/master.tar.gz
tar -xzf master.tar.gz
cd RKT-master
```

ZIP/压缩包方式没有 git 历史，后续更新需重新下载，无法直接 `git pull`。

---

## 3. 安装构建依赖

### 3.1 安装 Rust（推荐 rustup）

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
rustc --version   # 需要 1.85 或更高版本
cargo --version
```

如果已经安装过 Rust：

```bash
rustup update stable
```

### 3.2 可选音频与 MP3 组件

以下包名以常见发行版为例，具体以你所用的发行版仓库为准；这些组件缺失不会阻止编译和运行。

**Arch / Omarchy：**

```bash
sudo pacman -S --needed git base-devel pipewire pipewire-pulse alsa-utils ffmpeg lame
```

**Debian / Ubuntu：**

```bash
sudo apt update
sudo apt install -y git build-essential pulseaudio-utils pipewire-bin alsa-utils ffmpeg lame
```

**Fedora：**

```bash
sudo dnf install -y git gcc make pulseaudio-utils alsa-utils ffmpeg lame
```

检查音频后端和 MP3 工具是否就绪：

```bash
command -v paplay || command -v pw-play || command -v aplay || echo "未找到音频后端（可静音运行）"
command -v ffmpeg || echo "未找到 ffmpeg（MP3 导入/导出受限）"
command -v lame || echo "未找到 lame（可用 ffmpeg 代替）"
```

---

## 4. 构建

进入源码目录：

```bash
cd ~/src/RKT
```

### 在线构建（首次推荐）

```bash
cargo build --release
```

生成文件位于：

```
target/release/rkt
```

### 离线构建（依赖已缓存时）

仓库自带 `Cargo.lock`。如果之前已执行过在线构建，或本机 Cargo 缓存中已有依赖：

```bash
cargo build --release --offline
```

如果离线构建报错缺少 crate，请先联网执行一次 `cargo fetch` 或 `cargo build --release`。

### 运行测试（可选）

```bash
cargo test --offline
# 或
cargo test
```

---

## 5. 安装

### 5.1 用户目录安装（无需 root，推荐）

```bash
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/rkt "$HOME/.local/bin/rkt"
```

确保 `~/.local/bin` 在 `PATH` 中。对于 bash/zsh：

```bash
# 写入 ~/.bashrc 或 ~/.zshrc
export PATH="$HOME/.local/bin:$PATH"
```

使配置立即生效：

```bash
source ~/.bashrc   # 或 source ~/.zshrc
```

### 5.2 符号链接安装（开发/频繁更新时方便）

```bash
mkdir -p "$HOME/.local/bin"
ln -sfn "$(pwd)/target/release/rkt" "$HOME/.local/bin/rkt"
```

这样以后重新执行 `cargo build --release` 后，`~/.local/bin/rkt` 会自动指向新构建的二进制，无需再次复制。

### 5.3 系统目录安装（可选，需要 root）

```bash
sudo install -m 755 target/release/rkt /usr/local/bin/rkt
```

### 5.4 预编译 Release 安装

```bash
install -m 755 ~/Downloads/rkt/rkt-linux-x86_64/rkt "$HOME/.local/bin/rkt"
```

### 5.5 验证安装

```bash
command -v rkt
rkt --help | head -5
rkt --no-audio --lang zh   # 静音启动中文界面；按 Ctrl+C 退出
```

---

## 6. 运行

```bash
rkt                  # 启动内置示例曲 Neon Keygen
rkt --new            # 新建空白工程
rkt --lang zh        # 强制中文界面
rkt --lang en        # 强制英文界面
rkt --no-audio       # 静音模式（示波器与时钟仍工作）
rkt --load out/neon-keygen.json
```

常用快捷键（完整规范与已取消旧快捷键见 `HELP.md`）：

- `Space`：编曲窗口播放 / 停止（有循环段落时仅播放该段落）
- `F12` / `?`：内置详细教程（13 页）；`Ctrl+F12` / `Ctrl+?`：当前窗口可搜索帮助面板
- `F1` / `Ctrl+N`：新建；`F2` / `Ctrl+O`：打开；`F3` / `Ctrl+S`：保存
- `F4` / `Ctrl+Q`：关闭项目；`F5` / `Ctrl+R`：重置默认（含主题与布局）
- `F6` / `Ctrl+E`：重命名；`F7` / `Ctrl+D`：导出面板
- `F8` / `Ctrl+L`：循环；`F9` / `Ctrl+K`：示波器模式；`F10` / `Ctrl+P`：全屏示波器
- `F11` / `Ctrl+U`：语言；`Ctrl+1/2/3`：聚焦窗口；`Ctrl+8`：最大化；`Ctrl+9`：主题；`Ctrl+0`：布局调整（方向键缩放焦点窗口，Alt+方向键与邻窗对调）
- 编曲：`1-7` 简谱、`Enter` 代码面板、`Tab` 搜索、`f/g` 试听、`s` 静音、`z/t` 历史、`c/v` 复制粘贴、`x/o` 行编辑、`q/e/[/]` 章节、`8/9` 循环段落
- `Ctrl+C`：应急退出（规范未定义，待确认，详见 HELP.md）

配置保存在 `~/.config/rkt/config.json`（语言 / 按键发声 / 主题），自定义窗口布局保存在 `~/.config/rkt/layout.json`（也兼容旧配置路径 `~/.config/keygen-tui/config.json`）。

---

## 7. 更新

### 7.1 源码 + git 更新（推荐）

```bash
cd ~/src/RKT
git fetch --tags origin
git pull --ff-only origin master
cargo build --release
```

然后按安装方式处理二进制：

- 使用**符号链接安装**（5.2）：无需额外操作，`rkt` 已指向新版本
- 使用**复制安装**（5.1 / 5.3）：再次复制新二进制

  ```bash
  install -m 755 target/release/rkt "$HOME/.local/bin/rkt"
  # 若之前安装到系统目录：
  # sudo install -m 755 target/release/rkt /usr/local/bin/rkt
  ```

检查当前源码版本：

```bash
git log -1 --oneline
```

> 如果 `cargo build --release --offline` 在更新后报缺少依赖，说明 `Cargo.lock` 中依赖有变化，请先联网执行一次 `cargo build --release`。

### 7.2 预编译 Release 更新

重新下载最新 Release 的 `rkt-linux-x86_64.tar.gz` 与校验文件，校验后覆盖旧二进制：

```bash
cd ~/Downloads/rkt
curl -fLO https://github.com/seedcm/RKT/releases/latest/download/rkt-linux-x86_64.tar.gz
curl -fLO https://github.com/seedcm/RKT/releases/latest/download/rkt-linux-x86_64.tar.gz.sha256
sha256sum -c rkt-linux-x86_64.tar.gz.sha256
tar -xzf rkt-linux-x86_64.tar.gz
install -m 755 rkt-linux-x86_64/rkt "$HOME/.local/bin/rkt"
```

### 7.3 ZIP / 压缩包安装更新

重新下载最新 ZIP 或 tarball，解压后重新执行 `cargo build --release`，再按上面的方式覆盖二进制。

### 7.4 更新后配置兼容

- 用户配置 `~/.config/rkt/config.json` 不会因更新而删除
- 工程 JSON 向下/向上兼容：例如旧工程缺少章节行数字段时会自动使用默认值 64 行
- 建议在大版本更新前备份重要工程 JSON 文件

---

## 8. 卸载

用户目录安装：

```bash
rm -f "$HOME/.local/bin/rkt"
rm -f "$HOME/.config/rkt/config.json"   # 可选：删除语言/预听配置
```

源码目录和临时下载：

```bash
rm -rf ~/src/RKT
rm -rf ~/Downloads/rkt
```

如果安装到了系统目录：

```bash
sudo rm -f /usr/local/bin/rkt
```

---

## 9. 常见问题

### `cargo: command not found`

Rust 未安装或当前 shell 未加载环境：

```bash
source "$HOME/.cargo/env"
```

### 构建提示需要更新 Rust / edition 2024 不支持

项目使用 Rust edition 2024，需要 Rust 1.85 或更高：

```bash
rustup update stable
rustc --version
```

### 运行没有声音

RKT 依赖系统播放器管道输出 PCM：

```bash
command -v paplay || command -v pw-play || command -v aplay
```

安装 PulseAudio / PipeWire / ALSA 工具之一即可。若不想处理音频输出，可使用：

```bash
rkt --no-audio
```

### MP3 导出或导入失败

```bash
# 导出需要 ffmpeg(libmp3lame) 或 lame；导入 MP3 需要 ffmpeg
command -v ffmpeg
command -v lame
```

其他格式（WAV / MOD / XM / IT / VGM / JSON）无需外部编码器。

### 预编译二进制提示 `GLIBC_2.xx not found`

预编译 Release 在当前较新的 glibc 系统上构建。请改用源码构建：

```bash
git clone https://github.com/seedcm/RKT.git
cd RKT
cargo build --release
install -m 755 target/release/rkt "$HOME/.local/bin/rkt"
```

### 安装时 Permission denied

请安装到用户目录 `~/.local/bin`，不要直接写入 `/usr/local/bin` 或系统受保护目录。

### 界面显示异常或颜色缺失

请确认：

- 终端编码为 UTF-8
- 终端支持 256 色或 truecolor
- 终端窗口建议至少 80 列；完整使用 120×40 以上
- 可尝试设置 `TERM=xterm-256color`

### 离线构建失败

首次构建依赖需要从 crates.io 获取 crate；先在线执行一次：

```bash
cargo fetch
cargo build --release
```

之后配合 `--offline` 使用。

### 校验和不匹配

重新下载 Release 压缩包和 `.sha256` 文件，确认两者位于同一目录且文件名匹配：

```bash
sha256sum -c rkt-linux-x86_64.tar.gz.sha256
```

---

## 10. 文件与目录说明

- 可执行文件：`rkt`
- Cargo 包名：`rkt`；版本号见 `Cargo.toml`（当前 0.5.0）
- 工程文件：JSON（`--save-project` / `Ctrl+S` / `Ctrl+O`）
- 示例导出：仓库内 `out/` 目录
- 配置：`~/.config/rkt/config.json`
- 许可证：MIT（见 `Cargo.toml`）
