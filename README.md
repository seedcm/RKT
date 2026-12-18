# RKT (RUST-KEYGEN-TUI)

一个用 Rust 编写的 **RKT（RUST-KEYGEN-TUI）keygen / cracktro 风格终端音乐工作站**：8 通道 Tracker 编曲、18 种多芯片/FM/采样器合成引擎（C64 SID / AdLib OPL2 / Game Boy / NES / PC Speaker / Sample PCM 等）、8 通道实时示波器，支持导入 JSON / MOD / XM / IT / WAV / MP3 / VGM，导出多种模块与音频格式，并带有完整文件操作与实时文件信息显示。界面配色与 rtop（`/DATA/GIT/repos/rtop/src/ui/theme.rs`）完全一致，并支持中英文随时切换。

## 功能总览

### 1. 合成引擎

每个乐器可在 Song & Instrument 面板里循环切换以下 18 种引擎：

- **PSG / 通用**：Pulse（方波）、Triangle、Saw、Noise（LFSR）、FM 2-op
- **AdLib / OPL2**：2-op FM，可调 FM ratio / index / feedback 与 OPL2 波形（sine / half-sine / rectified / pulse-sine）
- **C64 SID**：SID Pulse、SID Saw、SID Triangle、SID Noise（23-bit LFSR）
- **Game Boy**：Pulse、Triangle（4-bit 阶梯波）、Noise（15-bit LFSR）
- **NES**：Pulse、Triangle、Noise
- **PC Speaker**：方波
- **Sample / PCM 采样器**：导入 MOD/XM/IT 的采样模块乐器、WAV/MP3 音频采样，可继续以音符/效果编辑

每个乐器均可调 Attack / Decay / Sustain / Release（ms）、Volume（0..15）、占空比 / 脉宽（Pulse/SID/GB/NES），以及 FM/OPL2 参数。

### 2. Tracker 编曲

