//! Built-in bilingual tutorial: new shortcut spec, layout, editing and migration notes.

use crate::i18n::Lang;

const ZH: &[(&str, &str)] = &[
    (
        "快速开始",
        r#"RKT (RUST-KEYGEN-TUI) 是 8 通道 Tracker + 18 种芯片/FM/采样器合成引擎 + 8 通道示波器。

启动：
  rkt                默认示例曲 Neon Keygen
  rkt --lang zh      强制中文
  rkt --lang en      强制英文
  rkt --new          从空白 Pattern 开始
  rkt --no-audio     静音运行（示波器与时钟仍工作）

界面布局：
  · 左列从上到下：示波器 → 编曲（Pattern）；示波器与编曲的通道列严格对齐。
  · 右列从上到下：简谱 · 实时 → 通道硬件与编码 → 歌曲与乐器 → 历史记录。
  · 简谱窗口固定显示 8 行；历史记录窗口固定显示 8 行。
  · 通道硬件与编码窗口固定显示全部 8 个通道（高度足够时每通道两行，较矮时自动单行）。
  · 底栏固定 3 行：第 1 行左侧为 F1–F12 全局快捷键、最右为当前行为/状态信息；第 2/3 行显示当前焦点窗口的主要快捷键提示。

第一次使用：
  1) 按 Space 播放示例曲，观察播放行与示波器。
  2) 按 Ctrl+2 聚焦歌曲与乐器；↑↓ 选择，←→ 调整 BPM / 合成器 / ADSR。
  3) 按 Ctrl+1 回到编曲；方向键或 h/k/j/l 移动光标（k 上、j 下）。
  4) 按 1-7 以简谱输入音符；Enter 打开音符/效果代码面板；f 试听格，g 试听行。
  5) 按 F7 / Ctrl+D 打开导出面板；F12 或 ? 打开教程；Ctrl+F12 搜索当前窗口快捷键。"#,
    ),
    (
        "全局快捷键（按新规范）",
        r#"所有字母快捷键忽略大小写；同列出的两个按键为等价快捷键。

  Esc — 有面板时关闭当前面板；否则停止或取消当前所有操作
  F1 / Ctrl+N — 新建项目（恢复默认项目设置并创建新项目）
  F2 / Ctrl+O — 打开 / 导入支持的文件或项目
  F3 / Ctrl+S — 保存 / 另存为当前项目
  F4 / Ctrl+Q — 关闭当前项目（提示是否保存）；有历史项目返回历史项目；新建且无历史时询问退出
  F5 / Ctrl+R — 重置当前项目所有设置为默认（含主题和布局）
  F6 / Ctrl+E — 重命名当前项目名称
  F7 / Ctrl+D — 导出工程（JSON/WAV/MOD/XM/IT/VGM/MP3/ALL 面板）
  F8 / Ctrl+L — 循环播放 开 / 关
  F9 / Ctrl+K — 切换示波器模式（混合/全部/活动）
  F10 / Ctrl+P — 全屏示波器 开 / 关
  F11 / Ctrl+U — 循环切换中文 / English
  F12 / ? — 打开系统帮助与详细教程
  Ctrl+F12 / Ctrl+? — 当前窗口帮助面板：可搜索并执行适用快捷键
  Ctrl+1 / Ctrl+2 / Ctrl+3 — 聚焦编曲 / 歌曲与乐器 / 历史记录
  Ctrl+8 — 最大化 / 恢复当前焦点窗口
  Ctrl+9 — 循环切换主题（5 套主题含各自配套背景色；保存到配置，下次启动自动读取）
  Ctrl+0 — 布局调整模式：方向键调整焦点窗口大小（←/→ 宽度，↑/↓ 高度），Alt+方向键与周围窗口对调；Ctrl+1/2/3 切换焦点窗口；再按保存；若终端拦截 Ctrl+0（如 foot），使用 Alt+0 或 Ctrl+Shift+0 等价键
  h / ←、l / → — 左/右移动一格或通道；其他窗口可调设置时降低/提高值
  k / ↑、j / ↓ — 上/下移动一格；其他窗口选择上一项/下一项

旧快捷键已取消并统一记录在 HELP.md 的“已取消快捷键与功能”列表。"#,
    ),
    (
        "编曲窗口快捷键与编辑",
        r#"编曲窗口专用（仅焦点在编曲窗口，字母忽略大小写）：

  1-7 — 以简谱在当前选中格输入音符（当前八度 C D E F G A B）
  0 — 写入 OFF（休止/断音）
  8 — 记录循环段落起点；移动光标后按 9 记录终点；Esc 取消记录
  9 — 记录循环段落终点
  Enter — 打开音符 / 效果代码面板（例如 C-404445、G-403047、OFF）；提示区按光标所在位置实时显示当前字段支持的全部内容（音符 → 全部音符；输入完整音符后 → 全部乐器；输入完整乐器后 → 全部效果）
  \\ — 按键发声 开 / 关（默认开启）
  Tab — 打开音符搜索面板（不区分大小写关键字搜索所有通道；搜索结果单行显示，上方显示字段名称行：通道/行/代码/简谱/引擎/硬件编码，内容按顺序从左到右对齐；行号与编曲网格一致从 00 开始；窗口显示不完整时 ←→ 方向键横向滚动；↑↓ 选择结果，仅一个结果时默认选中；Enter 跳转到对应通道和格子；面板内 Tab 仅试听当前选中结果一次）
  · 搜索面板内当前格与搜索结果各占一行，结果行不重复字段名称；搜索结果上方显示字段名称行（通道、行、代码、简谱、引擎、硬件编码），内容按该顺序从左到右并与字段名称对齐；行号与编曲网格一致（从 00 开始，如显示 31 即对应网格第 31 行）；窗口显示不完整时用 ←→ 方向键横向滚动查看左右内容；↑↓ 方向键选择结果（仅一个结果时默认选中），Enter 跳转到对应通道和格子。
  · 取消循环试听功能：面板内按 Tab 仅试听当前选中的结果内容（单次试听，确认是否是要找的内容；不循环、不自动切换引擎）；Esc 关闭搜索窗口
  = / - — 增加 / 降低 BPM
  u / d — 增加 / 降低当前格音符八度
  Backspace — 删除当前格内容，保留效果
  Del — 删除当前格全部内容（包括效果）
  x — 删除当前行，下方行上移
  o — 在当前格下方插入空行并移动光标，下方行下移
  q / e — 切换到上一 / 下一章节
  [ — 删除当前章节； ] — 在当前章节后新增章节并切换
  Space — 播放 / 停止；有循环段落时仅播放循环段落；循环开关打开时循环播放
  f — 试听当前格（含效果）； g — 试听当前行所有通道（含效果）
  s — 关闭 / 启用当前光标通道
  z / t — 历史记录回滚上一步 / 恢复到下一步
  c / v — 复制当前格 / 粘贴到当前格（应用专用剪贴板，退出清空）
  , / . — 增加 / 降低当前章节速度
  b — 循环切换当前通道引擎并播放试听

注意：规范中 Tab 同时定义了“按住显示详细信息”和“搜索面板”两种功能，二者冲突；
当前实现选择搜索面板；该冲突已记录在 HELP.md 待确认。"#,
    ),
    (
        "音符与效果代码面板",
        r#"按 Enter 打开内嵌代码面板，直接编辑当前单元格的完整 4 字节信息：

格式一（空格分隔）：
  C-4 04 445   → 音符 C-4、乐器 04、效果 4xx（颤音 45）
  G-4 03 047   → 音符 G-4、乐器 03、效果 0xx（琶音 47）
格式二（紧凑 8 字符，与示例一致）：
  C-404445
  G-403047
特殊值：
  OFF          → 写入 OFF（休止/断音）
  ... 或 ---   → 清空音符
  --           → 乐器留空
  ---          → 清空效果

音符：C-4 D-4 E-4 F-4 G-4 A-4 B-4，以及 C#4 / D#4 / F#4 / G#4 / A#4（# 升号），
    也可用 OFF 或 ...（空）。
乐器：01..（对应歌曲与乐器面板中的乐器编号）。
效果：0xx Arpeggio、4xx Vibrato、1xx SlideUp、2xx SlideDown、Axx VolumeSlide。

面板操作：
  · 实时提示：光标位于音符字段时列出全部支持的音符（含 OFF / ... / ---）；音符输入完成（光标到乐器字段）后列出全部乐器编号与名称；乐器输入完成后列出全部效果类型与参数范围；光标移回前面字段时提示随之切换。提示每项按“具体编码：说明”显示，不显示括号，每项用“空格+||+空格”分隔，例如 C-4：do || C#4：#do || OFF：休止。输入区可用 ←/→ 将光标移到任意字符位置并单独修改该位置的值，提示随光标位置实时切换。
  · 光标定位编辑：←/→ 或 Home/End 移动光标，显示的实际光标 ▌ 跟随移动；在已有字符上直接输入会覆盖该位置的字符而不移动其他字符，Backspace 删除光标左侧字符，Delete 删除光标位置字符。
  Enter 写入当前格并关闭；Esc 关闭放弃；Backspace/Delete/←/→/Home/End 编辑；
  Ctrl+U 清空输入。输入错误时面板底部显示错误信息，不关闭面板。"#,
    ),
    (
        "章节、循环段落与历史",
        r#"章节切换与编辑：
  q — 切换到上一章节
  e — 切换到下一章节
  [ — 删除当前 order 位置的章节
  ] — 在当前章节后新增章节并切换到新章节（必要时追加 order 槽位，后面的章节后移）
  , / . — 增加 / 降低当前章节速度（1..32 ticks/行；与全局相同时自动跟随全局）
  · 章节行数等其余设置可在“歌曲与乐器”控制面板中调整。

循环段落记录与播放：
  · 按 8 在当前行记录循环段落起点（顶栏显示“循环行 s-e”）。
  · 移动光标到结束行，按 9 记录结束点。
  · 记录过程中按 Esc 取消并清除记录。
  · Space 播放/停止：存在循环段落时从段落起点开始；循环开关 F8 / Ctrl+L 打开时循环该段落，
    关闭时播放完该段落停止。
  · 无循环段落时 Space 从当前 order 与光标行开始播放。

历史记录与剪贴板：
  · 编曲窗口 z 撤回上一步、t 恢复下一步（与历史记录位置同步）。
  · 历史记录窗口通过 Ctrl+3 聚焦展示（固定 8 行视图）；历史不设步数上限。
  · c 复制当前格到应用专用剪贴板；v 粘贴；退出应用时清空，不使用系统剪贴板。
  · 每次编辑、章节修改、模式切换等均按项记录历史说明。"#,
    ),
    (
        "界面布局与固定窗口",
        r#"自动布局（未启用 Ctrl+0 自定义布局时）：
  · 宽屏（>= 76 列）：
    左列：示波器（8 行高）→ 编曲 Pattern（剩余高度）
    右列：简谱（固定 8 行内容）→ 通道硬件与编码 → 歌曲与乐器 → 历史记录（固定 8 行内容）
  · 极窄窗口（< 76 列）：
    示波器 → 编曲 → 简谱 → 通道硬件与编码 → 歌曲与乐器 → 历史记录（高度按窗口自适应）
  · 示波器与编曲共享通道列几何：窄屏横向滚动通道时二者保持严格对齐。
  · 通道硬件与编码窗口固定显示当前 8 个通道；高度足够时每通道两行，较矮时单行，全部可见。
  · 编曲面板宽度不足时自动减少可见通道数并横向滚动，标题显示当前通道范围。
  · 窗口缩放实时重排；固定 8 行的简谱和历史窗口在极小高度下按比例压缩。

最大化与自定义布局：
  · Ctrl+8 最大化当前焦点窗口（隐藏其他窗口），再按恢复。
  · Ctrl+0 进入布局调整模式（当前焦点窗口为调整目标；Ctrl+1/2/3 可切换编曲 / 歌曲与乐器 / 历史焦点窗口）：
    ← 减少宽度 · → 增加宽度 · ↑ 减少高度 · ↓ 增加高度
    Alt+←/→/↑/↓ 与周围相邻窗口对调
    窗口变化后内部显示内容实时重排；平铺布局中受影响的相邻窗口自动随之变化
    Ctrl+0 / Alt+0 / Ctrl+Shift+0 结束并保存到 ~/.config/rkt/layout.json（下次启动自动加载）
    Esc 取消本次调整并恢复进入前的布局。
    旧布局快捷键（1-6 选择窗口、hjkl 移动、-/+宽度、[/]高度等）已移除。"#,
    ),
    (
        "示波器、主题与配置",
        r#"示波器：
  · 主界面示波器位于编曲窗口上方，通道波形与编曲通道列对齐。
  · F9 / Ctrl+K 循环切换模式：
    MIX 混合：单一混音波形；
    ALL CH 全部通道：显示所有可见通道波形（默认）；
    ACTIVE 活动通道：只显示活跃通道。
  · F10 / Ctrl+P 切换全屏示波器：隐藏其他面板，8 通道从上到下排列；再按或 Esc 退出。
  · 有信号通道以选中高亮显示并标 ●，静音通道标 ×，无信号标 ○。
  · 波形本身使用主题 accent 单色稳定绘制，不随振幅改变颜色。

主题：
  · Ctrl+9 循环切换主题：默认（按终端自动深浅色，恢复上一版配色）/ 亮色 / 黑客绿 / 琥珀 / 单色。
  · 每套主题带有配套背景色（亮色主题为浅色背景，深色主题为各自暗色背景），避免亮色主题在深色终端下不可读；若终端设置了 NO_COLOR，颜色输出会被关闭。
  · 主题编号保存到 ~/.config/rkt/config.json，下次启动自动读取。
  · F5 / Ctrl+R 重置当前项目所有设置时，主题和自定义布局一并恢复默认。

配置文件：
  ~/.config/rkt/config.json — 语言、按键发声、主题编号
  ~/.config/rkt/layout.json — Ctrl+0 保存的自定义窗口布局（可删除恢复自动布局）

音频与编码：
  · WAV / MP3 输出 16-bit 44.1kHz 立体声；MP3 需要 ffmpeg 或 lame。
  · 示波器在 --no-audio 下仍接收渲染数据。"#,
    ),
    (
        "歌曲与乐器面板",
        r#"通过 Ctrl+2 聚焦歌曲与乐器窗口（Ctrl+1 回编曲，Ctrl+3 到历史）：
  ↑ / ↓ 或 k / j — 选择 36 个设置项（↑=k，↓=j）
  ← / → 或 h / l — 调整当前项数值（即时生效；按键发声开启时试听）
  · 第 1-2 项：BPM、全局 Speed（ticks/行）
  · 第 3 项：输入八度（中央 C 基准 MIDI 60），同时用于 1-7 简谱输入
  · 第 4 项：当前乐器选择
  · 第 5 项：当前乐器合成引擎（18 种芯片/FM/采样引擎）
  · 第 6-14 项：Pulse 占空比 / Attack / Decay / Sustain / Release / Volume / FM ratio / FM index / FM feedback / OPL2 waveform
  · 第 15 项：当前乐器试听；第 16 项：按键发声开关
  · 第 17 项：全局引擎；第 18-25 项：通道 1-8 引擎覆盖
  · 第 26-33 项：通道 1-8 关闭（静音）
  · 第 34 项：当前行速度覆盖；第 35 项：当前章节速度覆盖；第 36 项：当前章节行数
  · 当前章节速度/行数只在当前 order 存在章节时可调整；无章节显示“无章节”
  · 行速度 > 章节速度 > 全局 Speed；单通道引擎 > 全局引擎 > 乐器引擎
  · 面板里按键不会写入音符；仅用于试听（若按键发声开启）并提示

快捷键变更提醒：
  · 旧 Alt+G / Alt+E / Alt+D / Alt+T / Alt+P / Alt+8 / Alt+9 等已取消，
    对应功能仍可在本面板调整（通道静音和按键发声另有新编曲键 s / \\）。"#,
    ),
    (
        "乐器与合成器基础",
        r#"8 通道（CH1..CH8）共享同一个 Pattern 网格，每行每个通道一个 4 字节格子：
  音符（C-4 / OFF / ...）+ 乐器编号（01..）+ 效果（3 字符）
  · 默认示例曲 Neon Keygen 展示 8 通道：GB Pulse、NES Triangle、SID Pulse、
    NES Noise、OPL2 Bell、SID Saw、PC Speaker、GB Noise。

18 种引擎：
  · 基础 PSG：Pulse、Triangle、Saw、Noise
  · FM：FM、AdLib / OPL2（支持 FM ratio/index/feedback/OPL2 waveform）
  · C64 SID：SID Pulse、SID Saw、SID Triangle、SID Noise
  · Game Boy：GB Pulse、GB Triangle、GB Noise
  · NES：NES Pulse、NES Triangle、NES Noise
  · PC Speaker、Sample（PCM）
  · 每种引擎有独立硬件寄存器/编码摘要，显示在“通道硬件与编码”窗口。

乐器参数：
  · 名称、合成引擎、duty、attack/decay/sustain/release、volume、FM/OPL2 参数、采样 PCM。
  · 在歌曲与乐器面板调整会即时试听并写入历史记录。
  · 可用代码面板批量输入音符/乐器/效果；用 f/g 试听格子或整行检查效果。
  · 效果类型：0xy 琶音、4xy 颤音、1xx 滑音+、2xx 滑音-、Axy 音量滑。"#,
    ),
    (
        "编曲教学：节奏与旋律",
        r#"基础步骤：
  1) 选 BPM 120~150、Speed 4~6；用 Ctrl+2 聚焦歌曲与乐器调整，Ctrl+1 回编曲。
  2) 用方向键或 h/k/j/l 定位行与通道（k 上、j 下）。
  3) 按 1-7 输入简谱音符，u/d 调整当前格八度，0 写 OFF，Backspace 删音符保留效果。
  4) 用 x 删除一行、o 在下方插入一行，重塑节奏与过门。
  5) 用 c/v 复制粘贴动机，快速重复短句。
  6) 按 q/e 切换章节，按 ] 在当前章节后新增章节并切换；,/. 调整章节速度。
  7) 按 8 / 9 记录需要循环播放的段落，Space 播放/停止，F8 开关循环。
  8) 按 z/t 撤回/重做；用 Ctrl+3 查看历史步骤（固定 8 行视图）。

