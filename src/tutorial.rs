//! Built-in concise bilingual help tutorial (13 pages).

use crate::i18n::Lang;

const ZH: &[(&str, &str)] = &[
    (
        "程序说明与运行",
        r#"RKT (RUST-KEYGEN-TUI) 是运行在终端中的 8 通道 Tracker 编辑器、软件合成器与示波器。
运行参数示例：
  rkt                载入内置示例曲 Neon Keygen
  rkt --new          新建空白工程
  rkt --lang zh|en   指定界面语言
  rkt --no-audio     不启动音频输出进程
  rkt --load FILE    导入 JSON/MOD/XM/IT/WAV/MP3/VGM
  rkt --help         查看命令行选项摘要
界面结构：
  顶栏 2 行：项目/格式信息；带快捷键提示的开关标签
  中间 6 个面板：示波器、编曲、简谱、硬件编码、歌曲与乐器、历史记录
  底栏 3 行：F1-F12 全局快捷键与状态；当前焦点窗口的主要快捷键提示
数据与输出：
  8 通道 × 64 行 Pattern；多个 Pattern 与 order；BPM、Speed、章节速度/行数覆盖
  18 种软件合成引擎与 Sample/PCM 乐器；内部 44.1 kHz 立体声 PCM
  可导入 JSON/MOD/XM/IT/WAV/MP3/VGM（RKT 嵌入工程精确恢复，外部 VGM 芯片寄存器流近似转换）；可导出 JSON/WAV/MOD/XM/IT/VGM/MP3
当前限制：
  仅键盘操作，无鼠标；无 MIDI、录音、插件、SoundFont；界面不能新建/删除乐器或编辑采样波形
  实时音频依赖外部 paplay/pw-play/aplay；MP3 导入需要 ffmpeg，导出需要 ffmpeg 或 lame"#,
    ),
    (
        "全局快捷键",
        r#"字母快捷键忽略大小写；斜线两侧为等价键。
  Esc                 关闭当前面板；否则停止或取消当前操作
  F1 / Ctrl+N         新建项目
  F2 / Ctrl+O         输入路径打开或导入文件；面板内可用 ls/cd/pwd/chmod/help 命令与 Tab 补全
  F3 / Ctrl+S         保存 / 另存为 JSON 工程
  F4 / Ctrl+Q         关闭项目（保存提示、项目历史或退出确认）
  F5 / Ctrl+R         重置工程、主题与布局为默认
  F6 / Ctrl+E         重命名项目（不重命名磁盘文件）
  F7 / Ctrl+D         打开导出面板（写入 export/ 目录）
  F8 / Ctrl+L         整曲循环开关
  F9 / Ctrl+K         示波器模式：MIX / ALL CH / ACTIVE
  F10 / Ctrl+P        全屏示波器开关
  F11 / Ctrl+U        中文 / English 切换
  F12 / ?             打开/关闭本教程
  Ctrl+F12 / Ctrl+?   当前窗口可搜索帮助面板
  Ctrl+1/2/3          聚焦编曲 / 歌曲与乐器 / 历史记录
  Ctrl+8              最大化/恢复当前焦点窗口（仅上述三种焦点窗口）
  Ctrl+9              循环切换 5 套主题（各自含背景色）
  Ctrl+0              布局调整模式；终端拦截时用 Alt+0 或 Ctrl+Shift+0
  h/← l/→ k/↑ j/↓     移动/调整数值（k 上、j 下）
  Ctrl+C              立即退出程序（应急退出键）"#,
    ),
    (
        "编曲窗口快捷键",
        r#"仅当焦点在编曲窗口（Ctrl+1）时生效；字母忽略大小写。
  1-7      按简谱在当前格输入当前八度音符（C D E F G A B）
  0        写入 OFF（休止/断音）
  8 / 9    记录循环段落起点 / 终点；Esc 取消；仅保存在内存
  Enter    打开音符/效果代码面板
  \        按键发声开关（默认开启）
  Tab      打开搜索面板
  = / -    BPM 增加 / 降低（范围 40..300）
  u / d    当前格音符八度升 / 降（MIDI 0..127）
  Backspace 删除音符与乐器编号，保留效果
  Del      清除整格（音符、乐器、效果）
  x / o    删除当前行 / 在当前行下方插入空行
  q / e    切换到上一 / 下一章节
  [ / ]    删除当前章节标记 / 在当前章节后新增章节并切换
  Space    播放/停止；有循环段落时只播放该段；循环开关开启时循环
  f / g    试听当前格 / 当前行全部通道（均含效果）
  s        当前通道静音开关
  z / t    历史回滚 / 恢复（内存历史）
  c / v    复制 / 粘贴当前格（应用剪贴板，不写入系统剪贴板）
  , / .    当前章节速度增加 / 降低（1..16，0 恢复跟随全局）
  b        循环切换当前通道引擎并试听"#,
    ),
    (
        "音符/效果代码面板",
        r#"按 Enter 打开；编辑当前单元格的 音符(3) + 乐器(2) + 效果(3)。
支持紧凑格式与空格分隔：
  C-404445      C-4 04 445
  G-403047      G-4 03 047
音符值：C-4..G-9 范围内 MIDI 0..127 的自然音/升号（如 C#4）、OFF、... 或 --- 清空。
乐器值：01..N（当前工程乐器），-- / .. / 00 表示无乐器。
效果值：0xx 琶音、4xx 颤音、1xx 滑音升、2xx 滑音降、Axx 音量滑、--- 无效果；xx=00..FF。
实时提示：
  光标在音符字段：显示全部支持音符、OFF、...、---；
  音符输入完整后：显示当前工程全部乐器编号与名称；
  乐器输入完整后：显示全部效果类型与参数范围；
  每项显示为“编码：说明”，项间用“ || ”分隔，不显示括号。
编辑：
  ←/→/Home/End 移动光标；在已有非空白字符上输入会原地覆盖该字符；
  Backspace 删除左侧字符；Delete 删除光标处字符；Ctrl+U 清空。
  Enter 校验并写入当前格后关闭；Esc 关闭放弃；格式错误时保持面板打开并显示错误。"#,
    ),
    (
        "Tab 搜索面板",
        r#"在编曲窗口按 Tab 打开搜索面板；Esc 关闭。
搜索：输入关键字，不区分大小写匹配所有通道的单元格字段。
字段表头：通道、行、代码、简谱、引擎、硬件编码。
结果显示：
  每个结果占一行，不重复字段名；字段内容按表头顺序对齐；
  行号与编曲网格一致，从 00 开始（如 31 对应 Pattern 第 31 行）；
  面板宽度不足时用 ←/→ 方向键横向滚动，表头与结果同步移动。
选择与操作：
  ↑/↓ 选择结果（仅一个结果时自动选中）；
  Enter 跳转到对应通道和格子并关闭面板；
  Tab 单次试听当前选中的音符/乐器/引擎/效果（不循环、不切换引擎）；
  Esc 关闭。
说明：旧快捷键规范中 Tab 另有“按住显示格子/通道详情”条目，与搜索冲突；
当前仅实现搜索面板，未实现按住详情。"#,
    ),
    (
        "章节、循环段落与历史",
        r#"章节（Sections）：
  Section 是绑定到 order 槽的名称标记，可带章节速度（1..16）与播放行数（1..1024）。
  行数超过 64 时循环播放 64 行 Pattern；优先级：行速度 > 章节速度 > 全局 Speed。
  q / e：按 Section 的 order 切换上一个/下一个章节。
  [：删除当前 order 槽的章节标记；]：在当前章节后新增章节标记并切换。
  , / .：调整当前章节速度；也可在歌曲与乐器面板调整章节速度与行数。
循环段落：
  8 记录起点，移动光标后按 9 记录终点；Esc 取消；
  记录仅保存在当前进程内存，不写入工程 JSON，切换/打开项目后清空；
  Space 播放时若存在循环段落，只播放该范围；循环开关开启时循环该范围。
历史、剪贴板：
  z / t 在编曲窗口进行历史回滚/恢复；历史随打开/关闭项目重置，不保存到 JSON。
  c / v 使用应用内单格剪贴板；不读写系统剪贴板，退出时清空。
  Backspace 删除音符与乐器编号并保留效果；Del 清除整格。"#,
    ),
    (
        "歌曲与乐器面板",
        r#"按 Ctrl+2 聚焦；↑/↓ 或 j/k 选择，←/→ 或 h/l 调整数值。
面板共 36 项：
  1-5   BPM、Speed、输入八度、当前乐器编号、合成引擎
  6-15  当前乐器参数：脉冲占空比、Attack、Decay、Sustain、Release、Volume、
        FM ratio、FM index、FM feedback、OPL2 波形（仅对应引擎类型可调）
  16    按键发声开关（默认开）
  17    全局引擎（跟随乐器或指定合成引擎）
  18-25 通道 1-8 引擎覆盖
  26-33 通道 1-8 静音
  34    当前行速度覆盖（1..16 或跟随章节/全局）
  35    当前章节速度（1..16 或跟随全局）
  36    当前章节行数（1..1024）
优先级：
  引擎：通道引擎 > 全局引擎 > 乐器自带引擎。
  通道静音：静音通道不进入播放/试听/导出的实际发声。
  速度：行速度 > 章节速度 > 全局 Speed。
修改在按键发声开启且适用时触发预听；参数应用到后续/当前渲染。"#,
    ),
    (
        "合成器与效果器原理",
        r#"18 种软件合成引擎：
  PSG/通用：Pulse、Triangle、Saw、Noise（LFSR）、FM 2-op
  AdLib/OPL2：2-op FM（ratio、index、feedback、4 种 OPL2 波形）
  C64 SID：Pulse、Saw、Triangle、Noise（23-bit LFSR）
  Game Boy：Pulse、Triangle（4-bit 阶梯波）、Noise（15-bit LFSR）
  NES：Pulse、Triangle、Noise
  PC Speaker：方波
  Sample/PCM：播放导入的 PCM 样本（线性插值，无循环点，播完停止）
渲染：
  内部 44.1 kHz 立体声浮点 PCM；每格音符触发对应引擎/乐器，按 ADSR 与音量输出；
  示波器读取渲染线程写入的混音/分通道环形缓冲，不分析外部音频。
效果：
  0xx Arpeggio：按 tick 在三音间循环切换；
  4xx Vibrato：相位调制音高；1xx/2xx SlideUp/SlideDown：渐进音高偏移；
  Axx VolumeSlide：高半字节升音量/低半字节降音量。
说明：这些是内置软件算法实现，目标是芯片风格声音生成，不是硬件逐周期仿真。
  模块导出会把乐器烘焙为 8-bit 单采样 PCM，不保留内部合成参数。"#,
    ),
    (
        "示波器、布局与主题",
        r#"示波器：
  位于编曲窗口上方并与 Pattern 通道列对齐；F9 切换 MIX / ALL CH / ACTIVE；
  F10 全屏显示 8 个通道示波器；数据源为程序渲染的 PCM 环形缓冲。
布局：
  固定顶栏 2 行、底栏 3 行；面板区域宽度 >=76 列时双列，否则单列堆叠；
  简谱/历史窗口在高度足够时内容区固定 8 行；硬件面板始终显示 8 个通道；
  Ctrl+8 仅最大化/恢复 编曲、歌曲与乐器、历史记录 三个焦点窗口。
  Ctrl+0 布局调整模式：
    当前焦点窗口为目标（Ctrl+1/2/3 可切换焦点）；
    ←/→ 减少/增加宽度；↑/↓ 减少/增加高度；
    Alt+方向键 与相邻窗口交换分割树叶节点（对调位置）；
    布局为平铺分割树，受影响窗口同步缩放；所有窗口铺满面板区域；
    Ctrl+0 / Alt+0 / Ctrl+Shift+0 保存到 layout.json 并退出；Esc 取消本次调整。
主题：
  Ctrl+9 循环 5 套：默认自动深浅 / 亮色 / 黑客绿 / 琥珀 / 单色；各自带背景色并绘制整帧。
  NO_COLOR 存在时 crossterm 关闭颜色输出（界面单色）。"#,
    ),
    (
        "文件操作与项目历史",
        r#"F2 打开/导入：输入文件路径（相对/绝对/~）回车打开；无图形文件浏览器。
面板内文件命令（不离开界面，相对路径基于面板当前目录，cd 不改变进程 cwd）：
  ls [-a] [PATH]              列出权限/大小/名称（目录以 / 结尾）
  cd [DIR]                    切换面板当前目录（支持 ~、..；无参数返回 HOME）
  pwd                         显示当前目录
  chmod [-R] MODE PATH...     修改权限，如 chmod 644 file、chmod +r file、chmod -R u+rwx dir
  help                        显示命令帮助
  结果选择：ls/Tab 列出的文件与目录可用 ↑/↓ 选择（路径填入输入行，高亮并自动滚动）；
  Enter 打开选中文件；选中目录会进入并自动 ls；也可直接输入已显示结果名称或路径（Tab 补全）后 Enter 打开；
  无结果时 ↑/↓ 用于命令历史；PgUp/PgDn 滚动输出；不调用 shell（无通配符/管道/任意命令）。
F3 保存/另存为：保存 JSON 工程（ProjectFile version 1, app "rkt"）。
F4 关闭：
  有未保存修改时提示 保存并关闭 / 不保存并关闭 / 取消；
  当前无 JSON 路径时“保存并关闭”先进入另存为提示，保存后需再次按 F4/Ctrl+Q；
  项目历史：新建/打开前将当前非空项目压入内存栈（最多 32 个）；
  有历史时关闭当前并返回上一项目；无历史且无路径时显示退出确认。
F5 重置：工程恢复默认值，主题恢复默认，删除 layout.json；保留语言偏好。
F6 重命名：只修改工程名称/导出 slug，不重命名已有磁盘文件。
F7 导出面板：选择 JSON/WAV/MOD/XM/IT/VGM/MP3/ALL，输出到当前工作目录 export/。
配置与文件：
  ~/.config/rkt/config.json（或 $XDG_CONFIG_HOME/rkt/config.json）：lang、key_audition、theme；
  ~/.config/rkt/layout.json：Ctrl+0 保存的平铺布局树；
  旧路径 ~/.config/keygen-tui/config.json 可兼容读取。"#,
    ),
    (
        "导入与导出格式",
        r#"JSON：完整保存/恢复工程（含乐器采样 PCM 数据）。
WAV：导出 16-bit 立体声 44.1 kHz；导入支持 PCM 8/16/24/32-bit 与 float32，多声道混合为单声道。
MOD：导入 4/6/8CHN 等（最多映射 8 通道）与样本；导出固定 8CHN、最多 31 个 8-bit 单采样乐器。
XM：导入 Pattern/Order/采样（8/16-bit delta）；导出 8 通道、最多 128 个 8-bit 单采样乐器。
IT：导入 sample mode；导出 IT 2.14 sample mode、8 通道、8-bit 样本。
VGM：导出 VGM 1.71 寄存器流并嵌入可编辑工程 JSON（C64 SID 映射到 AY8910/SN76489，
  OPL2/FM -> YM3812，Game Boy -> DMG，NES -> NES APU，PC Speaker -> SN76489）；
  导入优先读取嵌入工程数据；外部 VGM 由 vgm_import.rs 解析 SN76489/AY8910/YM3812/GB DMG/NES APU
  寄存器流，转换为 BPM=120/Speed=4 的可编辑 Pattern（最多 8 声部，近似转换，不还原完整包络/效果/PCM）。
MP3：导入需要 ffmpeg（解码为 WAV 后生成单 Sample/PCM 工程）；
  导出先写临时 WAV，再调用 ffmpeg libmp3lame 192k，失败时尝试 lame。
限制：模块导入只映射 8 通道和 5 种效果，忽略其它效果/包络/采样循环；
  模块导出把乐器烘焙为单采样，不保留内部合成器参数/包络/循环；
  WAV/MP3 采样工程为单采样乐器；采样器无循环播放。"#,
    ),
    (
        "配置、音频与终端兼容",
        r#"音频播放：
  后台线程按约 10 ms 时间片渲染 PCM，写入 paplay、pw-play 或 aplay 的标准输入（raw s16le 44.1 kHz 立体声）。
  播放器不存在或写入失败时转为静默运行：状态栏显示静默原因，渲染/时钟/示波器仍工作。
  --no-audio 不启动任何播放器；导出不依赖音频设备。
  MP3 导入需要 ffmpeg；MP3 导出需要 ffmpeg（libmp3lame）或 lame。
键盘与终端：
  应用推送完整 Kitty 键盘增强标志并规范化 Shift 组合键；
  部分终端不转发 Ctrl+数字键；foot 会拦截 Ctrl+0，使用 Alt+0 或 Ctrl+Shift+0 代替；
  F1-F12 可被终端/桌面环境占用，需在终端配置中放行。
颜色：
  界面使用 RGB 颜色与 5 套主题背景；终端不支持 truecolor 时由终端降级显示；
  NO_COLOR 环境变量会使 crossterm 关闭颜色输出（单色界面）。
范围：
  仅键盘操作，无鼠标事件；不读取系统音频或外部输入；没有 MIDI/录音/插件功能。"#,
    ),
    (
        "帮助与已取消快捷键",
        r#"程序内帮助：
  F12 / ? 打开本教程（13 页；←/→ 或 h/l 翻页，↑/↓ 或 j/k 滚动，1-9 跳页，Home 顶部，F12/Esc 关闭）。
  Ctrl+F12 / Ctrl+? 打开当前窗口可搜索帮助：输入英文或快捷键关键字搜索，↑/↓ 选择，
  Enter 执行可模拟的单键命令，Esc 关闭。
文档：
  README.md：程序功能、实现原理、能做什么与不能做什么；
  INSTALL.md：环境、依赖、安装/更新/卸载、常见问题；
  HELP.md：当前快捷键、实现细节、限制与已取消快捷键清单。
已取消的旧快捷键：
  旧 F1/F3-F8/F11 帮助与分格式导出、旧 F9/F10/F12 语言/示波器/全屏分配；
  旧 Tab 焦点切换、Ctrl+Z/Y 撤销重做、Ctrl+N/D/E/W/B/T/X 等旧功能键；
  所有未列出的 Alt+*、键盘钢琴键、#/b 简谱前缀、旧 PgUp/PgDn/Home/End 导航；
  Tab 的“按住显示详情”未实现；Ctrl+C 作为应急退出键保留。
当前快捷键以本页与 HELP.md 为准。"#,
    ),
];