- **8 通道**，64 行，多 pattern，order 顺序表，整曲循环
- **历史记录面板（Git 风格，无限步数）**：“歌曲与乐器”窗口下方固定显示历史记录窗口（最少 3 行，最多按内存增长，不再限制 100 步）；每次编辑按项记录操作说明。`Tab` 聚焦历史窗口，`↑↓`/`PgUp/PgDn`/`Home/End` 选择，`Enter` 回溯到选中步骤（类似撤回），并同步播放与 `已修改` 状态；当前步骤之后的已执行记录保留并**灰色显示**（`●` 当前、`○` 灰色后续、`▸` 选中），仍可选中再次回溯；回溯后再编辑会在当前步骤后插入新记录且旧后续记录继续保留；`Ctrl+Z` / `Ctrl+Y` 与历史位置同步；打开/关闭项目重置历史，采样 PCM 不重复占用内存
- **章节 / 行独立速度**：每个章节和每个 Pattern 行都可设置单独速度（1–16 ticks/行）。`Alt+T` 循环切换当前行速度覆盖；`Ctrl+B` 章节面板内用 `← / →` 调整选中章节速度；也可在“歌曲与乐器”面板第 34 项“当前行速度”、第 35 项“当前章节速度”用 `← / →` 设置。优先级 **行速度 > 章节速度 > 全局 Speed**；顶栏 `SPD` 在生效覆盖时高亮并显示 `(行)` / `(章节)`；播放、WAV/MP3/VGM 渲染与试听即时遵循覆盖速度，随工程 JSON 保存并支持撤回
- **通道关闭（Mute）**：每个通道可单独关闭/启用；`Alt+D` 切换当前光标通道，或在“歌曲与乐器”面板第 26–33 项逐通道切换。关闭后该通道在播放、预听、`Enter`/`Ctrl+Enter` 试听与导出中均不发声，切换立即静音正在发声的通道；Pattern 数据与简谱保留；**静音通道在主界面 Pattern 通道标题（CH1…CH8）、顶栏 `关闭通道 CHx` 及示波器/硬件面板标记中以红色高亮显示**（优先级高于黄色修改标记）；支持撤回
- **通道 / 全局引擎覆盖**：可单独为每个通道设置合成引擎，也可设置全局引擎；优先级为 **单通道引擎 > 全局引擎 > 单元格乐器自带引擎**。在“歌曲与乐器”面板选择第 17 项“全局引擎”或第 18–25 项“通道 1–8 引擎”用 `← / →` 循环切换（跟随乐器/全局 或 18 种引擎）；快捷键 `Alt+G` 循环全局引擎、`Alt+E` 循环当前光标通道引擎。顶栏显示 `引擎 …` 与 `通道引擎 CHx` 标签（启用覆盖时高亮），通道硬件与编码面板和试听/播放使用实际生效引擎
- **按键发声开关（默认开启）**：按 `Alt+P` 或到“歌曲与乐器”面板第 16 项 `按键发声` 切换开 / 关，并持久化保存到 `~/.config/rkt/config.json`。开启时，输入音符、切换乐器（`[` / `]`）、在编曲面板（Pattern）或歌曲与乐器面板按音符键、调整合成参数都会即时试听对应输出音频（连续输入替换前一个预听音，示波器同步显示）；关闭后为静默编辑、不自动播放；显式 `Enter` / `Ctrl+Enter` 试听不受此开关影响
- **单元格 / 整行试听**：方向键选中 Pattern 单元格后，`Enter` 试听当前格的输出音频，`Ctrl+Enter` 同时试听当前行全部通道的输出音频；支持多通道混合并同步活动指示与示波器
- **帮助信息排版**：教程与快捷键弹窗全屏清理背景、保留悬挂缩进并在窗口宽度内自动换行；快捷键按类别排列且每个功能只显示唯一规范键位；教程/弹窗导航提示固定显示在底部；CLI `--help` 同样按统一列宽排版
- **所有设置即时生效**：BPM/Speed/八度/乐器/合成引擎/占空比/ADSR/音量/FM/OPL2 参数在 ←→ 调整时立即应用到正在播放的通道，并在按键发声开启时触发试听；播放中修改参数会实时更新当前发声音色
- **撤回 / 重做**：`Ctrl+Z` 撤回上一步编辑，`Ctrl+Y` 重做（与历史记录位置同步）；历史步数不设上限（按内存增长），覆盖音符、OFF、清除、效果、参数调整、引擎、通道关闭、速度覆盖、Loop、Pattern 增删、章节增删改等；采样波形不重复占用历史内存
- **统一选中高亮指示器**：当前行/播放行色带、通道标题、选中单元格与示波器通道指示器统一使用选中配色；选中的通道/行/单元格以高亮反色条突出显示
- **标签式快捷键提示与分组小窗**：底栏最左侧直接显示全局快捷键（Space/Tab/l/Ctrl+Z/Y/Ctrl+T），其余功能以分类标签展示：`[Alt+1 文件]`、`[Alt+2 编辑]`、`[Alt+3 章节]`、`[Alt+4 视图]`、`[Alt+5 导出]`、`[Alt+6 历史]`、`[Alt+7 帮助]`。按 **`Alt+1`…`Alt+7`** 打开对应分类的**小窗口**，列出该组全部快捷键与功能说明；小窗内可用 `Alt+1`…`Alt+7` 直接切换分组、`↑↓`/`PgUp`/`PgDn` 滚动、`Esc` 关闭。`Ctrl+T` 仍可打开完整分类总览；每个功能只保留一个统一快捷键
- **简谱输入模式**：`Alt+J` 在键盘音符与简谱 1-7 之间切换；简谱 1-7 = 当前八度 C D E F G A B，0 = OFF，`8` / `9` 调整八度
- **编曲章节（Sections）**：
  - 章节保存名称 + order，随工程 JSON 保存，顶栏实时显示 `§ 章节名`
  - `Ctrl+B` 打开章节面板：`↑↓` 选择、`Enter` 跳转、`n` 新增、`r` 重命名、`d` 删除、`Esc` 关闭
  - 直接快捷键：`Alt+N` 在当前 order 新增章节，`Alt+M` 重命名当前章节，`Alt+X` 删除当前章节