节奏建议：
  · 底鼓/军鼓/踩镲使用 NES Noise / GB Noise / SID Noise，间隔放在不同通道。
  · Bass 用 NES Triangle / GB Triangle / SID Saw，根音 + 五度移动。
  · 主旋律用 GB Pulse / SID Pulse / FM Bell；琶音用 0xy。
  · 每 8 或 16 行制造变化；把过门放在下一章节之前。
  · 使用示波器检查是否过密或过载；必要时关闭某个通道（s）听整体。
  · 用 F3 / Ctrl+S 及时保存 JSON 工程。"#,
    ),
    (
        "文件导入、导出与项目",
        r#"打开 / 导入（F2 / Ctrl+O）：
  支持 JSON 工程、MOD、XM、IT、WAV、MP3、VGM。路径支持相对路径、绝对路径与 ~；
  导入会记录当前项目到项目历史，关闭后可返回。

保存（F3 / Ctrl+S）：
  当前为 JSON 且有路径时直接覆盖保存；否则打开保存对话框，可输入新 .json 路径。
  关闭项目（F4 / Ctrl+Q）时若工程有未保存修改，会显示集成保存确认面板：
    [保存并关闭] [不保存并关闭] [取消]
  若存在项目历史（例如新建/打开前项目），关闭后返回上一项目；
  若当前为新建项目且无历史项目，则弹出退出确认 [是，退出] [否，返回]。

重命名（F6 / Ctrl+E）：
  修改当前项目名称（顶栏与导出文件名 slug 使用该名称）。

重置（F5 / Ctrl+R）：
  重置当前项目所有设置并恢复默认主题与布局（删除自定义 layout.json）。

导出（F7 / Ctrl+D）：
  打开集成导出面板，选择格式后回车：
  JSON / WAV / MOD(8CHN) / XM / IT / VGM / MP3 / ALL。
  默认输出到当前目录 export/<slug>.*；MP3 需要 ffmpeg 或 lame。
  · 旧 F3-F8/F11 单独导出快捷键已取消，统一到 F7 / Ctrl+D。
  · 旧 Alt+S/Alt+R/Alt+A 另存快捷键已取消。"#,
    ),
    (
        "帮助、窗口帮助与故障排查",
        r#"帮助系统：
  · F12 或 ? — 打开 / 关闭内置详细教程（本 13 页）。
  · Tab 搜索面板：结果上方显示字段名称行（通道/行/代码/简谱/引擎/硬件编码），单行结果不重复字段名称并与标题对齐；行号与编曲网格一致从 00 开始；内容超出时 ←→ 横向滚动；↑↓ 选择（单个结果默认选中），Enter 跳转通道和格子；Tab 仅单次试听当前选中结果（取消循环试听），Esc 关闭窗口。
  · Ctrl+F12 或 Ctrl+? — 打开当前窗口帮助面板：
    列出当前窗口适用的全部快捷键；输入英文或快捷键关键字搜索；
    ↑↓/j/k 选择，Enter 执行对应命令（可由单键模拟的命令），Esc 关闭。
    非编曲窗口显示全局快捷键；编曲窗口额外显示编曲专用快捷键。
  · 快捷键/教程/音符面板/搜索/导出/关闭确认/文件对话框均内嵌主界面 Pattern 区域，
    不弹出独立浮窗；Esc 关闭当前面板。
  · 底栏固定 3 行：第 1 行左侧为 F1–F12 全局快捷键、最右为当前行为/状态信息；第 2/3 行显示当前窗口或当前面板的主要快捷键提示。

常见问题：
  · 按字母没有输入音符：编曲固定使用 1-7 简谱输入；字母键现在是命令/移动键。
  · 需要输入升降音符：按 Enter 在代码面板输入 C#4、F#4 等（旧的 #/b 前缀已取消）。
  · 输入法/终端拦截 F 键：部分终端需 Esc 或配置 F1-F12 直通。
  · 没有声音：按 F12 查看本页后检查 --no-audio、音频后端 paplay/pw-play/aplay。
  · 显示异常：F5 / Ctrl+R 重置主题与布局，或删除 ~/.config/rkt/layout.json。
  · 退出应用：通过 F4 / Ctrl+Q 的退出确认流程；Ctrl+C 仅作为保留的应急退出键（见 HELP.md）。"#,
    ),
    (
        "快捷键迁移与新旧差异",
        r#"本版本按《RKT-快捷键和功能.md》重构全部快捷键。详细取消/待调整清单见项目根目录 HELP.md。

主要迁移：
  · F1 教程 → F12 / ?；F1 现在是新建项目；旧 Ctrl+E 新建 → 现在是 F6 / Ctrl+E 重命名。
  · 旧 F3-F8/F11 导出 → 统一 F7 / Ctrl+D 导出面板。
  · 旧 F9 语言 → F11 / Ctrl+U；旧 F10 示波器 → F9 / Ctrl+K；旧 F12 全屏 → F10 / Ctrl+P。
  · 焦点切换 Tab → Ctrl+1 / Ctrl+2 / Ctrl+3；Tab 在编曲中改为搜索面板。
  · 循环开关 l → F8 / Ctrl+L；l 现在是向右移动。
  · 旧的键盘钢琴输入 zsxdcvgbhnjm / q2w3er5t6y7u → 已取消；固定 1-7 简谱。
  · 旧的 8/9 调整输入八度 → 改为循环段落起止记录（u/d 调整当前格音符八度）。
  · 旧的 Ctrl+Z / Ctrl+Y → 取消；编曲窗口 z/t 回滚/恢复历史。
  · 旧的 Alt+* 全部取消（部分功能仍在控制面板；静音 s、按键发声 \\ 有新键）。
  · j/k 功能已对调：k=上移（↑），j=下移（↓），与方向键保持一致；规范文件已同步。
  · 历史面板 Enter 回滚、PgUp/PgDn/Home/End 旧快捷键取消；保留 Ctrl+3 聚焦显示。
  · Ctrl+C 退出未在规范中定义，暂作为应急退出保留，已在 HELP.md 单独列出待确认。

规范内部不一致：
  · TAB 出现两次：一次为“按住显示格子/通道详情”，一次为“搜索面板并再次 TAB 输入音符”；
    终端按键释放事件支持有限且两功能冲突；当前实现搜索面板。详见 HELP.md。
  · 另有输入法/终端差异、项目历史栈简化实现等说明见 HELP.md。"#,
    ),
];

