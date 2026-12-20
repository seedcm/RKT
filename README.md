# RKT (RUST-KEYGEN-TUI)

RKT 是一个在终端中运行的 **8 通道 Tracker 音乐编辑器 / 芯片风格软件合成器 / 示波器**。程序使用 Rust 编写（ratatui + crossterm），单个可执行文件；支持编辑和播放音乐、导入与导出工程/模块/音频文件，以及中文/English 界面。

- 源码仓库：<https://github.com/seedcm/RKT>
- 下载、构建、安装与卸载：[INSTALL.md](INSTALL.md)
- 当前实现说明、快捷键、限制与已取消快捷键：[HELP.md](HELP.md)
- 界面截图索引：[docs/screenshots/README.md](docs/screenshots/README.md)
- 原始快捷键规范：[RKT-快捷键和功能.md](RKT-快捷键和功能.md)

![RKT 主界面](docs/screenshots/main_wide_zh.png)

## 1. 程序能做什么

### 编曲与编辑

- **8 通道 × 64 行 Pattern**；工程包含多个 Pattern 与 order 顺序表，当前限制为最多 128 个 Pattern、128 个 order 槽（运行时会按上限裁剪）。
- **音符输入**：
  - 编曲窗口固定使用简谱键 `1`-`7` 输入当前八度 C D E F G A B 音符；`0` 写入 OFF；`u`/`d` 调整当前格音符八度。
  - `Enter` 打开内嵌代码面板，支持紧凑或空格分隔的代码，例如 `C-404445`、`G-403047`、`C-4 04 445`；支持 `OFF`、`...`、`---`、`--`。
  - 代码面板按光标所在字段实时列出全部支持值（音符 / 工程乐器 / 效果），每项格式为 `编码：说明`，项间用 ` || ` 分隔；支持 `←/→/Home/End` 移动光标并对已有字符原地覆盖编辑。