- **一键清除**：`Ctrl+X` 一键清空当前 Pattern 全部 64×8 单元格并立即生效；`Delete` 只清除当前格
- **自适应顶栏/底栏**：顶部信息和标签式分类快捷键提示按窗口宽度自动换行；底栏左侧为全局快捷键直显，右侧为 Alt+1..7 标签；窗口缩放时实时重排
- **Rust 实现与性能**：核心跟踪器、18 种合成器、示波器、MOD/XM/IT/VGM/JSON/WAV 导入导出、历史时间线、界面与配置全部使用 Rust 原生实现；取消每次启动的 shell 探测（改为 Rust 遍历 PATH），历史快照直接跳过 PCM 采样克隆，绘制热路径避免深拷贝 Instrument，发布版启用 LTO + `codegen-units=1` + strip。仅音频设备输出（paplay/pw-play/aplay）与 MP3 编码/解码（ffmpeg/lame）按需调用系统编解码/音频后端，其余功能不依赖外部命令
- **播放时自动滚动**：播放时 Pattern 视图自动跟随当前播放行居中滚动，并跟随 order / pattern 切换；停止后停在当前位置，`>` 标记当前播放行
- **通道信息随窗口大小自动缩放**：
  - 宽屏：显示全部 8 个通道的完整信息（音符 / 乐器 / 效果），列宽随窗口自动加宽
  - 中等宽度：自动切换紧凑格式（保留全部信息，省略多余空格）
  - 窄屏：自动减少同时显示的通道数，标题精简显示当前 CH 范围，用左右方向键横向滚动访问全部 8 通道
  - 示波器列数、面板高度、控制项标签宽度也随窗口尺寸自动调整
- 示例曲使用全部 8 个通道（GB Pulse、NES Triangle、SID Pulse、NES Noise、OPL2 Bell、SID Saw、PC Speaker、GB Noise）
- 音符列 / 乐器列 / 效果列
- 效果器：Arpeggio `0xy`、Vibrato `4xy`、SlideUp `1xx`、SlideDown `2xx`、VolumeSlide `Axy`
- 示例曲 **Neon Keygen** 使用 GB Pulse、NES Triangle、SID Pulse、NES Noise、OPL2 Bell 等音色

### 3. 示波器

- **通道示波器直接位于对应通道列下方**：每个通道的示波器与上方通道列严格对齐，宽度与通道列完全一致
- **通道与示波器宽度随窗口自适应**：Pattern 面板占据主要宽度，通道列按窗口宽度自动加宽（紧凑/完整格式自适应）；每个通道列下方的示波器宽度同步等于该通道列宽度
- 按 `F10` 或 `o` 在三种模式间切换（普通界面中作用于通道下方示波器，全屏模式同样可用）：
  - **混合 (MIX)**：Pattern 底部的示波器区域显示单一混音波形
  - **全部通道 (ALL CH)**：每个可见通道列下方显示对应通道示波器（默认模式）
  - **活动通道 (ACTIVE)**：只显示当前有声音/正在发声的通道示波器，仍保持与通道列对齐
  - **全屏布局（`F12`）**：隐藏其他面板，8 个通道从最上到最下单独排列，每个占满窗口宽度，尽可能放大每个示波器；`F12` / `Esc` 退出
- 右侧栏最上方为 **通道硬件与编码** 面板（其下依次为简谱 · 实时、歌曲与乐器、历史记录）：逐通道实时显示引擎/硬件名称、当前乐器与音符、寄存器/编码摘要（GB NRxx、NES $40xx、SID PW/AD/SR、OPL2 ratio/idx、PCM 采样、PIT 分频等）以及当前 Pattern 格子的十六进制编码（音符 / 乐器 / 效果 / 参数 4 字节）；宽屏显示两行详情，窄屏自动压成单行并保持窗口宽度适配
- **通道硬件与编码面板下方新增「简谱 · 实时」面板**：将当前 Pattern 的各通道音符实时转换为简谱网格，标题显示当前行范围与 `1=C`；记号规则为 `1-7` = C D E F G A B、`#` 升号、`'` 高八度、`,` 低八度、`0` = OFF/休止、`·` = 空白；随光标/播放行自动滚动，编辑、撤回、切换 Pattern/Order 与播放时实时刷新，当前行/选中格高亮显示
- **通道示波器标题随信号实时高亮/变暗**：
  - 有信号（通道活跃或正在预听）时，标题（CH1…CH8）使用与 CH4 闪烁相同的选中高亮色（白字 + 深蓝背景），标记变为 ●
  - 无信号时标题立即降低为次要暗色，标记变为 ○
  - 播放中短促鼓点会像 CH4 一样随每次发声高亮、结束后变暗；所有通道行为完全一致
  - **只有标题名称的颜色/高亮会变化，示波器波形本身保持恒定颜色与稳定绘制，不闪烁**