const EN: &[(&str, &str)] = &[
    (
        "Quick Start",
        r#"RKT (RUST-KEYGEN-TUI) is an 8-channel tracker + 18 chip/FM/sampler synth engines + 8 scopes.

Startup:
  rkt                default demo song Neon Keygen
  rkt --lang zh      force Chinese
  rkt --lang en      force English
  rkt --new          start from a blank Pattern
  rkt --no-audio     silent mode (scopes and clock still work)

Layout:
  · Left column top-to-bottom: Scope -> Pattern; scope columns align with Pattern channels.
  · Right column top-to-bottom: Jianpu · Live -> Channel HW & Codes -> Song & Instrument -> History.
  · Jianpu is fixed to 8 rows; History is fixed to 8 rows.
  · Channel HW & Codes always shows all 8 channels (two lines each when tall, one line when short).
  · Footer is fixed to 3 rows: row 1 lists F1–F12 global shortcuts on the left and the current behavior/status on the far right; rows 2/3 show the active window's main shortcuts.

First steps:
  1) Press Space to play the demo; watch the play row and scopes.
  2) Ctrl+2 focuses Song & Instrument; ↑↓ select, ←→ adjust BPM/synth/ADSR.
  3) Ctrl+1 returns to Pattern; arrows or h/k/j/l move the cursor (k up, j down).
  4) Type 1-7 for jianpu notes; Enter opens the note/effect code panel; f cell, g row.
  5) F7 / Ctrl+D opens Export; F12 or ? opens this tutorial; Ctrl+F12 searches window help."#,
    ),
    (
        "Global Shortcuts (new spec)",
        r#"All letter shortcuts are case-insensitive. Alternative keys are equivalent.

  Esc — close active panel; otherwise stop or cancel all current operations
  F1 / Ctrl+N — new project (restore default project settings, create blank project)
  F2 / Ctrl+O — open / import supported file or project
  F3 / Ctrl+S — save / save as current project
  F4 / Ctrl+Q — close current project (ask to save); return to project history if any; ask to exit on new project with no history
  F5 / Ctrl+R — reset current project all settings to defaults (including theme and layout)
  F6 / Ctrl+E — rename current project
  F7 / Ctrl+D — export project (JSON/WAV/MOD/XM/IT/VGM/MP3/ALL panel)
  F8 / Ctrl+L — toggle loop playback
  F9 / Ctrl+K — cycle scope mode (Mix/All/Active)
  F10 / Ctrl+P — toggle fullscreen scope
  F11 / Ctrl+U — cycle Chinese / English
  F12 / ? — open system help and detailed tutorial
  Ctrl+F12 / Ctrl+? — current-window help: search and execute applicable shortcuts
  Ctrl+1 / Ctrl+2 / Ctrl+3 — focus Pattern / Song & Instrument / History
  Ctrl+8 — maximize / restore focused window
  Ctrl+9 — cycle theme (5 themes each with matching background; saved; loaded on next start)
  Ctrl+0 — layout mode: arrows resize focused window (←/→ width, ↑/↓ height), Alt+arrows swap with neighbor; Ctrl+1/2/3 switch focused window; press Ctrl+0 again to save; fallback Alt+0/Ctrl+Shift+0 if terminal captures it
  h / ←, l / → — move left/right one cell or channel; adjust value down/up on other windows' settings
  k / ↑, j / ↓ — move up/down one row; select previous/next setting in other windows

Cancelled legacy shortcuts are listed separately in HELP.md."#,
    ),
    (
        "Pattern Window Shortcuts & Editing",
        r#"Pattern only (case-insensitive):

  1-7 — enter jianpu note on selected cell (current octave C D E F G A B)
  0 — write OFF (rest / note off)
  8 — record loop range start; move cursor and press 9 for end; Esc cancels recording
  9 — record loop range end
  Enter — open note / effect code panel (e.g. C-404445, G-403047, OFF); hint area updates with cursor field (all supported notes -> all instruments after note -> all effects after instrument)
  \\ — toggle key audition (default on)
  Tab — open case-insensitive note keyword search panel (single-line results with a field-name header row above: channel/row/code/jianpu/engine/HW code; values align left-to-right under headers; row numbers match Pattern grid zero-based from 00; ←→ scrolls horizontally when content overflows; ↑↓ selects results, single result auto-selected; Enter jumps to that channel and cell; Tab auditions the selected result once)
  · Current cell and each search result occupy a single line (field labels not repeated per row); a field-name header row above results lists channel, row, code, jianpu, engine, HW code, with values aligned left-to-right under them; row numbers match Pattern grid zero-based from 00 (e.g. 31 is grid row 31); use ←→ arrows to scroll horizontally when content overflows; ↑↓ selects results (single result auto-selected), Enter jumps to that channel and cell.
  · Engine looping audition is removed: Tab auditions only the currently selected result once (to confirm it is the desired content; no loop, no engine cycling); Esc closes the search window
  = / - — increase / decrease BPM
  u / d — raise / lower current cell note octave
  Backspace — delete current cell content, keep effect
  Del — delete all current cell content including effect
  x — delete current row, rows below shift up
  o — insert blank row below current cell, cursor moves there, rows below shift down
  q / e — previous / next section
  [ — delete current section; ] — insert section after current and switch
  Space — play/stop; loop range only when recorded; repeat recorded range when loop toggle is on
  f — audition selected cell (incl. effect); g — audition current row all channels
  s — mute / unmute current cursor channel
  z / t — history rollback / restore forward
  c / v — copy cell / paste cell (app clipboard, cleared on exit)
  , / . — increase / decrease current section speed
  b — cycle current channel engine and audition

Spec conflict note: TAB appears twice in the spec (hold-to-show details and search panel).
This app implements the search panel; the conflict is listed in HELP.md for review."#,
    ),
    (
        "Note & Effect Code Panel",
        r#"Press Enter to open the inline code panel for the current cell (4-byte info):

Format A (space separated):
  C-4 04 445   -> note C-4, instrument 04, effect 4xx (vibrato 45)
  G-4 03 047   -> note G-4, instrument 03, effect 0xx (arpeggio 47)
Format B (compact 8 chars, as in the spec examples):
  C-404445
  G-403047
Special values:
  OFF          -> write OFF (rest / note off)
  ... or ---   -> clear note
  --           -> empty instrument
  ---          -> clear effect

Notes: C-4 D-4 E-4 F-4 G-4 A-4 B-4, plus C#4 / D#4 / F#4 / G#4 / A#4 (# sharp),
      or OFF / ... (empty).
Instrument: 01.. (matches Song & Instrument panel numbering).
Effects: 0xx Arpeggio, 4xx Vibrato, 1xx SlideUp, 2xx SlideDown, Axx VolumeSlide.

Panel keys:
  · Live hints: cursor in note field lists all supported notes (incl. OFF / ... / ---); after completing the note (cursor enters instrument) it lists all instruments; after completing the instrument it lists all effects; moving cursor back switches hints accordingly. Each item uses code:description with no parentheses, separated by space+||+space, e.g. C-4:do || C#4:#do || OFF:rest. Use ←/→ to move the cursor to any character and overwrite that position; hints switch with cursor position.
  · Cursor editing: ←/→ or Home/End move the visible ▌ cursor; typing over an existing character replaces it in place, Backspace deletes left, Delete deletes at cursor.
  Enter writes cell and closes; Esc closes without writing;
  Backspace/Delete/←/→/Home/End edit; Ctrl+U clears input.
  Invalid codes show an error line and keep the panel open."#,
    ),
    (
        "Sections, Loop Range & History",
        r#"Section switching/editing:
  q — previous section; e — next section
  [ — delete section at current order
  ] — insert section after current and switch (appends order slot if needed; later sections shift)
  , / . — increase / decrease current section speed (1..32 ticks/row; follows global when equal)
  · Other section settings (rows etc.) stay adjustable in the Song & Instrument panel.

Loop range recording & playback:
  · Press 8 to record loop start at current row (header shows LOOP ROWS s-e).
  · Move to end row and press 9 to record end.
  · Esc during recording cancels and clears the range.
  · Space plays/stops: with a loop range, playback starts at the loop start;
    when loop toggle F8 / Ctrl+L is on the range loops, when off it plays once and stops.
  · Without a loop range Space starts from current order and cursor row.

History & clipboard:
  · Pattern z rolls history back one step, t restores forward.
  · Ctrl+3 focuses History (fixed 8-row viewport); unlimited history steps.
  · c copies current cell to the app-only clipboard; v pastes; cleared on exit.
  · Every edit/section change/mode change records a history entry."#,
    ),
    (
        "Layout & Fixed Windows",
        r#"Automatic layout (when Ctrl+0 custom layout is not active):
  · Wide (>= 76 cols):
    Left: Scope (8 rows high) -> Pattern (remaining height)
    Right: Jianpu (fixed 8 content rows) -> Channel HW & Codes -> Song & Instrument -> History (fixed 8 content rows)
  · Very narrow (< 76 cols):
    Scope -> Pattern -> Jianpu -> Channel HW & Codes -> Song & Instrument -> History (heights scale to window)
  · Scope and Pattern share channel geometry: horizontal channel scrolling stays aligned.
  · Channel HW & Codes always shows all 8 channels; two lines per channel when tall, one line when short.
  · Pattern shows fewer channels on narrow windows with horizontal scroll; title shows CH range.
  · Resizing reflows immediately; fixed 8-row windows compress proportionally only in very small heights.

Maximize & custom layout:
  · Ctrl+8 maximizes focused window (others hidden), press again to restore.
  · Ctrl+0 enters layout edit mode (the focused window is resized; Ctrl+1/2/3 switch focus between Pattern / Song & Instrument / History):
    ← decrease width · → increase width · ↑ decrease height · ↓ increase height
    Alt+←/→/↑/↓ swap with adjacent surrounding window
    Window content reflows as size changes; affected neighboring windows adjust in the tiled layout
    Ctrl+0 / Alt+0 / Ctrl+Shift+0 finish and save to ~/.config/rkt/layout.json (auto-loaded next start)
    Esc cancels this edit and restores the layout from before entering.
    Old layout shortcuts (1-6 select, hjkl move, -/= width, [/] height, etc.) are removed."#,
    ),
    (
        "Scopes, Themes & Config",
        r#"Oscilloscope:
  · Main scope panel sits above Pattern with channels aligned to Pattern columns.
  · F9 / Ctrl+K cycles modes: MIX (mixed), ALL CH (default all visible channels), ACTIVE (active only).
  · F10 / Ctrl+P toggles fullscreen scopes: hides other panels, stacks all 8 channels top-to-bottom; press again or Esc to exit.
  · Active channels highlight with ●; muted show ×; idle show ○.
  · Waveform colour is constant theme accent (does not change with amplitude).

Themes:
  · Ctrl+9 cycles: Default (auto dark/light per terminal, previous palette) / Light / Hacker Green / Amber / Mono.
  · Each theme paints its own matching background (light palette uses a light background; dark themes use their own dark backgrounds), keeping Light readable even on dark terminals. If NO_COLOR is set, crossterm disables color output.
  · Theme id is saved in ~/.config/rkt/config.json and loaded at startup.
  · F5 / Ctrl+R resets current project settings including theme and custom layout.

Config files:
  ~/.config/rkt/config.json — language, key audition, theme id
  ~/.config/rkt/layout.json — Ctrl+0 custom window layout (delete to restore auto layout)

Audio & encoding:
  · WAV / MP3 output 16-bit 44.1kHz stereo; MP3 needs ffmpeg or lame.
  · Scopes still receive rendered data with --no-audio."#,
    ),
    (
        "Song & Instrument Panel",
        r#"Focus Song & Instrument with Ctrl+2 (Ctrl+1 Pattern, Ctrl+3 History):
  ↑ / ↓ or k / j — select among 36 settings (↑=k, ↓=j)
  ← / → or h / l — adjust selected value (live; previews audio when key audition is on)
  · Items 1-2: BPM, global Speed (ticks/row)
  · Item 3: input octave (C4 = MIDI 60), also used for 1-7 jianpu input
  · Item 4: current instrument; Item 5: current instrument synth engine (18 engines)
  · Items 6-14: Pulse duty / Attack / Decay / Sustain / Release / Volume / FM ratio / FM index / FM feedback / OPL2 waveform
  · Item 15: audition current instrument; Item 16: key audition toggle
  · Item 17: global engine; Items 18-25: channel 1-8 engine overrides
  · Items 26-33: channel 1-8 mute
  · Item 34: current row speed override; Item 35: current section speed; Item 36: current section rows
  · Section speed/rows require a section at the current order (shows no section otherwise)
  · Priority: row speed > section speed > global Speed; channel engine > global engine > instrument engine
  · Note keys in this panel do not write notes; they only preview when key audition is on.

Legacy shortcut notice:
  · Old Alt+G / Alt+E / Alt+D / Alt+T / Alt+P / Alt+8 / Alt+9 are cancelled;
    features remain in this panel (mute has new key s; key audition new key \\ in Pattern)."#,
    ),
    (
        "Instruments & Synth Basics",
        r#"8 channels share one Pattern grid; each row/channel cell has 4 bytes:
  Note (C-4 / OFF / ...) + Instrument number (01..) + Effect (3 chars)
  · Default Neon Keygen demo uses 8 channels: GB Pulse, NES Triangle, SID Pulse,
    NES Noise, OPL2 Bell, SID Saw, PC Speaker, GB Noise.

18 engines:
  · Basic PSG: Pulse, Triangle, Saw, Noise
  · FM: FM, AdLib / OPL2 (FM ratio/index/feedback/OPL2 waveform)
  · C64 SID: SID Pulse, SID Saw, SID Triangle, SID Noise
  · Game Boy: GB Pulse, GB Triangle, GB Noise
  · NES: NES Pulse, NES Triangle, NES Noise
  · PC Speaker, Sample (PCM)
  · Each engine shows register/encoding summaries in the Channel HW & Codes panel.

Instrument parameters:
  · name, synth engine, duty, attack/decay/sustain/release, volume, FM/OPL2 settings, PCM sample.
  · Adjusting in Song & Instrument previews immediately and records history.
  · Use code panel for note/instrument/effect entry; f/g audition cell or row to verify effects.
  · Effects: 0xy arpeggio, 4xy vibrato, 1xx slide up, 2xx slide down, Axy volume slide."#,
    ),
    (
        "Composition: Rhythm & Melody",
        r#"Basic workflow:
  1) Pick BPM 120-150 and Speed 4-6; Ctrl+2 for Song & Instrument, Ctrl+1 back to Pattern.
  2) Move with arrows or h/k/j/l to row/channel (k up, j down).
  3) Press 1-7 for jianpu notes, u/d adjust cell octave, 0 writes OFF, Backspace deletes note keeping effect.
  4) Use x to delete a row and o to insert a row below to reshape rhythm/fills.
  5) Use c/v to copy/paste motifs.
  6) q/e switch sections; ] inserts a section after current and switches; ,/. adjust section speed.
  7) Press 8 / 9 to record a loop range, Space play/stop, F8 toggle loop.
  8) z/t undo/redo; Ctrl+3 views History (fixed 8 rows).