- **单元格内容**：音符（MIDI 0..127）、乐器编号、效果（`0xx` 琶音、`4xx` 颤音、`1xx` 滑音升、`2xx` 滑音降、`Axx` 音量滑；参数为 2 位十六进制 00..FF）。
- **编辑操作**：撤销/重做（`z`/`t`，内存历史，随打开/关闭项目重置）、应用内复制/粘贴（`c`/`v`，不写入系统剪贴板）、行删除/插入（`x`/`o`）、删除音符与乐器编号并保留效果（`Backspace`）、清除整格（`Del`）、BPM 增减（`=`/`-`，范围 40..300）。
- **章节（Sections）**：Section 是绑定到 order 槽的名称标记，可设置播放行数（1..1024；超过 64 行时循环播放 64 行 Pattern）和章节速度（1..16 ticks/row）。编曲窗口 `q`/`e` 切换章节，`[` 删除当前章节标记，`]` 在当前章节后新增章节标记并切换，`,`/`.` 调整章节速度；也可在“歌曲与乐器”面板调整。速度优先级：行速度 > 章节速度 > 全局 Speed。
- **循环段落记录**：`8` 记录起点、`9` 记录终点、`Esc` 取消；仅保存在当前运行内存，不写入工程 JSON，切换/打开项目后清空；编曲窗口 `Space` 播放时若已记录循环段落则只播放该段。
- **搜索面板**：`Tab` 打开，不区分大小写搜索；结果上方显示字段名（通道/行/代码/简谱/引擎/硬件编码），单行结果与表头对齐；行号为 0 起的网格行号；内容溢出时 `←/→` 横向滚动；`↑/↓` 选择，`Enter` 跳转到对应通道与格子，`Tab` 单次试听当前结果，`Esc` 关闭。
- **试听**：`f` 试听当前格（含效果），`g` 试听当前行全部通道；`\` 切换输入/调整时的按键发声（默认开启）。

### 歌曲与乐器设置

“歌曲与乐器”面板（`Ctrl+2` 聚焦）共 36 项，使用 `↑/↓` 或 `j/k` 选择、`←/→` 或 `h/l` 调整：

- BPM、Speed（ticks/row）、输入八度、当前乐器编号、合成引擎；
- 当前乐器参数：脉冲占空比、Attack/Decay/Sustain/Release、Volume、FM ratio/index/feedback、OPL2 波形（仅对应引擎类型可调）；
- 按键发声开关；
- 全局引擎与 8 个通道引擎覆盖（优先级：通道引擎 > 全局引擎 > 乐器自带引擎）；
- 8 个通道静音开关；
- 当前行速度覆盖、当前章节速度、当前章节行数（1..1024）。

工程默认包含 11 个乐器。界面可修改现有乐器的合成参数，但不提供新建/删除乐器或采样波形编辑功能；新增采样乐器来自导入的模块/音频或工程 JSON。

### 合成器与音频渲染

- **18 种软件合成引擎**：
  - PSG/通用：Pulse、Triangle、Saw、Noise（LFSR）、FM 2-op；
  - AdLib/OPL2：2-op FM（ratio/index/feedback、4 种 OPL2 波形）；
  - C64 SID：Pulse、Saw、Triangle、Noise（23-bit LFSR）；
  - Game Boy：Pulse、Triangle（4-bit 阶梯）、Noise（15-bit LFSR）；
  - NES：Pulse、Triangle、Noise；
  - PC Speaker：方波；
  - Sampler/PCM：播放导入的 PCM 样本（线性插值；无循环点，样本播完停止）。
- **效果实现**：Arpeggio 以 tick 周期在三音间切换；Vibrato 用相位调制音高；SlideUp/SlideDown 渐进改变音高偏移；VolumeSlide 按十六进制高/低半字节改变音量。
- **渲染规格**：内部以 44.1 kHz 立体声浮点 PCM 渲染；WAV 导出为 16-bit 立体声 44.1 kHz。示波器读取的是当前合成/预听产生的 PCM 环形缓冲数据，不是系统输出捕获或外部输入分析。
- **实时播放路径**：后台音频线程按时间片渲染 PCM，并以 raw s16le 立体声 44.1 kHz 写入系统播放器进程；按顺序查找 `paplay`、`pw-play`、`aplay`。找不到可用播放器或写入失败时进入静默运行（时钟与示波器数据仍更新）。`--no-audio` 强制不启动音频后端。
- 预听（`f`/`g`/按键发声/面板试听）走同一音频线程和渲染器；每个预听音在固定短时长后释放。

### 示波器、界面与主题

- **主界面面板**：示波器、编曲 Pattern、简谱·实时、通道硬件与编码、歌曲与乐器、历史记录；所有弹窗/面板内嵌在 Pattern 区域，无独立浮窗。
- **布局**：宽终端（`body.width >= 76` 列）为双列；更窄时为单列垂直排列。顶栏固定 2 行，底栏固定 3 行（第 1 行 F1–F12 全局快捷键 + 状态，第 2/3 行当前焦点窗口快捷键提示）。
- **焦点与布局调整**：`Ctrl+1/2/3` 聚焦编曲/歌曲与乐器/历史记录；`Ctrl+8` 仅能最大化这三种焦点窗口。`Ctrl+0` 进入布局调整模式（部分终端如 foot 会拦截 Ctrl+0，等价键 `Alt+0` / `Ctrl+Shift+0`）：方向键调整当前焦点窗口大小，`Alt+方向键` 与相邻窗口对调；布局以平铺分割树保存到 `~/.config/rkt/layout.json`，所有窗口铺满 body 区域；`Esc` 取消本次调整。
- **示波器**：`F9` 循环切换 MIX（混合）、ALL CH（全部通道）、ACTIVE（活动通道）；`F10` 全屏显示 8 个通道示波器；基于渲染 PCM 缓冲绘制，不读取系统音频。
- **主题**：`Ctrl+9` 循环 5 套预设（默认自动深浅色 / 亮色 / 黑客绿 / 琥珀 / 单色），每套主题包含独立背景色与强调色；设置保存到 `~/.config/rkt/config.json`。若环境设置 `NO_COLOR`，crossterm 会关闭颜色输出，界面变为单色。
- **语言**：`F11` 在中文/English 间切换并持久化；也可用 `--lang auto|zh|en`。

### 导入与导出

| 格式 | 导入 | 导出 | 当前实现与限制 |
| --- | --- | --- | --- |
| 工程 JSON | 支持 | 支持 | `ProjectFile`：`{version:1, app:"rkt", song:Song}`；也兼容直接读取旧版裸 `Song` JSON；保存全部工程数据：乐器参数、PCM 采样、Pattern/Order/Sections、引擎覆盖与静音设置。 |
| WAV | 支持 | 支持 | 导出 16-bit 立体声 44.1 kHz PCM。导入支持 PCM 8/16/24/32-bit 与 float32（多声道混合为单声道）生成单个 Sample/PCM 乐器工程。 |
| MOD | 支持 | 支持 | 导入读取 4/6/8CHN 等（最多映射 8 通道）、31 个样本；导出固定 8CHN、最多 31 个 8-bit 单采样乐器；不保留原合成器参数/包络/循环。 |
| XM | 支持 | 支持 | 导入读取 Pattern/Order/采样（8/16-bit delta）；导出 8 通道、最多 128 个 8-bit 单采样乐器；不保留乐器包络/循环点。 |
| IT | 支持 | 支持 | 导入支持 sample mode Pattern/Order/采样；导出为 IT 2.14 sample mode、8 通道、8-bit 样本；不保留乐器包络/循环点。 |
| VGM | 支持 | 支持 | 导出 VGM 1.71 芯片寄存器流并嵌入 RKT 工程数据块：C64 SID 映射到 AY8910/SN76489，OPL2/FM → YM3812，GB → DMG，NES → NES APU，PC Speaker → SN76489。导入优先读取 RKT 嵌入工程（精确恢复）；没有嵌入数据的外部 VGM 由 Rust 适配器解析 SN76489/AY8910/YM3812/Game Boy DMG/NES APU 寄存器流并转换为可编辑 Pattern（固定 120 BPM、4 ticks/row，最多 8 个硬件声部；属于近似转换，见下方限制）。 |
| MP3 | 支持（需 ffmpeg） | 支持（需 ffmpeg 或 lame） | 导入调用 `ffmpeg` 解码为 WAV 后转为单 Sample/PCM 工程；导出先渲染临时 WAV，再调用 `ffmpeg -codec:a libmp3lame -b:a 192k`，失败时尝试 `lame --preset standard`。 |

- 模块导入只映射 8 个通道和 5 种效果，不支持的模块效果、包络、采样循环等会被忽略；模块/采样统一以 Sample/PCM 乐器播放。
- 格式适配器除 MP3 编解码调用 ffmpeg/lame 外，均由 Rust 内置实现；外部 VGM 适配器位于 `src/vgm_import.rs`。
- 界面导出面板（`F7`）固定输出到当前工作目录的 `export/<曲名slug>.<ext>`，不弹出路径选择；命令行 `--export-* <路径>` 可指定任意路径。
- 所有导入导出中，外部进程仅用于音频播放（paplay/pw-play/aplay）与 MP3 编解码（ffmpeg/lame）；其余格式为内置实现。

### 文件、配置与项目历史

- `F2` 打开/导入面板：直接输入文件路径（相对/绝对/`~`）回车打开；也可在面板内执行文件命令查找、切换目录并调整权限，无需离开界面：
  - `ls [-a] [PATH]`：列出目录项（权限、大小、名称；目录名以 `/` 结尾）；`ls PATH` 可查看文件属性。
  - `cd [DIR]`：切换面板当前目录（支持 `~`、`..`、相对/绝对路径；无参数返回 `$HOME`）；`pwd` 显示当前目录。
  - `chmod [-R] MODE PATH...`：修改权限；支持八进制（`644`、`755` 等，含 4 位特殊位）和符号模式（`+r`、`u+x`、`go-w`、`a+rw` 等）；`-R` 递归目录。
  - `help`：在面板内显示命令摘要。
  - 结果选择：`ls` 或 `Tab` 列出的文件/目录成为可选结果；`↑/↓` 选择结果并自动把路径填入输入行（无结果时 `↑/↓` 浏览命令历史）；`Enter` 打开选中文件；选中目录时进入该目录并自动列出内容；也可直接输入 `ls`/Tab 已显示的文件名或路径后回车打开（支持 `Tab` 补全）；`PgUp/PgDn` 滚动输出；`Esc` 取消。
  - 相对路径以面板当前目录为基准解析；`cd` 只改变该面板的目录上下文，不改变程序进程 cwd；命令不使用 shell，不支持通配符、管道、重定向、`sudo` 或任意命令执行。
- `F3` 保存/另存为 JSON；`F4` 关闭项目（有未保存修改时询问；有内存项目历史时返回上一个项目；无历史则退出确认）；`F6` 仅修改项目名称/导出 slug，不重命名磁盘文件。
- 项目历史为内存快照栈（最多 32 个；打开/新建前压入当前项目），不保存历史编辑时间线。
- `F5` 重置当前工程为默认值，并重置主题与布局（删除 `layout.json`）；语言偏好保留。
- 配置路径：`$XDG_CONFIG_HOME/rkt/` 或 `~/.config/rkt/`：
  - `config.json`：`lang`、`key_audition`、`theme`；
  - `layout.json`：`Ctrl+0` 保存的平铺布局树。
  - 兼容读取旧路径 `~/.config/keygen-tui/config.json`。

## 2. 程序不能做什么 / 当前限制

- **仅键盘终端界面**：无鼠标操作、无图形窗口、无系统托盘；界面布局依赖终端字符网格与颜色支持。
- **无 MIDI 输入/输出、无 MIDI 文件导入导出**；无音频录制、无麦克风/线路输入、无外部音频分析（示波器只显示程序自身渲染的 PCM）。
- **无音频插件/音源**：不支持 VST/AU/LV2、SoundFont（SF2）或外部合成器；18 种引擎为内置软件算法实现，目标是芯片风格声音生成，不是硬件逐周期精确仿真。
- **无内置音频设备访问**：实时播放完全依赖系统 `paplay` / `pw-play` / `aplay` 之一；没有它们或启动失败时只能静默运行。MP3 导入必须有 `ffmpeg`；MP3 导出必须有 `ffmpeg` 或 `lame`。
- **无采样管理/编辑**：界面不能新建或删除乐器、不能录制或绘制采样波形；PCM 采样来自导入文件或工程 JSON；采样不保存循环点/包络。
- **模块导入/导出为有损映射**：最多 8 通道；只支持 5 种效果；导入/导出不保留模块乐器的包络、循环点、automation 等；导出把内部合成器乐器烘焙为单采样 8-bit PCM。
- **外部 VGM 导入是近似转换**：仅支持 SN76489、AY8910、YM3812（OPL2）、Game Boy DMG、NES APU 五种芯片；需要至少存在可映射为音符的事件。转换固定使用 120 BPM / 4 ticks/row 的时间网格，最多映射 8 个硬件声部到 8 个通道（更多声部忽略）；不还原完整包络、弯音/滑音效果、采样/PCM/DAC、混响/立体声控制或未支持芯片（YM2612/YM2151 等）。RKT 导出的 VGM 含嵌入工程数据，可精确恢复。 |
- **无多文档标签页/磁盘最近项目列表**；项目历史只限内存 32 个快照；撤销历史、应用剪贴板、循环段落起止、搜索选中状态不写入工程文件（打开/关闭项目时撤销历史与循环段落清空）。
- **界面不支持新建/删除或重命名乐器、编辑采样波形、混音台/效果器链、自动化和键盘钢琴输入**；输入固定为 1-7 简谱或代码面板。
- **仅预编译 Linux x86_64**（glibc）；其他平台需从源码构建并使用相应系统音频/编码工具。
- **终端兼容性**：应用启用 Kitty 键盘增强协议以接收 Ctrl+数字；不支持该协议的终端上部分 Ctrl+数字快捷键可能无法收到。foot 会自行拦截 `Ctrl+0`，请用 `Alt+0` 或 `Ctrl+Shift+0`。若设置 `NO_COLOR`，颜色输出被禁用。

## 3. 当前实现与原理（摘要）

- **数据模型**：`Song` 保存标题、BPM、Speed、整曲循环、乐器列表、Pattern 列表、order 顺序、Sections、全局/通道引擎覆盖和通道静音。`Pattern` 为 64 行 × 8 个 `Cell`（音符/乐器/效果）。乐器保存合成引擎类型、ADSR 毫秒/比例参数、音量、占空比、FM/OPL2 参数与可选 PCM 采样数据。
- **播放/渲染**：`Renderer` 按行与 tick 推进 Pattern，驱动 8 个 `Channel` 合成器并混合为立体声帧；BPM、Speed、章节/行速度决定行时长；效果在每个 tick 修改音高/音量或触发音符。后台音频线程按约 10 ms 时间片生成 PCM 并写入外部播放器 stdin；同时写入共享环形缓冲供示波器读取。
- **界面**：`App` 保存编辑状态、面板/输入框/帮助面板状态；每帧由 ratatui 绘制终端缓冲；弹窗作为 Pattern 区域内的模态面板处理键盘事件；布局模式在平铺分割树上修改比例（方向键）或交换叶节点面板（`Alt+方向键`）。
- **持久化**：工程为 JSON；偏好为 `config.json`；自定义布局为 `layout.json`。采样数据随工程 JSON 序列化保存（不重复写入撤销历史的内存快照）。
- **代码结构**（单 crate）：

```text
src/main.rs      CLI 参数解析、加载/无界面导出/TUI 启动
src/song.rs      Song/Pattern/Instrument/Section/Effect、18 种引擎枚举、默认乐器与示例曲
src/synth.rs     合成器 Channel、Renderer、效果处理、PCM 采样播放
src/audio.rs     音频线程、外部播放器管道、预听与示波器环形缓冲
src/import.rs    JSON/MOD/XM/IT/WAV/MP3/VGM 导入调度与解析
src/vgm_import.rs 外部 VGM 寄存器流 → 可编辑 Song（SN/AY/OPL2/GB/NES）
src/export.rs    JSON/WAV/MOD/XM/IT/MP3 导出与乐器采样烘焙
src/vgm.rs       VGM 1.71 寄存器流导出与工程数据嵌入
src/theme.rs     5 套主题及背景配色
src/i18n.rs      中英文语言与配置读写
src/tutorial.rs  内置 13 页双语教程
src/shortcuts.rs 当前/已取消快捷键数据
src/tui.rs       终端界面、面板、交互事件、布局、帮助与测试
```

## 4. 构建、测试与运行

依赖与安装步骤见 **[INSTALL.md](INSTALL.md)**。常用命令：

```bash
cargo test --offline
cargo build --release --offline
./target/release/rkt --help
```

常用运行参数：

```text
rkt                         默认载入内置示例曲 Neon Keygen
rkt --new                   新建空白工程
rkt --load FILE             导入 JSON/MOD/XM/IT/WAV/MP3/VGM
rkt --no-audio              静音运行（渲染与示波器仍工作）
rkt --lang auto|zh|en       界面语言
rkt --export-wav FILE       无界面导出 WAV（另有 --export-mod/-xm/-it/-vgm/-mp3/-save-project/--export-all）
```

全部命令行选项见 `rkt --help`；快捷键见 [HELP.md](HELP.md) 及程序内 `F12` / `Ctrl+F12`。

## 5. 界面截图

以下截图来自当前版本的终端界面；全部截图与说明见 [docs/screenshots/README.md](docs/screenshots/README.md)。

<details>
<summary>编曲、代码面板、搜索与布局</summary>

| 主界面（150×46） | 播放状态 | 窄屏（72×44） |
| --- | --- | --- |
| ![主界面](docs/screenshots/main_wide_zh.png) | ![播放状态](docs/screenshots/playing.png) | ![窄屏布局](docs/screenshots/main_narrow_zh.png) |

| 代码面板：音符提示 | 代码面板：乐器提示 | 代码面板：效果提示 |
| --- | --- | --- |
| ![音符提示](docs/screenshots/note_panel_notes.png) | ![乐器提示](docs/screenshots/note_panel_instruments.png) | ![效果提示](docs/screenshots/note_panel_effects.png) |

| Tab 搜索 | 歌曲与乐器焦点 | 历史记录焦点 |
| --- | --- | --- |
| ![Tab 搜索](docs/screenshots/tab_search.png) | ![歌曲与乐器](docs/screenshots/control_focus.png) | ![历史记录](docs/screenshots/history_focus.png) |

| 布局调整模式 | 全屏示波器 | English 界面 |
| --- | --- | --- |
| ![布局调整模式](docs/screenshots/layout_edit.png) | ![全屏示波器](docs/screenshots/fullscreen_scope.png) | ![English 界面](docs/screenshots/main_english.png) |

</details>

<details>
<summary>导出、主题与文件/帮助面板</summary>

| 导出格式面板 | 内置教程 | 当前窗口帮助 |
| --- | --- | --- |
| ![导出格式面板](docs/screenshots/export_panel.png) | ![内置教程](docs/screenshots/tutorial.png) | ![当前窗口帮助](docs/screenshots/shortcut_help.png) |

| 打开/导入文件面板 | 面板内文件命令 cd + ls | 重命名项目 | 关闭/保存确认 |
| --- | --- | --- | --- |
| ![打开/导入文件面板](docs/screenshots/file_prompt.png) | ![面板内文件命令](docs/screenshots/file_commands.png) | ![重命名项目](docs/screenshots/rename_prompt.png) | ![关闭/保存确认](docs/screenshots/close_prompt.png) |

![五套主题](docs/screenshots/themes.png)

| 亮色主题 | 黑客绿 | 琥珀 | 单色 |
| --- | --- | --- | --- |
| ![亮色主题](docs/screenshots/theme_light.png) | ![黑客绿](docs/screenshots/theme_hacker_green.png) | ![琥珀](docs/screenshots/theme_amber.png) | ![单色](docs/screenshots/theme_mono.png) |

</details>