- 波纹颜色统一使用主题强调色，不再随振幅变化（已取消振幅变色功能）
- Braille 点阵波形，实时刷新（约 30 FPS）
- 演奏时当前播放行以 `>` 标记，当前行/播放行色带横贯所有可见通道，并在播放时自动居中滚动

### 4. 双语界面

- 按 `F9` 在 **中文 / English** 间即时切换，偏好保存到 `~/.config/rkt/config.json`（兼容读取旧的 `~/.config/keygen-tui/config.json`）
- 启动参数：`--lang auto|zh|en`
- 帮助浮层、面板标题、设置项、状态消息、底部快捷键提示均双语

### 5. 导出格式

| 格式 | 快捷键 | 命令行参数 | 说明 |
| --- | --- | --- | --- |
| 工程 JSON | `Ctrl+S` | `--save-project` | 可导入（Ctrl+O / --load / --import）重新编辑 |
| WAV | `F3` | `--export-wav` | 16-bit 立体声 44.1kHz |
| 8 通道 MOD | `F4` | `--export-mod` | `8CHN` 扩展魔数（libopenmpt/OpenMPT/ffmpeg 支持），8 通道，乐器烘焙为 8-bit 采样 |
| FastTracker II XM | `F5` | `--export-xm` | 8 通道，delta 编码采样乐器 |
| Impulse Tracker IT | `F6` | `--export-it` | IT 2.14，sample mode，8 通道 pattern packing |
| VGM 芯片音乐 | `F7` | `--export-vgm` | YM3812 / AY8910 / SN76489 / Game Boy DMG / NES APU 寄存器级写入 + 精确 wait；内嵌 RKT 工程数据块，可在 RKT 中重新导入编辑 |
| MP3 | `F8` | `--export-mp3` | 先渲染 WAV，再调用 ffmpeg/libmp3lame（回退 lame） |
| 全部导出 | `F11` | `--export-all <DIR>` | 一次生成 json/wav/mod/xm/it/vgm/mp3 |

导出默认写入当前目录的 `export/<slug>.*`，其中 slug 来自曲名（如 `neon-keygen`）。

**VGM 说明：** VGM 没有标准 C64 SID 命令，因此 SID 音色在 VGM 中映射到最接近的 PSG（AY8910 音调 / SN76489 噪声）；OPL2/通用 FM → YM3812，Game Boy → DMG，NES → NES APU，PC Speaker → SN76489。**WAV / MP3 / MOD / XM / IT 均使用程序内置的真实 SID / OPL2 / GB / NES / PC Speaker 合成器渲染。**

### 6. rtop 风格界面

- 直接采用 rtop 源码 `src/ui/theme.rs` 的调色板：
  - 深色主题：蓝色强调 `#56B6FF`、绿色 `#56D38D`、黄色 `#F0C45C`、红色 `#FF6B81`、浅蓝信息 `#93B3FF`、次要文字 `#788492`、正文 `#E2E8F0`、边框 `#3A4652`、选中背景 `#243A4C` / 文字 `#FFFFFF`、监视高亮 `#FFD666` / `#3F3419`
  - 同时包含 rtop 的浅色主题配色，按 `COLORFGBG` 自动选择（与 rtop `theme = "auto"` 规则相同）
- 面板标题使用强调蓝色加粗，边框使用灰蓝色，选中行/单元格使用深蓝底白字
- 顶栏、折叠提示、状态消息、教程浮层的排版风格与 rtop 一致
- **非默认功能标签高亮**：播放、循环开、非默认示波器模式、简谱输入、切换后的语言、全屏、通道/全局引擎覆盖、通道静音等状态在顶栏、标题与控制项中以对应高亮色显示；默认/关闭状态使用普通次要颜色
- 所有面板、通道列、通道下方示波器与提示文本会随终端窗口大小自动缩放重排

### 7. 文件操作、导入与文件信息

#### 文件操作与快捷键