Arrangement tips:
  · Kick/snare/hats on NES Noise / GB Noise / SID Noise across separate channels.
  · Bass on NES Triangle / GB Triangle / SID Saw with root/fifth movement.
  · Lead on GB Pulse / SID Pulse / FM Bell; use 0xy arpeggio.
  · Add variation every 8 or 16 rows; put fills before the next section.
  · Check scope density/levels; mute a channel with s to audition balance.
  · Save JSON with F3 / Ctrl+S regularly."#,
    ),
    (
        "Files, Export & Projects",
        r#"Open / import (F2 / Ctrl+O):
  Supports JSON, MOD, XM, IT, WAV, MP3, VGM. Accepts relative, absolute and ~ paths.
  Import pushes the current project to project history, so closing can return to it.

Save (F3 / Ctrl+S):
  Saves directly when current file is JSON; otherwise opens Save As dialog.
  Closing (F4 / Ctrl+Q) with unsaved changes shows an integrated save prompt:
    [Save & Close] [Discard & Close] [Cancel]
  If a project history entry exists, closing restores it; if on a new project with no history,
  an exit confirmation appears: [Yes, exit] [No, stay].

Rename (F6 / Ctrl+E):
  Changes the current project name (header and export slug).

Reset (F5 / Ctrl+R):
  Resets current project settings and restores default theme and layout (removes layout.json).

Export (F7 / Ctrl+D):
  Opens the integrated export panel; choose format and press Enter:
  JSON / WAV / MOD(8CHN) / XM / IT / VGM / MP3 / ALL.
  Output goes to export/<slug>.* by default; MP3 needs ffmpeg or lame.
  · Old F3-F8/F11 per-format shortcuts are cancelled; unified under F7 / Ctrl+D.
  · Old Alt+S/Alt+R/Alt+A save shortcuts are cancelled."#,
    ),
    (
        "Help, Window Help & Troubleshooting",
        r#"Help system:
  · F12 or ? — open / close built-in detailed tutorial (these 13 pages).
  · Tab search panel: field-name header row above results (channel/row/code/jianpu/engine/HW code); single-line result rows without repeated labels align under headers; row numbers match Pattern grid zero-based; ←→ scrolls horizontally on overflow; ↑↓ selects (single result auto-selected), Enter jumps to channel/cell; Tab auditions only the selected result once (engine loop audition removed); Esc closes.
  · Ctrl+F12 or Ctrl+? — open current-window help panel:
    lists all applicable shortcuts for the active window; type English or key keywords to filter;
    ↑↓/j/k select; Enter executes the corresponding command (if single-key executable); Esc closes.
    Non-Pattern windows show global shortcuts; Pattern adds Pattern-specific shortcuts.
  · Shortcut help/tutorial/note panel/search/export/close prompt/file prompt are all embedded in the
    main Pattern area, never floating dialogs; Esc closes the active panel.
  · Footer is fixed to 3 rows: row 1 lists F1–F12 global shortcuts on the left and the current behavior/status on the far right; rows 2/3 show the current window/panel main shortcuts.

FAQ:
  · Letters do not insert notes: Pattern uses fixed 1-7 jianpu input; letters are now commands/movement.
  · Need sharps/flats: use Enter code panel (C#4, F#4, etc.); old #/b prefixes are cancelled.
  · Function keys captured by terminal: configure F1-F12 passthrough if needed.
  · No sound: check --no-audio and audio backend paplay/pw-play/aplay.
  · Display issues: F5 / Ctrl+R resets theme/layout, or delete ~/.config/rkt/layout.json.
  · Exit app: use F4 / Ctrl+Q exit confirmation flow; Ctrl+C is retained only as an emergency quit (see HELP.md)."#,
    ),
    (
        "Shortcut Migration & Differences",
        r#"This version rebuilds all shortcuts per RKT-快捷键和功能.md. Full cancelled/pending list: HELP.md.

Key migrations:
  · F1 tutorial -> F12 / ?; F1 is now New Project; old Ctrl+E new -> F6 / Ctrl+E rename.
  · Old F3-F8/F11 export -> unified F7 / Ctrl+D export panel.
  · Old F9 language -> F11 / Ctrl+U; old F10 scope -> F9 / Ctrl+K; old F12 fullscreen -> F10 / Ctrl+P.
  · Tab focus cycle -> Ctrl+1 / Ctrl+2 / Ctrl+3; Tab in Pattern opens search panel.
  · Loop toggle l -> F8 / Ctrl+L; l is now move right.
  · Old piano keys zsxdcvgbhnjm / q2w3er5t6y7u -> cancelled; fixed 1-7 jianpu.
  · Old 8/9 input octave -> loop range start/end recording (u/d adjust current cell octave).
  · Old Ctrl+Z / Ctrl+Y -> cancelled; Pattern z/t undo/redo history.
  · All old Alt+* -> cancelled (settings remain in control panel; mute new s, audition new \\ in Pattern).
  · j/k functions are swapped: k=up (↑), j=down (↓), matching arrow keys; spec document updated.
  · History Enter rollback and PgUp/PgDn/Home/End shortcuts cancelled; Ctrl+3 focus/view remains.
  · Ctrl+C quit is not in spec; retained as emergency quit and listed in HELP.md for review.

Spec inconsistencies:
  · TAB appears twice: hold-to-show cell/channel details and search panel/next TAB input;
    terminal key-release support is limited and the two functions conflict; current implementation is search panel.
  · Other implementation notes (project history stack simplification, terminal differences) are in HELP.md."#,
    ),
];

pub fn pages(lang: Lang) -> &'static [(&'static str, &'static str)] {
    if lang.is_zh() { ZH } else { EN }
}

pub fn page_count(lang: Lang) -> usize {
    pages(lang).len()
}