const EN: &[(&str, &str)] = &[
    (
        "Overview & Running",
        r#"RKT (RUST-KEYGEN-TUI) is an 8-channel terminal tracker, software synthesizer and oscilloscope.
Run examples:
  rkt                load the built-in Neon Keygen demo
  rkt --new          start with an empty project
  rkt --lang zh|en   choose interface language
  rkt --no-audio     do not start the audio output process
  rkt --load FILE    import JSON/MOD/XM/IT/WAV/MP3/VGM
  rkt --help         show CLI options summary
Layout:
  Header: 2 lines (project/format info; toggle tags with shortcut hints)
  Six panels: scope, Pattern, jianpu, hardware codes, song & instrument, history
  Footer: 3 lines (F1-F12 global shortcuts + status; focused-window shortcut hints)
Data and output:
  8 channels x 64-row Patterns; multiple Patterns and order list; BPM, Speed, section/row speed overrides
  18 software synth engines and Sample/PCM instruments; internal 44.1 kHz stereo PCM
  Import JSON/MOD/XM/IT/WAV/MP3/VGM (embedded RKT project restored exactly; external VGM chip registers approximated); export JSON/WAV/MOD/XM/IT/VGM/MP3
Current limits:
  Keyboard-only TUI (no mouse); no MIDI, recording, plugins or SoundFonts; no instrument create/delete or waveform editor
  Real-time audio needs external paplay/pw-play/aplay; MP3 import needs ffmpeg; export needs ffmpeg or lame"#,
    ),
    (
        "Global Shortcuts",
        r#"Letter shortcuts are case-insensitive; keys separated by "/" are equivalents.
  Esc                 close active panel; otherwise stop or cancel current operation
  F1 / Ctrl+N         new project
  F2 / Ctrl+O         open or import a file by path; inside prompt: ls/cd/pwd/chmod/help commands and Tab completion
  F3 / Ctrl+S         save / save as JSON project
  F4 / Ctrl+Q         close project (save prompt, project history or exit confirmation)
  F5 / Ctrl+R         reset project, theme and layout to defaults
  F6 / Ctrl+E         rename project (does not rename the file on disk)
  F7 / Ctrl+D         open export panel (writes to export/ directory)
  F8 / Ctrl+L         song loop toggle
  F9 / Ctrl+K         oscilloscope mode: MIX / ALL CH / ACTIVE
  F10 / Ctrl+P        fullscreen scopes toggle
  F11 / Ctrl+U        switch Chinese / English
  F12 / ?             open/close this tutorial
  Ctrl+F12 / Ctrl+?   searchable current-window help panel
  Ctrl+1/2/3          focus Pattern / Song & Instrument / History
  Ctrl+8              maximize/restore focused window (only those three focusable windows)
  Ctrl+9              cycle 5 themes (each includes its own background color)
  Ctrl+0              layout edit mode; if captured by terminal use Alt+0 or Ctrl+Shift+0
  h/← l/→ k/↑ j/↓     move / adjust value (k up, j down)
  Ctrl+C              immediate quit (emergency exit key)"#,
    ),
    (
        "Pattern Window Shortcuts",
        r#"Only active when Pattern is focused (Ctrl+1); letters are case-insensitive.
  1-7       enter jianpu note at current octave (C D E F G A B)
  0         write OFF (rest / note off)
  8 / 9     record loop range start / end; Esc cancels; memory only
  Enter     open note/effect code panel
  \         key audition toggle (default on)
  Tab       open search panel
  = / -     BPM increase / decrease (range 40..300)
  u / d     raise / lower current cell octave (MIDI 0..127)
  Backspace delete note and instrument, keep effect
  Del       clear whole cell (note, instrument, effect)
  x / o     delete current row / insert blank row below
  q / e     switch to previous / next section
  [ / ]     delete current section marker / insert section marker after and switch
  Space     play/stop; loop range only if recorded; loops when loop toggle is on
  f / g     audition current cell / all channels of current row (including effects)
  s         mute/unmute current channel
  z / t     history rollback / restore (in-memory history)
  c / v     copy / paste current cell (application clipboard, not system clipboard)
  , / .     increase / decrease current section speed (1..16, 0 follows global)
  b         cycle current channel engine and audition"#,
    ),
    (
        "Note/Effect Code Panel",
        r#"Press Enter to edit current cell as Note(3) + Instrument(2) + Effect(3).
Compact and spaced formats are accepted:
  C-404445      C-4 04 445
  G-403047      G-4 03 047
Note values: natural notes/sharps within MIDI 0..127 (C-4..G-9, e.g. C#4), OFF, ... or --- to clear.
Instrument values: 01..N (project instruments), -- / .. / 00 = no instrument.
Effect values: 0xx arpeggio, 4xx vibrato, 1xx slide up, 2xx slide down, Axx volume slide, --- none; xx=00..FF.
Live hints:
  cursor in note field: lists all supported notes, OFF, ..., ---;
  after complete note: lists all project instruments by number and name;
  after complete instrument: lists all effect families and parameter ranges;
  each item is shown as "code:description", separated by " || ", without parentheses.
Editing:
  ←/→/Home/End move cursor; typing on an existing non-space character overwrites it;
  Backspace deletes left; Delete deletes at cursor; Ctrl+U clears.
  Enter validates and writes cell then closes; Esc closes without writing; invalid input keeps panel open with error."#,
    ),
    (
        "Tab Search Panel",
        r#"Open with Tab in the Pattern window; close with Esc.
Search: type keywords; case-insensitive match across all channel cell fields.
Header row: channel, row, code, jianpu, engine, hardware code.
Result display:
  one line per result with no repeated field labels; values aligned under header columns;
  row numbers match the Pattern grid, zero-based from 00 (e.g. 31 = Pattern row index 31);
  when content overflows, ←/→ arrows scroll horizontally; header and results scroll together.
Selection and actions:
  ↑/↓ select result (single result auto-selected);
  Enter jumps to that channel and cell and closes;
  Tab auditions the selected note/instrument/engine/effect once (no loop, no engine cycling);
  Esc closes.
Note: an old shortcut spec also listed hold-Tab cell/channel details, conflicting with search;
current implementation provides the search panel only, not hold-to-show details."#,
    ),
    (
        "Sections, Loop Range and History",
        r#"Sections:
  A section is a named marker bound to an order slot, with optional speed (1..16) and play rows (1..1024).
  Rows above 64 loop the 64-row Pattern; priority: row speed > section speed > global Speed.
  q / e: switch to previous / next section by order.
  [: delete current order's section marker; ]: insert a section marker after current and switch.
  , / .: adjust current section speed; speed/rows also editable in Song & Instrument panel.
Loop range:
  8 records start; move cursor then 9 records end; Esc cancels;
  stored only in process memory, not written to project JSON, cleared when opening/closing projects;
  Space playback uses only this range when recorded; loops it when loop toggle is on.
History and clipboard:
  z / t rollback/restore in Pattern; history resets on open/close and is not saved in JSON.
  c / v use an in-app one-cell clipboard; system clipboard is not used; cleared on exit.
  Backspace deletes note and instrument while keeping effect; Del clears the whole cell."#,
    ),
    (
        "Song & Instrument Panel",
        r#"Focus with Ctrl+2; select with ↑/↓ or j/k; adjust with ←/→ or h/l.
36 rows:
  1-5   BPM, Speed, input octave, current instrument, synth engine
  6-15  current instrument params: pulse duty, Attack, Decay, Sustain, Release, Volume,
        FM ratio, FM index, FM feedback, OPL2 waveform (only applicable engine types)
  16    key audition toggle (default on)
  17    global engine (follow instruments or override)
  18-25 channel 1-8 engine overrides
  26-33 channel 1-8 mute switches
  34    current row speed override (1..16 or follow section/global)
  35    current section speed (1..16 or follow global)
  36    current section rows (1..1024)
Priority:
  Engine: channel engine > global engine > instrument engine.
  Channel mute: muted channels emit no sound in playback/audition/export.
  Speed: row speed > section speed > global Speed.
Changes trigger preview when key audition is on and applicable; parameters apply to subsequent/current rendering."#,
    ),
    (
        "Synthesis and Effects",
        r#"18 software synth engines:
  PSG/general: Pulse, Triangle, Saw, Noise (LFSR), FM 2-op
  AdLib/OPL2: 2-op FM (ratio, index, feedback, 4 OPL2 waveforms)
  C64 SID: Pulse, Saw, Triangle, Noise (23-bit LFSR)
  Game Boy: Pulse, Triangle (4-bit stepped), Noise (15-bit LFSR)
  NES: Pulse, Triangle, Noise
  PC Speaker: square wave
  Sample/PCM: plays imported PCM samples (linear interpolation, no loop, stops at sample end)
Rendering:
  Internal 44.1 kHz stereo float PCM; each note cell triggers its engine/instrument with ADSR and volume;
  oscilloscopes read mix/channel ring buffers written by the render thread, not external audio analysis.
Effects:
  0xx Arpeggio: cycles three pitches per tick;
  4xx Vibrato: phase-modulated pitch; 1xx/2xx SlideUp/SlideDown: gradual pitch offset;
  Axx VolumeSlide: high nibble raises volume / low nibble lowers volume.
Note: these are built-in software algorithms for chip-style sound, not cycle-accurate hardware emulation.
  Module export bakes instruments into 8-bit single-sample PCM and does not keep internal synth parameters."#,
    ),
    (
        "Scopes, Layout and Themes",
        r#"Scopes:
  Located above Pattern and aligned with Pattern channel columns; F9 cycles MIX / ALL CH / ACTIVE;
  F10 shows fullscreen 8-channel scopes; data source is the renderer's PCM ring buffers.
Layout:
  Fixed 2-line header, 3-line footer; panel body width >=76 columns uses two columns, otherwise stacked;
  Jianpu/history panels use 8 content rows when tall enough; hardware panel always shows 8 channels;
  Ctrl+8 maximizes/restores only Pattern, Song & Instrument or History focused windows.
  Ctrl+0 layout edit mode:
    target is focused window (Ctrl+1/2/3 switches focus);
    ←/→ decrease/increase width; ↑/↓ decrease/increase height;
    Alt+arrow swaps leaf panel IDs with an adjacent window;
    layout is a tiled split tree; affected neighbors resize; all windows tile the body;
    Ctrl+0 / Alt+0 / Ctrl+Shift+0 saves layout.json and exits; Esc cancels this edit.
Themes:
  Ctrl+9 cycles 5 presets: default auto dark/light, Light, Hacker Green, Amber, Mono;
  each has its own background color and paints the whole frame.
  NO_COLOR disables colors via crossterm (monochrome interface)."#,
    ),
    (
        "Files and Project History",
        r#"F2 open/import: enter a file path (relative/absolute/~) and press Enter; no GUI file browser.
File commands inside the prompt (prompt-local cwd; cd does not change process cwd):
  ls [-a] [PATH]              list mode/size/name (directories end with /)
  cd [DIR]                    change prompt directory (~, ..; no arg => HOME)
  pwd                         print current directory
  chmod [-R] MODE PATH...     adjust permissions, e.g. chmod 644 file, chmod +r file, chmod -R u+rwx dir
  help                        show command summary
  Results: files/dirs listed by ls or Tab are selectable with ↑/↓ (path filled into input, highlighted and auto-scrolled);
  Enter opens selected file; selected directory is entered and auto-listed; typing a displayed result name/path (with Tab completion) and pressing Enter also opens it;
  with no results ↑/↓ browse command history; PgUp/PgDn scroll output; no shell (no globs/pipes/arbitrary commands).
F3 save/save as: writes JSON project (ProjectFile version 1, app "rkt").
F4 close:
  Unsaved changes prompt Save & Close / Discard & Close / Cancel;
  if no JSON path, Save & Close enters Save As and needs another F4/Ctrl+Q to close;
  project history: non-empty current project is pushed to in-memory stack (max 32) before new/open;
  with history, closes current and restores previous; without history, shows exit confirmation when no path.
F5 reset: resets project and theme to defaults and deletes layout.json; language preference kept.
F6 rename: changes project title/export slug only; does not rename disk files.
F7 export panel: JSON/WAV/MOD/XM/IT/VGM/MP3/ALL into current working directory's export/.
Config and files:
  ~/.config/rkt/config.json (or $XDG_CONFIG_HOME/rkt/config.json): lang, key_audition, theme;
  ~/.config/rkt/layout.json: Ctrl+0 tiled layout tree;
  legacy path ~/.config/keygen-tui/config.json is read as fallback."#,
    ),
    (
        "Import and Export Formats",
        r#"JSON: complete project save/restore including instrument PCM sample arrays.
WAV: export 16-bit stereo 44.1 kHz; import PCM 8/16/24/32-bit and float32, multichannel downmixed to mono.
MOD: import 4/6/8CHN etc (mapped up to 8 channels) and samples; export fixed 8CHN, up to 31 8-bit single-sample instruments.
XM: import patterns/orders/samples (8/16-bit delta); export 8 channels, up to 128 8-bit single-sample instruments.
IT: import sample mode; export IT 2.14 sample mode, 8 channels, 8-bit samples.
VGM: export VGM 1.71 register stream with embedded editable project JSON (C64 SID maps to AY8910/SN76489;
  OPL2/FM -> YM3812, Game Boy -> DMG, NES -> NES APU, PC Speaker -> SN76489);
  import prefers embedded RKT project data; external VGM is parsed by vgm_import.rs for SN76489/AY8910/
  YM3812/GB DMG/NES APU into editable BPM=120/Speed=4 patterns (max 8 voices, approximate; no full envelopes/effects/PCM).
MP3: import needs ffmpeg (decodes to WAV then creates single Sample/PCM project);
  export writes temp WAV then invokes ffmpeg libmp3lame 192k, falling back to lame.
Limits: module import maps only 8 channels and 5 effects, ignoring other effects/envelopes/sample loops;
  module export bakes instruments to a single sample without internal synth parameters/envelopes/loops;
  WAV/MP3 import creates a single-sample instrument; sampler does not loop samples."#,
    ),
    (
        "Config, Audio and Terminal Compatibility",
        r#"Audio playback:
  Background thread renders PCM in ~10 ms blocks and writes raw s16le 44.1 kHz stereo to
  stdin of paplay, pw-play or aplay (first available).
  If no player exists or writes fail, app runs silently: status line shows reason, rendering/clock/scopes continue.
  --no-audio disables the player process; export never requires audio hardware.
  MP3 import requires ffmpeg; MP3 export requires ffmpeg (libmp3lame) or lame.
Keyboard and terminal:
  Pushes full Kitty keyboard enhancement flags and normalizes Shift combinations;
  some terminals do not forward Ctrl+digits; foot intercepts Ctrl+0, use Alt+0 or Ctrl+Shift+0;
  F1-F12 may be intercepted by desktop/terminal and must be configured to pass through.
Colors:
  Interface uses RGB colors and 5 theme backgrounds; terminals without truecolor may approximate colors;
  NO_COLOR makes crossterm disable color output (monochrome UI).
Scope:
  Keyboard-only; no mouse events; does not capture system audio or external input; no MIDI/recording/plugins."#,
    ),
    (
        "Help and Cancelled Shortcuts",
        r#"In-app help:
  F12 / ? opens this 13-page tutorial (←/→ or h/l page, ↑/↓ or j/k scroll, 1-9 jump, Home top, F12/Esc close).
  Ctrl+F12 / Ctrl+? opens searchable current-window help: type English or key keywords, ↑/↓ select,
  Enter executes simulatable single-key commands, Esc closes.
Documents:
  README.md: purpose, features, principles, capabilities and limits;
  INSTALL.md: requirements, dependencies, install/update/uninstall, common errors;
  HELP.md: current shortcuts, implementation notes, limits and cancelled shortcut list.
Cancelled legacy shortcuts:
  old F1/F3-F8/F11 help and per-format export, old F9/F10/F12 language/scope/fullscreen assignments;
  old Tab focus cycle, Ctrl+Z/Y undo/redo, Ctrl+N/D/E/W/B/T/X legacy keys;
  all unlisted Alt+*, keyboard piano keys, #/b jianpu accidentals, old PgUp/PgDn/Home/End navigation;
  hold-Tab details is not implemented; Ctrl+C remains as emergency quit.
Current shortcuts are defined by this tutorial and HELP.md."#,
    ),
];

pub fn pages(lang: Lang) -> &'static [(&'static str, &'static str)] {
    if lang.is_zh() { ZH } else { EN }
}

pub fn page_count(lang: Lang) -> usize {
    pages(lang).len()
}