| 操作 | 快捷键 | 行为 |
| --- | --- | --- |
| 打开 / 导入 | `Ctrl+O` | 输入路径导入支持格式（相对/绝对/`~`） |
| 关闭项目 | `Ctrl+W` | 停止播放并回到新建空白项目 |
| 保存 | `Ctrl+S` | 保存当前 JSON 工程；未保存或非 JSON 来源时弹出另存为 |
| 另存为 | `Alt+S` | 保存到新路径并切换当前文件（原文件保留） |
| 保存重命名 | `Alt+R` | 保存到新路径，删除旧 JSON 并切换（源模块/音频文件不会被删除） |
| 另存重命名 | `Alt+A` | 另存一份新文件名副本，保留原文件与当前编辑路径 |
| 路径对话框 | `Enter` / `Esc` / `Ctrl+U` | 确认 / 取消 / 清空；支持左右/Home/End 移动光标与 Backspace/Delete |

> 每个功能只保留一个统一快捷键，避免重复绑定。`Ctrl+T` 可随时打开快捷键分类弹窗查看全部快捷键与功能说明。

#### 支持导入的格式

- **JSON**：完整恢复可编辑工程（含乐器、采样与 Pattern）
- **MOD**：解析 4/6/8CHN 等通道数、Pattern、Order、音符、效果与采样乐器
- **XM**：解析 Pattern、Order、乐器、采样（含 8/16-bit delta 采样解码）
- **IT**：解析 sample mode 的 Pattern、Order、采样与效果器
- **WAV**：解码 PCM 8/16/24/32-bit 或 float32，生成可播放/编辑的 Sample/PCM 工程
- **MP3**：通过 ffmpeg 解码为 WAV 采样，生成可播放/编辑的 Sample/PCM 工程
- **VGM**：RKT 导出的 VGM 内嵌了自定义数据块中的可编辑工程数据，可导入继续编辑；没有内嵌工程数据的外部 VGM 会提示无法编辑

MOD/XM/IT 的 Pattern 最多映射到 8 个通道；模块采样与 WAV/MP3 使用内置 Sample/PCM 采样器乐器，可在 Tracker 中修改音符、八度、效果与其他通道，再导出任意格式。导入原始模块/音频文件不会被覆盖。

#### 主界面文件信息

顶栏第三行实时显示：

```text
 格式: JSON  ·  大小: 138.9 KB  ·  文件: /path/to/project.json
```

- 格式：`JSON / MOD / XM / IT / WAV / MP3 / VGM / NEW`
- 大小：每帧从磁盘读取当前文件真实大小并格式化（B / KB / MB / GB），文件被外部修改或保存后立即更新
- 文件：当前路径；未保存时显示 `(未保存)`
- 编辑后未保存时追加 `· 已修改 *`；若当前 Pattern 的某些通道存在未保存修改，顶栏改为显示 `已修改 CH1,CH3 *` 并以黄色高亮，同时主界面 Pattern 通道标题中对应列标签（CH1…CH8）以**黄色高亮**显示，一眼识别被修改的通道；保存/另存/加载/关闭或撤回回原始状态后自动恢复；通道引擎/全局引擎/通道关闭的修改也计入对应通道
- 命令行同样支持导入：`rkt --load/--import FILE`，可与无界面导出组合使用

### 8. 内置详细教程（中英双语 12 页）

按 `F1` 或 `?` 打开，覆盖应用操作与编曲教学：

1. 快速开始：启动参数、界面区域、第一次操作流程
2. 操作与快捷键：全局、Pattern、歌曲与乐器面板全部按键
3. 界面、自动缩放与示波器：响应式通道、通道下方等宽示波器、播放滚动、全屏示波器、统一波纹色
4. 编曲基础：BPM/Speed/tick、4/4 鼓点、音符输入、OFF、Pattern 与 Order
5. 8 通道分工与示例曲拆解：Neon Keygen 每通道角色、和弦进行、编排思路
6. 编曲教程：旋律、低音、鼓组、和声与结构写法
7. 效果器与音色设计：0xy/4xy/1xx/2xx/Axy、ADSR、duty、FM/OPL2 参数与引擎家族
8. 从零编一首歌：步骤化流程（鼓 → 低音 → 和声 → 旋律 → 变化 → 试听导出）
9. 导出、命令行、配置与排错：所有格式、依赖、语言配置、音频后端、8CHN/VGM 说明
10. 文件操作与导入：打开/关闭/保存/另存/重命名、路径对话框、文件格式与实时大小、各格式导入行为
11. 章节、简谱、按键发声与预听、清除：章节管理、简谱 1-7 输入、按键发声开关与显式试听、设置实时应用、一键清除
12. 撤回、重做、历史记录与快捷键分类弹窗：Git 风格历史面板（Tab 聚焦、↑↓ 选择、Enter 回溯、灰色后续记录）、分类快捷键弹窗、底栏分类提示、单色示波器

教程内操作：`←`/`→` 翻页，`↑`/`↓` 逐行滚动，`PgUp`/`PgDn` 快速滚动，`1`-`9` 直接跳页，`Home` 回到顶部，`F1`/`Esc` 关闭。

## 构建与运行

项目位置：`/DATA/GIT/repos/RKT`（同时提供小写软链接 `/DATA/GIT/repos/rkt`），Cargo 包名与可执行文件名为小写 `rkt`；发布版同时安装/链接到 `~/.local/bin/rkt`，可直接运行 `rkt`。

```bash
cd /DATA/GIT/repos/RKT
cargo build --release --offline
./target/release/rkt            # 默认示例曲，中文/英文按 locale 与配置
./target/release/rkt --lang zh
./target/release/rkt --new
./target/release/rkt --no-audio # 静默模式，示波器仍工作
./target/release/rkt --load out/neon-keygen.json
```

实时播放优先通过 `paplay` / `pw-play` / `aplay` 管道输出 44.1kHz 立体声 PCM；无音频后端时自动静默时钟降级。

无界面导出：

```bash
./target/release/rkt --export-all out
./target/release/rkt --export-wav out/a.wav --export-xm out/a.xm
./target/release/rkt --export-it out/a.it --export-vgm out/a.vgm --export-mp3 out/a.mp3
```

## 快捷键

### 全局

| 键 | 作用 |
| --- | --- |
| `Space` | 从光标所在 order/row 播放或停止 |
| `Tab` | 切换面板焦点：Pattern 编曲 → Song & Instrument → 历史记录 → Pattern |
| `l` | 开关整曲循环 |
| `Alt+P` | 按键发声 开 / 关（默认开启；开启后输入音符与调整设置即时试听） |
| `Alt+G` | 循环切换全局引擎（跟随乐器 / 18 种引擎） |
| `Alt+E` | 循环切换当前光标通道的引擎（跟随全局 / 乐器 / 18 种引擎） |
| `Alt+D` | 关闭 / 启用当前光标通道（关闭后不发声） |
| `Alt+T` | 循环切换当前行速度覆盖（跟随章节/全局 / 1–16 ticks/行） |
| `[` / `]` | 上一个 / 下一个乐器 |
| `8` / `9` | 降 / 升当前输入八度（低八度 / 高八度） |
| `F1` | 打开/关闭内置详细教程（12 页双语，`←→` 翻页，`↑↓/PgUp/PgDn` 滚动，`1-9` 跳页，`Esc` 关闭） |
| `Ctrl+Z` | 撤回上一步编辑 |
| `Ctrl+Y` | 重做被撤回的编辑 |
| `Ctrl+T` | 打开/关闭按类别组织的快捷键参考弹窗（列出快捷键与功能说明，`Esc` 关闭） |
| `Alt+1` | 打开「文件」快捷键标签小窗 |
| `Alt+2` | 打开「编辑」快捷键标签小窗 |
| `Alt+3` | 打开「章节」快捷键标签小窗 |
| `Alt+4` | 打开「视图」快捷键标签小窗 |
| `Alt+5` | 打开「导出」快捷键标签小窗 |
| `Alt+6` | 打开「历史」快捷键标签小窗 |
| `Alt+7` | 打开「帮助」快捷键标签小窗 |
| `Ctrl+B` | 打开/关闭编曲章节面板（内部 `← / →` 调整章节速度） |
| `Alt+N` | 在当前 order 新增章节 |
| `Alt+M` | 重命名当前章节 |
| `Alt+X` | 删除当前章节 |
| `Alt+J` | 切换音符输入：键盘音符 ↔ 简谱 1-7 |
| `Ctrl+X` | 一键清除当前 Pattern（`Delete` 清除当前单元格） |
| `Ctrl+O` | 打开 / 导入支持的文件 |
| `Ctrl+W` | 关闭当前项目 |
| `Ctrl+S` | 保存当前 JSON 工程（必要时弹出另存为） |
| `Alt+S` | 另存为 |
| `Alt+R` | 保存并重命名 |
| `Alt+A` | 另存并重命名（副本） |
| `F3` | 导出 WAV |
| `F4` | 导出 MOD |
| `F5` | 导出 XM |
| `F6` | 导出 IT |
| `F7` | 导出 VGM |
| `F8` | 导出 MP3 |
| `F9` | 切换中文 / English（自动保存偏好） |
| `F10` | 切换示波器：混合 / 全部通道 / 活动通道 |
| `F12` | 切换全屏示波器（8 通道从上往下单独排列，最大化每个示波器；`Esc` 退出） |
| `F11` | 导出全部格式 |
| `Ctrl+C` | 退出 |

### Pattern 编曲面板

| 键 | 作用 |
| --- | --- |
| 方向键 | 移动光标（行 / 通道） |
| `PgUp` / `PgDn` / `Home` / `End` | 翻页 / 首尾行 |
| `Z S X D C V G B H N J M` | 当前八度 C..B |
| `Q 2 W 3 E R 5 T 6 Y 7 U` | 高一个八度 C..B |
| `0` | note off（`OFF`） |
| `Enter` | 试听当前选中格的输出音频 |
| `Ctrl+Enter` | 试听当前整行全部通道的输出音频 |
| `Delete` | 清空当前格 |
| `f` | 循环效果：`---` / Arp 47 / Vib 44 / SlideUp 08 / SlideDown 08 / VolSlide 03 |
| `Ctrl+←` / `Ctrl+→` | 上一个 / 下一个 order 槽 |
| `Ctrl+N` / `Ctrl+D` | 新增空 pattern / 复制当前 pattern |

### Song & Instrument 面板

| 键 | 作用 |
| --- | --- |
| `↑` / `↓` | 选择设置项 |
| `←` / `→` | 调整当前值 |
| `Home` / `End` | 第一项 / 最后一项 |

设置项：BPM、Speed（ticks/row）、Octave、Instrument、Synth engine、Pulse duty、Attack、Decay、Sustain、Release、Volume、FM ratio、FM index、FM feedback、OPL2 waveform。与当前合成引擎不相关的参数会以暗色显示。

## 目录结构

```
src/
├── main.rs     命令行入口：TUI / 各格式无界面导出 / --lang
├── song.rs     曲谱模型、18 种合成引擎（含 Sample/PCM）、乐器参数、示例曲
├── import.rs   导入 JSON / MOD / XM / IT / WAV / MP3 / VGM 解析器
├── synth.rs    芯片/FM 合成器、效果器、Tracker Renderer、分通道帧输出
├── audio.rs    实时音频线程（系统播放器管道）与每通道示波器缓冲
├── export.rs   WAV / MOD / XM / IT / MP3 / 工程 JSON 导出
├── vgm.rs      VGM 1.71 多芯片寄存器级导出
├── i18n.rs     中英文双语与语言偏好持久化
├── theme.rs   与 rtop src/ui/theme.rs 相同的深浅色调色板
├── shortcuts.rs 按类别组织的双语快捷键参考数据
├── tutorial.rs 内置双语详细教程（12 页：操作 + 编曲教学 + 文件导入 + 章节/简谱/预听 + 撤回/快捷键弹窗）
└── tui.rs      rtop 风格 ratatui 界面、8 通道示波器、教程、交互
```

## 测试

```bash
cargo test --offline
```

测试覆盖：音名往返、8 通道示例曲完整性、全部 18 种合成引擎非静音、即时预听音频、播放中参数即时更新、Renderer 终点、WAV / 8CHN MOD / XM / IT 头与魔数、VGM 头与流结构、工程 JSON 往返、各格式导入往返（MOD/XM/IT/VGM/WAV）、键位映射、简谱映射、示波器模式循环、撤销/重做与快捷键分类弹窗逻辑、双语教程页完整性等。

## 样例文件

`out/` 中提供由示例曲 `Neon Keygen` 导出的全部格式：

- `out/neon-keygen.wav`
- `out/neon-keygen.mp3`
- `out/neon-keygen.mod`
- `out/neon-keygen.xm`
- `out/neon-keygen.it`
- `out/neon-keygen.vgm`
- `out/neon-keygen.json`