//! Built-in bilingual detailed tutorial: app operations + music composition.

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

界面区域：
  · 顶栏：曲名、BPM、Speed、乐器编号、八度、语言、播放状态、循环与示波器模式。
  · 左列从上到下：示波器 → 编曲（Pattern）→ 简谱 · 实时；示波器与简谱的通道列均与编曲通道列严格对齐。
  · 编曲（Pattern）：8 通道 Tracker 网格；每个通道列顶部固定 4 行标签（通道名称 / 合成器引擎 / 乐器 / 行速度）；每个 Pattern 行行首显示当前八度（o4，按 8/9 同步变化）。
  · 示波器（编曲上方）：按对齐的通道列显示各通道波形，F10 切换混合/全部/活动通道。
  · 简谱 · 实时（编曲下方）：与编曲通道列对齐显示简谱网格（1=C · '高八度 · ,低八度 · 0休止）。
  · 顶部右侧从上到下：通道硬件与编码 → 歌曲与乐器 → 历史记录。
  · 通道硬件与编码（右栏顶部）：逐通道引擎/寄存器摘要与格子十六进制编码。
  · 歌曲与乐器（硬件面板下方）：BPM、Speed、乐器、合成引擎、ADSR、FM/OPL2 参数。
  · 历史记录（歌曲与乐器下方）：按操作列出全部历史步骤（可无限增长），Tab 聚焦后可用 ↑↓ 选择并按 Enter 回溯到任意步骤。
  · 底栏：当前激活窗口模块的帮助提示与最近操作/导出状态消息。

第一次使用建议：
  1) 按 Space 播放示例曲，观察 Pattern 自动滚动、通道示波器与标题高亮。
  2) 按 Tab 切到“歌曲与乐器”，用 ↑↓←→ 调整 BPM/Speed、合成引擎与 ADSR。
  3) 按 Tab 回“编曲”，方向键移动光标；Enter 试听当前格，Ctrl+Enter 试听整行。
  4) 按 z s x d c ... 输入音符；F10 切换示波器模式，F12 进入全屏示波器。
  5) 按 Ctrl+T 查看快捷键分类总览；按 F1 或 Esc 关闭本教程；Ctrl+C 退出。"#,
    ),
    (
        "操作与快捷键",
        r#"全局快捷键：
  Space — 播放 / 停止（从当前 order、当前行开始）
  Tab — 切换焦点：编曲 → 歌曲与乐器 → 历史记录 → 编曲
  l — 开关整曲循环
  Alt+P — 按键发声 开 / 关（默认开启；输入音符与调整设置时即时试听）
  Alt+G — 循环切换全局引擎（跟随乐器 / 18 种合成引擎）
  Alt+E — 循环切换当前光标通道的引擎（跟随全局 / 乐器 / 18 种引擎）
  Alt+D — 关闭 / 启用当前光标通道（关闭后不发声）
  Alt+T — 循环切换当前行速度覆盖（跟随章节/全局 / 1..16 ticks/行）
  Alt+8 / Alt+9 — 减少 / 增加当前章节行数（1..1024 行；超过 64 行循环 Pattern；章节面板中作用于选中章节）
  F9 — 中文 / English 即时切换（写入 ~/.config/rkt/config.json）
  F10 — 示波器模式：混合 / 全部通道 / 活动通道
  F12 — 全屏示波器（再按 F12 或 Esc 退出）
  F1 — 打开 / 关闭本教程
  Ctrl+T — 打开 / 关闭快捷键分类总览（Esc 关闭）
  Ctrl+C — 退出程序

文件与工程：
  Ctrl+O — 打开 / 导入文件（JSON / MOD / XM / IT / WAV / MP3 / VGM）
  Ctrl+E — 新建空白工程（停止播放、清空工程并重置历史）
  Ctrl+W — 关闭当前项目（回到新建空白工程）
  Ctrl+S — 保存当前 JSON 工程（未保存或非 JSON 来源时弹出另存为）
  Alt+S — 另存为
  Alt+R — 保存并重命名
  Alt+A — 另存并重命名（副本）

编曲（Pattern）面板：
  方向键 — 移动行 / 通道光标
  PgUp / PgDn — 向上 / 向下翻 16 行
  Home / End — 首行 / 末行
  Enter — 试听当前选中格的输出音频
  Ctrl+Enter — 试听当前整行全部通道的输出音频
  zsxdcvgbhnjm — 键盘模式：当前八度 C..B
  q2w3er5t6y7u — 键盘模式：高一个八度 C..B
  1-7 — 简谱模式：当前八度 C D E F G A B；# / b 前缀输入升 / 降号（如 #1、b3）
  Alt+J — 切换 键盘音符 ↔ 简谱 1-7
  0 — 写入 OFF（休止 / 断音）
  Backspace — 删除当前光标音符（保留效果）
  Delete — 清空当前光标单元格（音符 / 乐器 / 效果）
  f — 循环效果预设（--- / 0xy / 4xy / 1xx / 2xx / Axy）
  [ / ] — 上一个 / 下一个乐器（默认 11 个乐器）
  8 / 9 — 降低 / 升高输入八度（1..7）
  Ctrl+Z — 撤回上一步编辑
  Ctrl+Y — 重做被撤回的编辑
  Ctrl+X — 一键清除当前 Pattern 全部单元格
  Ctrl+N / Ctrl+D — 新增空 Pattern / 复制当前 Pattern
  Ctrl+← / Ctrl+→ — 上一个 / 下一个 order 槽
  Ctrl+B — 编曲章节面板（↑↓ 选择 · Enter 跳转 · ←/→ 章节速度 · Alt+8/9 章节行数 · n 新增 · r 重命名 · d 删除）
  Alt+N — 在当前 order 新增章节
  Alt+M — 重命名当前章节
  Alt+X — 删除当前章节

歌曲与乐器面板：
  ↑ / ↓ — 选择 36 个设置项
  ← / → — 调整当前项（可按住连续调整，即时生效；按键发声开启时试听）
  Home / End — 跳到第一项 / 最后一项
  · 第 16 项“按键发声”：开 / 关
  · 第 17 项“全局引擎”：跟随乐器 / 18 种引擎（全局覆盖所有未单独设置的通道）
  · 第 18-25 项“通道 1-8 引擎”：跟随全局/乐器 / 18 种引擎（单通道单独覆盖）
  · 第 26-33 项“通道 1-8 关闭”：开 = 关闭不发声，关 = 正常发声
  · 第 34 项“当前行速度”：跟随章节/全局 / 1..16 ticks/行（也可按 Alt+T 循环）
  · 第 35 项“当前章节速度”：跟随全局 / 1..16 ticks/行（当前 order 无章节时显示“无章节”）
  · 歌曲与乐器面板中按音符键仅用于试听（按键发声开启时）并给出提示；要写入音符请按 Tab 回到编曲面板
  · 第 36 项“当前章节行数”：1..1024 行（默认 64；超过 64 行循环 64 行 Pattern；当前 order 无章节时显示“无章节”；也可用 Alt+8 / Alt+9 调整）
  · 章节行数限制该 order 槽位播放的行数（超过 64 行按 Pattern 循环）；播放、WAV/MP3/VGM 渲染与试听遵循该限制，MOD/XM/IT 保持标准 64 行格式
  · 速度优先级：行速度 > 章节速度 > 全局 Speed；顶部 SPD 在覆盖时高亮并显示 (行)/(章节)
  · 引擎优先级：单通道引擎 > 全局引擎 > 音符所在乐器的合成引擎
  · 顶栏显示“引擎 …”“通道引擎 CHx”“关闭通道 CHx”并以高亮色区分状态；通道硬件与编码面板显示实际生效的引擎与寄存器编码。
  · 底栏以 F1 帮助开头，仅显示当前激活模块（编曲 / 歌曲与乐器 / 历史记录）的帮助提示；F1 打开/关闭内嵌帮助教程面板，Ctrl+T 打开完整快捷键分类面板（均内嵌主界面）。

历史记录面板（歌曲与乐器下方）：
  · 在历史面板按音符键（键盘或简谱）会自动切回编曲面板并输入音符；
  Tab — 切换焦点：编曲 → 歌曲与乐器 → 历史记录
  ↑ / ↓ — 选择历史步骤（PgUp/PgDn 快速移动，Home/End 最早/最新）
  Enter — 回溯到选中的历史步骤（类似撤回；后续已执行记录保留并灰色显示）
  · 每次编辑追加一条带说明的记录；● 当前步骤，○ 当前步骤之后（灰色，可再次选择回溯），▸ 选中项
  · 历史不设步数上限（按内存增长）；Ctrl+Z / Ctrl+Y 与历史位置同步；打开/关闭项目重置历史"#,
    ),
    (
        "界面、自动缩放与示波器",
        r#"布局与通道信息自动缩放：
  · 宽屏左列从上到下依次为：示波器 → 编曲（Pattern）→ 简谱 · 实时；
    示波器与简谱使用与编曲相同的通道列几何（前缀/列宽/分隔），三者的 CH1…CH8 严格纵向对齐。
  · 每个编曲通道列顶部固定 4 行标签：
    第 1 行：通道名称（CH1…CH8，修改黄色/静音红色/选中高亮）；
    第 2 行：当前通道合成器引擎（按单通道引擎 > 全局引擎 > 乐器引擎的有效值）；
    第 3 行：当前通道乐器（编号 + 名称）；
    第 4 行：当前通道行速度（有效 ticks/行）；
    列宽随窗口自适应，过长的乐器/引擎名称以省略号截略。
  · 每个 Pattern 行行首显示当前输入八度：紧凑格式 “·00 o4”，宽屏完整格式 “·00 O4”；
    按 8/9 调整八度后，所有行显示同步更新。
  · Pattern 面板按宽度自动选择格式：
    宽屏：完整 “C-4 01 445”；中等/窄屏：紧凑 “C-401445”（仍保留音符/乐器/效果全部信息）；
    窄屏自动减少同时显示的通道数，标题精简显示当前 CH 范围，方向键横向滚动访问全部 8 通道，
    且示波器/编曲/简谱三个面板同步滚动保持列对齐。
  · 面板高度、通道标签宽度、控制项标签宽度、顶栏与标题均随窗口尺寸自动调整。
  · 宽屏右侧栏从上到下依次为：通道硬件与编码 → 歌曲与乐器 → 历史记录；
    窄屏从上到下依次为：示波器 → Pattern → 简谱 · 实时 → 通道硬件与编码 → 歌曲与乐器 → 历史记录。
  · 顶部“通道硬件与编码”面板：逐通道显示引擎/硬件、当前乐器与音符、寄存器编码摘要
    （GB/NES/SID/OPL2/PCM/PIT 等）以及当前格子的 4 字节十六进制编码
    （音符 乐器 效果码 效果参数）；宽屏两行详情，窄屏自动压缩为单行。
  · 编曲下方“简谱 · 实时”面板：将当前 Pattern 的 8 通道音符实时转换为简谱网格，
    通道列与编曲通道列严格对齐；标题显示当前行范围与 1=C；# 为升号，' 为高八度，, 为低八度，
    0 为 OFF/休止，· 为空白；随光标/播放行滚动，编辑、撤回、切换 Pattern/Order 与播放时实时更新。
  · “歌曲与乐器”下方是“历史记录”面板：按项列出所有编辑操作（不设 100 步上限，按内存增长），
    Tab 切到该窗口，↑↓/PgUp/PgDn/Home/End 选择，Enter 回溯到选中步骤；当前步骤之后的
    已执行记录保留并灰色显示，可再次选择回溯。
  · 底栏以 F1 帮助开头，只显示当前激活窗口模块（编曲 / 歌曲与乐器 / 历史记录）的帮助提示；
    不再常驻显示全局快捷键或其他模块标签；F1 打开内嵌帮助教程面板，
    Ctrl+T 打开内嵌快捷键分类总览；Alt+1…6 可直接打开对应分组内嵌面板；面板内 Alt+1…6 切换、Esc/Ctrl+T 关闭。
  · 所有弹窗（帮助/教程、快捷键总览、章节管理、章节输入、文件路径输入）均内嵌主界面 Pattern 面板区域，
    不再单独弹出或遮挡其他面板。
  · 顶栏与上下文帮助底栏会按窗口宽度自动换行；底栏以 F1 帮助开头并仅显示当前激活模块/面板帮助提示。
  · 功能开启/非默认状态时对应标签高亮显示：播放、循环开、非全部示波器模式、简谱输入、
    切换后的语言、全屏等使用选中高亮色；关闭/默认状态保持普通次要颜色。
  · 主界面通道标签第 1 行（CH1…CH8）在对应通道存在未保存修改时使用黄色高亮（含音符/乐器/效果修改、通道引擎、全局引擎或通道关闭修改）；静音通道整行标签红色高亮；顶栏“已修改”提示同步以黄色高亮列出被修改的通道（如 `已修改 CH1,CH3 *`），保存/加载/关闭或撤回后恢复。
  · 当前/播放行色带、通道标题、选中单元格与示波器通道指示器统一使用选中高亮色；
    选中的通道、行与单元格以高亮反色条突出显示。
播放自动滚动：
  · 播放时 Pattern 自动将当前播放行居中滚动，并跟随 order/pattern 切换。
  · 当前行/播放行使用横贯所有可见通道的色带；播放行左侧显示 “>”。
  · 停止后停留在当前位置，方便继续编辑。
示波器：
  · 主界面示波器面板位于编曲窗口上方，通道波形列与编曲通道列严格对齐、宽度一致；
    窄屏横向滚动通道时示波器与编曲、简谱同步保持对齐。
  · 全部通道模式显示所有可见通道的示波器；活动通道模式只显示活跃通道的示波器
    （按通道活跃状态与波形能量判断）；混合模式显示单一混音波形。
  · 全屏模式（F12）：隐藏编曲/控制面板，8 个通道从上往下单独排列，
    每个示波器占满窗口宽度，尽可能放大；再按 F12/Esc 退出。
  · 各通道示波器标题随实时信号高亮/变暗：有信号时使用与 CH4 相同的选中高亮色（白字+深蓝底、●），
    无信号或停止后立即变为次要暗色（○）；短促鼓点只让标题高亮闪烁。
  · 示波器波形本身始终保持恒定强调色与稳定绘制，不随信号闪烁。
  · 波纹颜色统一使用主题强调色，不再随振幅变化。
  · 底栏以 F1 帮助开头，仅显示当前激活模块帮助提示；F1 打开/关闭内嵌教程帮助面板，Alt+1…6 打开其他分组内嵌面板，Ctrl+T 打开完整快捷键面板，Esc 关闭。"#,
    ),
    (
        "编曲基础",
        r#"时间与节拍：
  · 每 tick 时间 = 2.5 / BPM 秒；每行时间 = Speed × 2.5 / BPM 秒。
  · 示例曲 BPM=132、Speed=6：每行约 113.6ms，16 行约 1.82 秒（4/4 一小节）。
  · BPM 控制整体速度，Speed 控制每行所需 tick 数；BPM 越高、Speed 越小越快。
  · 常见鼓点（每小节 16 行）：底鼓 0/4/8/12，军鼓 4/12，踩镲 2/6/10/14 或更密。
音符输入：
  · 光标移到目标通道与行，按 zsxdcvgbhnjm（当前八度）或 q2w3er5t6y7u（高八度）。
  · 单元格同时记录当前乐器编号；用 [ ] 选乐器或到乐器面板调整。
  · 按 0 写入 OFF 让通道进入 Release；Backspace 删除音符（保留效果）；Delete 清空整个单元格；8 / 9 调整八度。
Pattern 与 Order：
  · Pattern 是 64 行 × 8 通道片段；Order 是播放顺序表。
  · Ctrl+N 新增空 Pattern；Ctrl+D 复制当前 Pattern 并追加到顺序表。
  · l 开关整曲循环；播放从当前 order 的光标行开始。
  · 单独速度：Alt+T 循环当前行速度覆盖；Ctrl+B 章节面板内 ←/→ 调整章节速度；
    优先级 行速度 > 章节速度 > 全局 Speed（1..16 ticks/行）。
  · 章节行数：Alt+8 / Alt+9（章节面板中作用于选中章节）或设置第 36 项调整当前章节
    播放行数（1..1024，默认 64）；超过 64 行按 64 行 Pattern 循环播放；超出章节行数的行不播放。
  · 播放中手动移动光标或输入音符会暂停“光标跟随播放头”，避免实时输入丢音；重新播放恢复跟随。
  · 在历史面板按音符键会自动切回编曲面板并输入；歌曲与乐器面板按音符键仅试听并给出提示。
  · 简谱模式支持 # / b 升降号前缀（先按前缀再按 1-7，例如 #1=C#、b3=Eb）。
  · 所有编辑会即时同步到正在运行的播放/合成线程。"#,
    ),
    (
        "8 通道分工与示例曲拆解",
        r#"示例曲 Neon Keygen 的 8 通道分工：
  CH1  GB Pulse 主旋律（Pattern B 最后一小节改为 OPL2 Bell）
  CH2  NES Triangle 低音（每小节根音 + 八度跳进）
  CH3  SID Pulse 琶音和弦（0xy 琶音效果）
  CH4  NES Noise 鼓组（底鼓/军鼓/踩镲）
  CH5  OPL2 Bell 和弦铃音（每 4 行一个分解和弦音）
  CH6  SID Saw 和声铺底（长音 + 4xy 颤音）
  CH7  PC Speaker 提示音（间歇 beep 呼应主旋律）
  CH8  Game Boy Noise 踩镲/沙锤（反拍律动）
和声进行：
  Pattern A：A minor → F major → C major → G major
  Pattern B：A minor → F major → G major → E major（G# 导音）
  Order 顺序 [0, 1, 0] = A → B → A；可按 l 关闭循环。
编配思路：
  · 低频（CH2）稳定根音，建立和声基础。
  · 中频（CH3/CH5/CH6）提供琶音、铃音与铺底，制造空间感。
  · 高频（CH1/CH7/CH8）负责旋律、呼应和节奏细节。
  · 8 通道不必同时满负荷；利用留白、交替与音量平衡让混音清晰。"#,
    ),
    (
        "编曲教程：旋律、低音与鼓组",
        r#"1) 选择和声与音阶：
   · 新手先用自然小调或大调。A 小调音阶：A B C D E F G。
   · 写 4 小节和弦进行（如 Am-F-C-G），每小节一个根音。
2) 写低音（CH2）：
   · 每小节第 0 行写根音（A2/F2/C3/G2），第 8 行可跳高八度或五度。
   · 低音不要过密，保持节奏稳定与清晰。
3) 写鼓组（CH4/CH8）：
   · 4/4：底鼓 0/4/8/12；军鼓 4/12；踩镲 2/6/10/14 或更密。
   · Pattern B 可增加底鼓/踩镲密度（每 2 行或每行）制造推进感。
4) 写主旋律（CH1）：
   · 从和弦音（根音/三度/五度）开始，加入经过音与切分节奏。
   · 每 2 小节重复并改变结尾；第二段可升八度或换合成引擎。
   · 用 4xy 颤音或 0xy 琶音装饰长音。
5) 和声与色彩（CH3/CH5/CH6）：
   · CH3 用 0xy 和弦分解；CH5 Bell 高八度点缀；CH6 长音铺底。
   · 调节 ADSR：Sustain/Release 过长会盖住主旋律，适当缩短更干净。
6) 编排结构：
   · 常见：Intro A → A' → B → A；或 A → B → A（示例曲）。
   · 用 Ctrl+D 复制 Pattern 后修改结尾/鼓组，避免整首完全重复。"#,
    ),
    (
        "效果器与音色设计",
        r#"效果器（Pattern 中按 f 循环预设）：
  0xy  Arpeggio：每 tick 在和弦音间切换，xy 为半音偏移组合。
  4xy  Vibrato：按 xy 控制速度与深度做音高颤动，适合 Lead 与长音。
  1xx  Slide Up：向上滑音，xx 越大越快。
  2xx  Slide Down：向下滑音。
  Axy  Volume Slide：每 tick 渐强/渐弱（x 上滑，y 下滑）。
音色参数（歌曲与乐器面板）：
  · Synth engine：18 种引擎循环切换（含 Sample/PCM 采样器）。
  · Pulse duty：占空比 5%..75%；越窄越尖，50% 最厚。
  · Attack / Decay / Sustain / Release：包络时间（ms）与持续电平。
  · Volume：乐器整体音量 0..15。
  · FM ratio：调制器/载波频率比；整数比更协和，非整数更金属。
  · FM index：FM 调制深度；越大越亮/越噪，适中保留音高感。
  · FM feedback：反馈 0..7；增加边带与粗糙感。
  · OPL2 waveform：正弦/半波正弦/整流正弦/脉冲正弦，改变谐波。
引擎家族：
  Pulse/Triangle/Saw/Noise/FM/OPL2；C64 SID：Pulse/Saw/Triangle/Noise；
  Game Boy：Pulse/Triangle/Noise；NES：Pulse/Triangle/Noise；PC Speaker：方波；
  Sample/PCM：导入 MOD/XM/IT 采样或 WAV/MP3 音频生成的采样器乐器。
  非当前引擎的参数会变暗，但仍可调整后切换引擎试听。"#,
    ),
    (
        "从零编一首歌：步骤化流程",
        r#"步骤 1：确定速度与结构
  · 在“歌曲与乐器”设 BPM（120~150）与 Speed（4~6）；Ctrl+N 建新 Pattern。
  · 决定长度与顺序，如 Order [0,0,1,0] 或 A→B→A。
步骤 2：先铺鼓与低音
  · CH4 写底鼓/军鼓，CH8 写踩镲/沙锤；CH2 写根音低音。
  · 按 Space 播放，确认节奏稳定、低音清晰。
步骤 3：加入和声与琶音
  · CH3 用 0xy 写和弦分解；CH5 用 Bell 点缀；CH6 长音铺底。
  · 看示波器检查各通道能量，避免所有通道同时过响。
步骤 4：写主旋律与呼应
  · CH1 写 4 小节旋律；CH7 用短促 PC Speaker beep 做呼应。
  · 用 4xy 修饰长音，1xx/2xx 做滑音过渡。
步骤 5：制造变化
  · Ctrl+D 复制为 B 段；改和弦最后一小节（如 E 大调导音）、
    增加鼓组密度、换 CH1 音色（如 OPL2 Bell）或提高八度。
步骤 6：试听、调整、导出
  · Tab 调整 ADSR/duty/FM 参数；用示波器检查是否过密或过载。
  · F3 导出 WAV；F5/F6 导出 XM/IT 外部对比；F11 导出全部。
  · 每完成一步按 Ctrl+S 保存工程，下次用 --load / Ctrl+O 打开继续。"#,
    ),
    (
        "导出、命令行、配置与排错",
        r#"导出：
  Ctrl+S 工程 JSON；F3 WAV；F4 MOD（8CHN）；F5 XM；F6 IT；
  F7 VGM；F8 MP3；F11 导出全部到 export/<slug>.*。
  MP3 需要 ffmpeg（libmp3lame）或 lame；VGM 中 SID 映射为 AY8910/SN76489，
  因为 VGM 没有标准 C64 SID 命令；WAV/MP3/MOD/XM/IT 使用内置真实合成器。
命令行：
  rkt [OPTIONS] --demo --new --no-audio --lang auto|zh|en --load FILE
  --export-wav/mod/xm/it/vgm/mp3 FILE --save-project FILE --export-all DIR
配置与语言：
  · 语言偏好：~/.config/rkt/config.json（兼容旧的 ~/.config/keygen-tui/config.json）。
  · 配色与 rtop 一致并自动深浅色；若终端设置 NO_COLOR=1 颜色会被禁用。
音频与排错：
  · 播放优先 paplay → pw-play → aplay 输出 44.1kHz 立体声 PCM；都不可用时静默运行。
  · 无声音：检查系统音量、播放器命令；可用 --no-audio 只检查视觉/时钟。
  · 导出失败：检查目录写权限与 ffmpeg/lame 是否安装。
  · 旧 4 通道工程 JSON 自动补齐到 8 通道；MOD 采用 8CHN 扩展标识，
    请使用支持 8 通道 MOD 的播放器（libopenmpt/OpenMPT/ffmpeg 均可）。
  · 窗口变化后布局自动重算；如遇异常按 Ctrl+C 退出重开即可。"#,
    ),
    (
        "文件操作与导入",
        r#"文件操作快捷键：
  Ctrl+O — 打开 / 导入文件（JSON / MOD / XM / IT / WAV / MP3 / VGM）
  Ctrl+E — 新建空白工程（停止播放、清空工程并重置历史）
  Ctrl+W — 关闭当前项目（回到新建空白工程）
  Ctrl+S — 保存当前 JSON 工程（未保存或非 JSON 来源时弹出另存为）
  Alt+S — 另存为（保存到新路径并切换当前文件，原文件保留）
  Alt+R — 保存并重命名（保存到新路径，删除旧 JSON 并切换；源模块/音频文件不会被删除）
  Alt+A — 另存并重命名副本（保留原文件与当前编辑路径）

路径对话框：
  Enter 确认 · Esc 取消 · Ctrl+U 清空
  ←→ / Home / End 移动光标 · Backspace / Delete 删除字符
  支持相对路径、绝对路径与 ~ 开头路径。

主界面文件信息（顶栏）：
  实时显示当前文件格式（JSON / MOD / XM / IT / WAV / MP3 / VGM / NEW）、
  磁盘文件大小与路径；大小每帧从磁盘刷新，外部修改文件会立即更新；
  编辑后未保存时显示 “已修改 *”；当前 Pattern 有修改通道时显示 “已修改 CHx…” 并黄色高亮，同时对应通道列标题（CH1…CH8）黄色高亮。

导入格式行为：
  · JSON：完整恢复工程（包括乐器、采样与 Pattern）。
  · MOD / XM / IT：解析最多 8 通道的 Pattern、Order、音符、效果与 PCM 采样乐器，
    导入后可在 Tracker 中播放和编辑；原始模块文件不会被覆盖。
  · WAV / MP3：解码（MP3 需要 ffmpeg）为单声道采样乐器并自动设置速度，
    生成可播放/编辑的 Sample/PCM 工程；可继续改音符、八度、效果和其他通道。
  · VGM：RKT 导出的 VGM 内嵌可编辑工程数据（自定义数据块），可导入继续编辑；
    不含内嵌工程数据的外部 VGM 会提示无法编辑。
  · 命令行同样支持导入：rkt --load/--import FILE [--export-* ...]"#,
    ),
    (
        "章节、简谱、按键发声与预听、清除",
        r#"编曲章节（Sections）：
  · 每个章节保存名称 + order + 速度 + 行数（1..1024，默认 64；超过 64 行循环 Pattern），可标记在任意 order 位置，并随工程 JSON 保存。
  · 顶栏实时显示当前 order 的章节名（§ 名称）及自定义行数（章节行数 n，超过 64 行显示 `(循环)`）；默认 64 行时仅显示名称。
  · Ctrl+B 打开章节面板：↑↓ 选择 · Enter 跳转到对应 order · ←/→ 调整章节速度 ·
    Alt+8/9 调整选中章节行数 · n 新增 · r 重命名 · d 删除 · Esc 关闭。
  · 直接快捷键：Alt+N 在当前 order 新增章节；Alt+M 重命名当前 order 章节；
    Alt+X 删除当前 order 章节；Alt+8 / Alt+9 减少 / 增加当前章节行数；修改立即生效并标记工程已修改。
简谱输入模式：
  · Alt+J 在“键盘音符”和“简谱 1-7”之间切换，顶栏会显示当前输入模式。
  · 简谱模式：1-7 = 当前八度的 C D E F G A B；可先按 # 或 b 再按 1-7 输入升 / 降号
    （如 #1 = C#、b7 = Bb/A#）；0 = OFF/休止；8 / 9 调整八度；Backspace 删除音符（保留效果）；Delete 清除整个单元格；f 切换效果。
  · 键盘模式：保留 ZSXDCVGBHNJM / Q2W3ER5T6Y7U 两排钢琴键位。
按键发声与即时预听：
  · 按键发声开关默认开启。按 Alt+P，或在“歌曲与乐器”面板选择第 16 项“按键发声”，
    用 ← / → 切换开 / 关；设置会写入 ~/.config/rkt/config.json 并在下次启动恢复。
  · 开启后：输入音符、按 [ ] 切换乐器、调整 BPM/合成引擎/ADSR 等参数时，
    会即时试听对应的输出音频；连续输入替换前一个预听音；示波器同步显示波形与活动通道。
  · 关闭时：输入音符与调整设置静默执行，不自动播放音频；但可随时用方向键选中后按
    Enter 试听当前格，或 Ctrl+Enter 试听当前整行全部通道（显式试听始终可用）。
  · 播放中修改参数仍会通过实时替换 Song 立即作用到当前发声通道（含音量/ADSR/引擎参数）。
通道关闭（Mute）：
  · Alt+D 切换当前光标通道关闭；也可在“歌曲与乐器”面板第 26-33 项逐通道切换。
  · 关闭后该通道在播放、实时预听、Enter/Ctrl+Enter 试听与导出中均不发声；
    切换瞬间立即静音正在发声的通道，再次启用后后续音符恢复发声。
  · Pattern 音符数据与简谱显示保留；顶栏显示红色高亮“关闭通道 CHx”，主界面该通道列标题红色高亮，
    示波器/硬件面板标注 ×；可随时 Ctrl+Z 撤回。
一键清除：
  · Ctrl+X 一键清空当前 Pattern 的全部 64×8 单元格并立即生效（标记已修改）。
  · Backspace 仅删除当前光标音符并保留效果；Delete 清除整个单元格；0 写入 OFF 而不是删除该格。
  · 所有章节/清除/参数修改后可按 Ctrl+S 保存，Ctrl+O 导入工程恢复。"#,
    ),
    (
        "撤回、重做、历史记录与快捷键分类面板",
        r#"撤回 / 重做 / 历史记录（Undo / Redo / History）：
  · Ctrl+Z：撤回上一步；Ctrl+Y：重做下一步（与历史记录当前位置同步）。
  · 可撤回的操作包括：音符输入、OFF、清除单元格、一键清除 Pattern、效果循环、
    乐器参数与 BPM/Speed 调整、Loop 开关、新增/复制 Pattern、章节新增/重命名/删除、
    通道/全局引擎、通道关闭、行/章节速度等。
  · “歌曲与乐器”窗口下方新增“历史记录”固定窗口（最少显示 3 行，最多按内存无限增长）：
    Tab 切换到该窗口；↑↓ 选择历史项，PgUp/PgDn/Home/End 快速移动；Enter 回溯到选中步骤。
  · 每次编辑都会按项记录（如“输入音符 C-4 · CH1 第 1 行”“清空 Pattern 1”）；
    当前步骤后的已执行记录仍保留但灰色显示，仍可选中并再次回溯（类似 git 历史）。
  · 回溯到较早步骤后再做新编辑，新的记录插入当前步骤之后，旧的后续记录保持灰色并可继续选择。
  · ● 表示当前步骤，○ 表示灰色后续步骤，▸ 表示当前选中项；撤回/回溯会恢复歌曲内容与“已修改”状态，
    并立即同步到播放线程；采样数据不会重复占用内存；打开/关闭项目会重置历史。
快捷键分类总览：
  · 底栏以 F1 帮助开头，仅显示当前激活模块（编曲 / 歌曲与乐器 / 历史记录）的帮助提示；
    F1 打开/关闭内嵌帮助教程面板；Alt+1…6 打开其他分组内嵌面板，Esc/Ctrl+T 关闭；Ctrl+T 为完整快捷键面板。
  · 按 Ctrl+T 打开完整快捷键内嵌面板；面板内按类别列出全部快捷键及说明。
  · 面板内 ↑↓ / PgUp / PgDn 滚动，Home/End 首尾，Esc 关闭；再按 Ctrl+T 也可关闭。
  · 快捷键/教程/章节/文件路径界面互斥并全部内嵌于主界面，不再弹出独立浮窗。
  · 示波器波纹固定使用主题强调色，已取消按振幅变化的彩色渐变。
  · 按键发声开关（Alt+P，默认开启）与语言偏好保存在 ~/.config/rkt/config.json。"#,
    ),
];

const EN: &[(&str, &str)] = &[
    (
        "Quick Start",
        r#"RKT (RUST-KEYGEN-TUI) is an 8-channel tracker, 18-engine chip/FM/sampler synth and 8-channel scope.

Launch:
  rkt                default Neon Keygen demo
  rkt --lang zh      force Chinese
  rkt --lang en      force English
  rkt --new          start from an empty pattern
  rkt --no-audio     silent clock (scopes still run)

Screen regions:
  · Header: song, BPM, Speed, instrument, octave, language, playback, loop & scope.
  · Left column top-to-bottom: Scope -> Pattern -> Jianpu · Live; scope and jianpu channel columns align exactly with Pattern channels.
  · Pattern: 8-channel tracker grid; each channel column has a fixed 4-row label (channel name / synth engine / instrument / row speed); every pattern row shows the current octave prefix (o4; changes with 8/9).
  · Scope (above Pattern): aligned per-channel waveforms; F10 cycles Mix / All / Active.
  · Jianpu · Live (below Pattern): live numbered-notation grid aligned with Pattern channels (1=C · 'up octave · ,down octave · 0 rest).
  · Right column top-to-bottom: Channel HW & Codes -> Song & Instrument -> History.
  · Channel HW & Codes (top right): per-channel engine/register summary & hex cell bytes.
  · Song & Instrument (below HW & Codes): BPM, Speed, instrument, synth, ADSR, FM/OPL2 parameters.
  · History (below Song & Instrument): lists every operation step (unbounded); Tab focus, ↑↓ select, Enter rolls back to any step.
  · Footer: help hint for the active panel/module plus the latest action/export status message.

First run:
  1) Press Space to play the demo; watch auto-scrolling, scopes and title highlights.
  2) Press Tab, adjust BPM/Speed, synth engine and ADSR with arrows.
  3) Tab back, move with arrows; Enter auditions current cell, Ctrl+Enter auditions the row.
  4) Type notes with z s x d c ...; F10 cycles scope mode, F12 toggles fullscreen.
  5) Ctrl+T opens the shortcut reference; F1 or Esc closes this tutorial; Ctrl+C quits."#,
    ),
    (
        "Controls & Shortcuts",
        r#"Global:
  Space — play / stop from current order and row
  Tab — cycle focus: Pattern -> Song & Instrument -> History -> Pattern
  l — toggle whole-song loop
  Alt+P — key audition on / off (default on; note/setting keys play audio when on)
  Alt+G — cycle global engine (follow instruments / 18 synth engines)
  Alt+E — cycle current cursor channel's engine (follow global / instrument / 18 engines)
  Alt+D — mute / unmute current cursor channel (silent when muted)
  Alt+T — cycle current row speed override (follow section/global / 1..16 ticks/row)
  Alt+8 / Alt+9 — decrease / increase current section rows (1..1024; >64 loops Pattern; selected section in manager)
  F9 — instant Chinese / English toggle (~/.config/rkt/config.json)
  F10 — scope mode: Mix / All channels / Active channels
  F12 — fullscreen scopes (press F12 or Esc again to exit)
  F1 — open / close this tutorial
  Ctrl+T — open / close categorized shortcut reference (Esc closes)
  Ctrl+C — quit

File & project:
  Ctrl+O — open / import file (JSON / MOD / XM / IT / WAV / MP3 / VGM)
  Ctrl+E — new blank project (stop playback, clear project and reset history)
  Ctrl+W — close current project (back to a new empty project)
  Ctrl+S — save current JSON project (prompts Save As if unsaved/non-JSON)
  Alt+S — save as
  Alt+R — save + rename
  Alt+A — save as + rename (copy)

Pattern panel:
  Arrows — move row / channel cursor
  PgUp / PgDn — jump 16 rows up / down
  Home / End — first / last row
  Enter — audition audio of the selected cell
  Ctrl+Enter — audition all channels in the current row
  zsxdcvgbhnjm — piano mode: C..B in current octave
  q2w3er5t6y7u — piano mode: C..B one octave higher
  1-7 — jianpu mode: C D E F G A B in current octave; prefix # / b for sharp/flat (e.g. #1, b3)
  Alt+J — toggle piano keys <-> jianpu 1-7
  0 — write OFF (note off/release)
  Backspace — delete current cursor note (keeps effect)
  Delete — clear current cursor cell (note / instrument / effect)
  f — cycle effect presets (---/0xy/4xy/1xx/2xx/Axy)
  [ / ] — previous / next instrument (11 defaults)
  8 / 9 — octave down / up (1..7)
  Ctrl+Z — undo last edit
  Ctrl+Y — redo undone edit
  Ctrl+X — clear every cell in current Pattern
  Ctrl+N / Ctrl+D — new empty pattern / duplicate current pattern
  Ctrl+Left / Ctrl+Right — previous / next order slot
  Ctrl+B — section manager (↑↓ select · Enter jump · ←/→ section speed · Alt+8/9 section rows · n add · r rename · d delete)
  Alt+N — add section at current order
  Alt+M — rename current section
  Alt+X — delete current section

Song & Instrument panel:
  Up / Down — select one of 36 settings
  Left / Right — adjust current setting (hold for repeats; auditions only when Key audition is on)
  Home / End — first / last setting
  · 16th "Key audition": on / off
  · 17th "Global engine": follow instruments / 18 engines (overrides all non-overridden channels)
  · 18th-25th "Channel 1-8 engine": follow global/instrument / 18 engines (per-channel override)
  · 26th-33rd "Channel 1-8 mute": on = muted/silent, off = normal sound
  · 34th "Row speed": follow section/global / 1..16 ticks/row (or Alt+T cycles it)
  · 35th "Section speed": follow global / 1..16 ticks/row (shows "no section" if none)
  · In the Song & Instrument panel, note keys only audition (when Key audition is on) with a hint;
    press Tab back to Pattern to write notes
  · 36th "Section rows": 1..1024 rows (default 64; >64 loops the 64-row Pattern; shows "no section" if none; Alt+8 / Alt+9 also works)
  · Section rows limit how many rows that order slot plays (>64 loops the Pattern); playback, WAV/MP3/VGM and audition honor it;
    MOD/XM/IT keep standard fixed 64-row patterns
  · Speed precedence: row speed > section speed > global Speed; header SPD highlights and
    shows (ROW)/(SECTION) while overridden
  · Engine precedence: per-channel engine > global engine > cell instrument's synth engine
  · Header shows "ENGINE …", "CH ENG CHx", "MUTED CHx" highlighted by state; Channel HW & Codes shows effective engine & registers.
  · Footer starts with F1 Help and only shows the active module's help hint (Pattern / Song & Instrument / History); F1 toggles the integrated tutorial/help panel; Ctrl+T opens the integrated full shortcut panel.

History panel (below Song & Instrument):
  · Note keys (keyboard or jianpu) switch focus to Pattern and insert notes;
  Tab — cycle focus: Pattern -> Song & Instrument -> History
  Up / Down — select history step (PgUp/PgDn fast, Home/End oldest/newest)
  Enter — roll back to selected step (later executed records remain grayed and selectable)
  · Each edit appends a described entry; ● current step, ○ grayed future step, ▸ selected item
  · History has no step cap (grows with memory); Ctrl+Z / Ctrl+Y follow history positions;
    opening/closing a project resets history"#,
    ),
    (
        "Layout Scaling & Oscilloscope",
        r#"Layout & responsive channel geometry:
  · Wide left column top-to-bottom: Scope -> Pattern -> Jianpu · Live;
    Scope and Jianpu share Pattern's channel geometry (prefix/cell width/separators) so CH1…CH8 align vertically.
  · Each Pattern channel column has a fixed 4-row label:
    row 1: channel name (CH1…CH8; modified yellow / muted red / selected highlight);
    row 2: current channel synth engine (effective channel > global > instrument engine);
    row 3: current channel instrument (number + name);
    row 4: current channel row speed (effective ticks/row);
    column width adapts to the window; long instrument/engine names are ellipsized.
  · Every Pattern row prefix shows the current input octave: compact "·00 o4", wide full "·00 O4";
    pressing 8/9 updates every row immediately.
  · Pattern format scales with width:
    wide: full "C-4 01 445"; medium/narrow: compact "C-401445" (keeps note/inst/effect);
    narrow shows fewer channels with compact title, arrows scroll horizontally to all 8 channels,
    and Scope/Pattern/Jianpu scroll together keeping columns aligned.
  · Panel heights, label widths, control label widths, header and titles adapt to the window.
  · Wide right column top-to-bottom: Channel HW & Codes -> Song & Instrument -> History;
    narrow top-to-bottom: Scope -> Pattern -> Jianpu · Live -> Channel HW & Codes -> Song & Instrument -> History.
  · Top Channel HW & Codes panel: engine/hardware, instrument & note, register summary
    (GB/NES/SID/OPL2/PCM/PIT etc.) and 4-byte hex cell encoding per channel; two lines when tall, one when narrow.
  · Below Pattern, Jianpu · Live converts notes into a numbered grid with channel columns aligned to Pattern;
    title shows visible rows and 1=C; # sharp, ' high octave, , low octave, 0 OFF/rest, · empty; updates live.
  · Below Song & Instrument is History: lists every edit operation (no 100-step cap, grows with memory);
    Tab focuses it; ↑↓/PgUp/PgDn/Home/End select; Enter rolls back; executed records after current step stay grayed and selectable.
  · Footer starts with F1 Help and only shows the currently active module's help hint (Pattern / Song & Instrument / History);
    global shortcuts and other module tags are no longer shown; F1 toggles the integrated help/tutorial panel;
    Ctrl+T opens the integrated full categorized shortcut panel; Alt+1…6 open their group panels; inside a panel Alt+1…6 switches, Esc/Ctrl+T closes.
  · All dialogs (help/tutorial, shortcuts, section manager, section name, file path) are embedded in the main Pattern panel area,
    never opening as separate floating windows or covering other panels.
  · Top info and the contextual help footer wrap as the window resizes; the footer starts with F1 Help and only shows the active module/panel help hint.
  · Labels highlight when a feature is on/non-default: playing, loop on, non-All scope mode,
    jianpu input, changed language, fullscreen, etc.; off/default labels stay muted.
  · Main channel label row 1 (CH1…CH8) turns yellow when that channel has unsaved changes (cells, channel/global engine or channel mute); muted channel label turns red; the header modified hint highlights in yellow and lists channels (e.g. `modified CH1,CH3 *`), clearing after save/load/close or undo.
  · Current/playing row band, channel headers, selected cell and scope channel indicators
    all use the unified selection colour; the selected channel/row/cell is highlighted.
Playback auto-scroll:
  · During playback Pattern centres the playing row and follows order/pattern changes.
  · Current/playing row uses a band spanning all visible channels; ">" marks playback.
  · After stopping the view stays at the last playing position for editing.
Oscilloscope:
  · The scope panel sits above Pattern with channel waveforms aligned exactly to Pattern columns;
    narrow horizontal scrolling keeps Scope, Pattern and Jianpu aligned.
  · All channels mode shows every visible channel scope; Active mode shows only active
    channels (live active state + waveform energy); Mix mode shows one mixed waveform.
  · Fullscreen (F12): hides other panels and stacks all 8 channels
    top-to-bottom, each using the full width for maximum detail; F12/Esc exits.
  · Scope channel titles highlight with live signal (same white-on-blue selected style and ● as CH4)
    and dim (muted + ○) immediately when silent or stopped; drum hits blink the title only.
  · The waveform itself stays constant accent colour and is drawn steadily without blinking.
  · Waveform colour is a single accent colour; it no longer changes with amplitude.
  · Footer starts with F1 Help and only shows the active module help hint; F1 toggles the integrated tutorial/help panel, Alt+1…6 open other inline group panels, Ctrl+T opens the full shortcut panel, Esc closes."#,
    ),
    (
        "Tracker Basics",
        r#"Timing:
  · One tick = 2.5 / BPM seconds; one row = Speed x 2.5 / BPM seconds.
  · Demo BPM=132, Speed=6: ~113.6 ms/row, 16 rows ~1.82 s (one 4/4 bar).
  · BPM controls overall tempo; Speed controls ticks per row.
  · Classic drums on 16 rows/bar: kick 0/4/8/12, snare 4/12, hats 2/6/10/14 or denser.
Note entry:
  · Move to a channel/row and press zsxdcvgbhnjm (current octave) or
    q2w3er5t6y7u (one octave higher).
  · The cell also stores the current instrument; pick with [ ] or the instrument panel.
  · 0 writes OFF (release); Backspace deletes the note (keeps effect); Delete clears the whole cell; 8 / 9 change octave.
Pattern & Order:
  · A pattern is 64 rows x 8 channels; the order list defines playback sequence.
  · Section rows: Alt+8 / Alt+9 (or setting 36) changes how many rows the current section plays
    (1..1024, default 64); rows above 64 loop the 64-row Pattern; rows past the limit are not played.
  · Moving the cursor or entering notes during playback pauses playhead-follow for the cursor so live
    input is not lost; pressing Space to start playback again re-enables follow.
  · In the History panel note keys switch back to Pattern and insert; in Song & Instrument note keys
    only preview with a hint. Jianpu mode supports # / b sharp/flat prefixes (#1 = C#, b3 = Eb).
  · Ctrl+N adds an empty pattern; Ctrl+D duplicates the current pattern.
  · l toggles song loop; playback starts from the cursor row in the current order.
  · Speed overrides: Alt+T cycles current row speed; Ctrl+B section manager Left/Right
    adjusts section speed; precedence row > section > global Speed (1..16 ticks/row).
  · Edits are sent live to the audio/render thread."#,
    ),
    (
        "8-Channel Demo Breakdown",
        r#"Neon Keygen channel roles:
  CH1  GB Pulse lead (last bar of pattern B switches to OPL2 Bell)
  CH2  NES Triangle bass (root + octave jumps each bar)
  CH3  SID Pulse arpeggio chords (0xy arpeggio)
  CH4  NES Noise drums (kick/snare/hats)
  CH5  OPL2 Bell chord bells (one chord tone every 4 rows)
  CH6  SID Saw harmony pad (long note + 4xy vibrato)
  CH7  PC Speaker beeps (call/response accents)
  CH8  Game Boy Noise hats/shakers (off-beat groove)
Harmony:
  Pattern A: A minor -> F major -> C major -> G major
  Pattern B: A minor -> F major -> G major -> E major (G# leading tone)
  Order [0, 1, 0] = A -> B -> A; press l to disable looping.
Arrangement ideas:
  · Low end (CH2): steady roots anchor the harmony.
  · Mids (CH3/CH5/CH6): arps, bells and pads create space.
  · Highs (CH1/CH7/CH8): melody, response and rhythmic detail.
  · All 8 channels need not be busy at once; use rests and balance for clarity."#,
    ),
    (
        "Composition: Melody, Bass & Drums",
        r#"1) Pick scale and progression:
   · Start with natural minor or major. A minor scale: A B C D E F G.
   · Write a 4-bar progression (Am-F-C-G), one root per bar.
2) Bass (CH2):
   · Put the root on row 0 (A2/F2/C3/G2); row 8 can jump an octave or fifth.
   · Keep bass sparse and rhythmically firm.
3) Drums (CH4/CH8):
   · 4/4: kick 0/4/8/12; snare 4/12; hats 2/6/10/14 or denser.
   · Pattern B can double kick/hat density for lift.
4) Lead (CH1):
   · Start on chord tones (root/third/fifth), add passing tones and syncopation.
   · Repeat every 2 bars with a changed ending; lift an octave or change synth.
   · Decorate long notes with 4xy vibrato or 0xy arpeggio.
5) Harmony & colour (CH3/CH5/CH6):
   · CH3 0xy arpeggios; CH5 high bell accents; CH6 sustained pad.
   · Tune ADSR: long Sustain/Release can bury the lead; shorten for clarity.
6) Structure:
   · Common: Intro A -> A' -> B -> A; or A -> B -> A (demo).
   · Duplicate with Ctrl+D then edit endings/drums to avoid pure repetition."#,
    ),
    (
        "Effects & Sound Design",
        r#"Effects (press f to cycle presets in Pattern):
  0xy  Arpeggio: rapidly cycles chord tones each tick; xy are semitone offsets.
  4xy  Vibrato: pitch vibrato with speed/depth from xy; good for leads/pads.
  1xx  Slide Up: upward pitch slide; larger xx is faster.
  2xx  Slide Down: downward pitch slide.
  Axy  Volume Slide: fade in/out per tick (x up, y down).
Instrument parameters (Song & Instrument panel):
  · Synth engine: cycle through 18 engines (including Sample/PCM sampler).
  · Pulse duty: 5%..75%; narrower is thinner, 50% thickest.
  · Attack/Decay/Sustain/Release: envelope times (ms) and sustain level.
  · Volume: instrument level 0..15.
  · FM ratio: modulator/carrier frequency ratio; integers consonant, fractions metallic.
  · FM index: FM depth; higher is brighter/noisier, moderate keeps pitch.
  · FM feedback: 0..7 adds sidebands and grit.
  · OPL2 waveform: sine / half-sine / rectified / pulse-sine harmonics.
Engine families:
  Pulse/Triangle/Saw/Noise/FM/OPL2; C64 SID: Pulse/Saw/Triangle/Noise;
  Game Boy: Pulse/Triangle/Noise; NES: Pulse/Triangle/Noise; PC Speaker: square.
  Irrelevant parameters dim automatically but can still be edited before switching."#,
    ),
    (
        "Build a Song Step by Step",
        r#"Step 1: Tempo & structure
  · Set BPM (120..150) and Speed (4..6) in Song & Instrument; Ctrl+N for a new pattern.
  · Plan length/order, e.g. Order [0,0,1,0] or A->B->A.
Step 2: Drums & bass first
  · CH4 kick/snare, CH8 hats; CH2 root bass.
  · Press Space to confirm tight rhythm and clear low end.
Step 3: Harmony & arpeggios
  · CH3 0xy arpeggios; CH5 bell accents; CH6 pad.
  · Watch the scope energy per channel so nothing dominates blindly.
Step 4: Lead & response
  · CH1 4-bar melody; CH7 short PC Speaker call/response beeps.
  · Use 4xy vibrato on long notes, 1xx/2xx slides for transitions.
Step 5: Variation
  · Ctrl+D for section B; change the last bar (e.g. E major), densify drums,
    switch CH1 instrument (e.g. OPL2 Bell) or raise an octave.
Step 6: Listen, tweak, export
  · Use Tab to tweak ADSR/duty/FM; check scope for overload or mud.
  · F3 WAV; F5/F6 XM/IT for external comparison; F11 exports every format.
  · Save with Ctrl+S after each step; reopen with --load or Ctrl+O."#,
    ),
    (
        "Export, CLI, Config & Troubleshooting",
        r#"Export:
  Ctrl+S project JSON; F3 WAV; F4 MOD (8CHN); F5 XM; F6 IT;
  F7 VGM; F8 MP3; F11 export all to export/<slug>.*.
  MP3 needs ffmpeg (libmp3lame) or lame. VGM maps SID to AY8910/SN76489 because
  VGM has no standard C64 SID command; WAV/MP3/MOD/XM/IT use built-in real synths.
CLI:
  rkt [OPTIONS] --demo --new --no-audio --lang auto|zh|en --load FILE
  --export-wav/mod/xm/it/vgm/mp3 FILE --save-project FILE --export-all DIR
Config & language:
  · Language preference: ~/.config/rkt/config.json (also reads legacy keygen-tui).
  · Colours match rtop with automatic dark/light; NO_COLOR=1 disables colour.
Audio & troubleshooting:
  · Playback prefers paplay -> pw-play -> aplay at 44.1 kHz stereo; else silent clock.
  · No sound: check system volume/player commands; --no-audio tests visuals/clock.
  · Export errors: check write permission and ffmpeg/lame availability.
  · Legacy 4-channel JSON pads to 8 channels automatically; MOD uses 8CHN,
    requiring an 8-channel-capable player (libopenmpt/OpenMPT/ffmpeg all work).
  · Layout recalculates on resize; if anything odd, Ctrl+C and relaunch."#,
    ),
    (
        "File Operations & Import",
        r#"File operation shortcuts:
  Ctrl+O — open / import file (JSON / MOD / XM / IT / WAV / MP3 / VGM)
  Ctrl+E — new blank project (stop playback, clear project and reset history)
  Ctrl+W — close current project (back to a new empty project)
  Ctrl+S — save current JSON project (prompts Save As if unsaved/non-JSON)
  Alt+S — save as (new path, switch to it, original kept)
  Alt+R — save + rename (new path, delete old JSON, switch; source audio files kept)
  Alt+A — save as + rename copy (keep original & current path)

Path dialog:
  Enter confirm · Esc cancel · Ctrl+U clear
  Left/Right / Home / End move cursor · Backspace / Delete erase
  Relative, absolute and ~ paths are accepted.

Header file info:
  Live format (JSON / MOD / XM / IT / WAV / MP3 / VGM / NEW), on-disk size and path.
  Size is refreshed from disk every frame and updates on external changes;
  unsaved edits show "modified *"; modified channels in the current Pattern turn their CHn column headers yellow and the header hint becomes "modified CHx…" in yellow highlight.

Import behaviour:
  · JSON: full editable project including instruments, samples and patterns.
  · MOD / XM / IT: up to 8 channels of patterns, orders, notes, effects and PCM
    sample instruments; playable/editable in the tracker; source file untouched.
  · WAV / MP3: decoded (MP3 needs ffmpeg) into a mono sampler instrument with an
    automatic tempo, creating an editable Sample/PCM project.
  · VGM: RKT-exported VGM embeds editable project data in a custom data block;
    external VGM without embedded project data reports that it cannot be edited.
  · CLI import works too: rkt --load/--import FILE [--export-* ...]"#,
    ),
    (
        "Sections, Jianpu, Key Audition & Clear",
        r#"Song sections:
  · Each section stores name + order + speed + rows (1..1024, default 64; >64 loops the Pattern), can mark any order slot and is saved in project JSON.
  · The header shows the current order's section name (§ name) live, plus custom row count (Section rows n, with `(loop)` above 64) when not 64.
  · Ctrl+B opens the section manager: ↑↓ select · Enter jump to order · Left/Right section speed ·
    Alt+8/9 selected section rows · n add · r rename · d delete · Esc close.
  · Direct shortcuts: Alt+N adds a section at the current order; Alt+M renames it;
    Alt+X deletes it; Alt+8 / Alt+9 decrease / increase current section rows; changes apply live and mark modified.
Jianpu (numbered notation) input:
  · Alt+J toggles between piano keys and jianpu 1-7; the header shows the current mode.
  · Jianpu mode: 1-7 = C D E F G A B in the current octave; prefix # or b before 1-7 for
    sharp / flat (e.g. #1 = C#, b7 = Bb/A#); 0 = OFF; 8 / 9 change octave; Backspace deletes note (keeps effect); Delete clears cell; f effects.
  · Piano mode keeps ZSXDCVGBHNJM / Q2W3ER5T6Y7U key mappings.
Key audition & live preview:
  · Key audition is on by default. Press Alt+P, or choose the 16th "Key audition" setting in
    Song & Instrument and toggle with Left/Right; the preference is saved in
    ~/.config/rkt/config.json and restored on next launch.
  · When on: entering notes, switching instruments with [ ], and adjusting BPM/synth/ADSR
    settings immediately audition the corresponding output audio; consecutive notes replace
    the previous preview voice; scopes show the preview waveform and active channels.
  · When off: note entry and setting changes stay silent (no automatic audio), while explicit
    Enter (selected cell) and Ctrl+Enter (whole row) auditioning remains available anytime.
  · Changing settings during playback still updates active channels live via Song replacement.
Channel mute / off:
  · Alt+D toggles the current cursor channel; or use the 26th-33rd settings per channel.
  · A muted channel produces no audio in playback, live preview, Enter/Ctrl+Enter audition
    or export; toggling instantly silences a sounding channel; new notes resume after unmute.
  · Pattern data and jianpu stay intact; header shows red-highlighted "MUTED CHx", the Pattern
    channel label turns red, and scopes/hardware mark ×; undo with Ctrl+Z.
One-key clear:
  · Ctrl+X clears every cell in the current pattern (64×8) immediately (marks dirty).
  · Backspace deletes only the cursor note and keeps the effect; Delete clears the whole cell; 0 writes OFF instead of deleting.
  · Save after edits with Ctrl+S; restore with Ctrl+O."#,
    ),
    (
        "Undo, Redo, History & Categorized Shortcuts",
        r#"Undo / Redo / History:
  · Ctrl+Z: undo one step; Ctrl+Y: redo one step (synced with the History position).
  · Undo covers note entry, OFF, clear cell, clear pattern, effect cycling, instrument
    and BPM/Speed edits, loop toggle, add/duplicate pattern, section edits, channel/global
    engine, channel mute, and row/section speed changes.
  · The History panel below Song & Instrument shows at least 3 rows and grows without a step cap (memory):
    Tab focuses it; ↑↓ select, PgUp/PgDn/Home/End move; Enter rolls back to the selected step.
  · Every edit appends a described item (e.g. "Note C-4 · CH1 row 1", "Clear pattern 1");
    executed records after the current step stay grayed and remain selectable (git-like history).
  · Editing after rolling back inserts the new record after the current step; old future records
    stay grayed and selectable. ● current step, ○ grayed future step, ▸ selected item.
  · Undo/rollback restores song content and modified state, syncing live to playback; sample
    waveforms are not duplicated in memory; open/close resets history.
Categorized shortcut reference:
  · Footer starts with F1 Help and only shows the active module's help hint (Pattern / Song & Instrument / History);
    F1 toggles the integrated help/tutorial panel; Alt+1…6 open other inline group panels, Esc/Ctrl+T closes; Ctrl+T = full overview.
  · Press Ctrl+T to toggle the integrated full categorized shortcut panel; Esc closes it.
  · In the panel: ↑↓ / PgUp / PgDn scroll, Home/End jump, Esc or Ctrl+T closes.
  · Shortcut/tutorial/section/path panels are mutually exclusive and embedded in the main interface, never separate floating windows.
  · Oscilloscope waveforms use a single accent colour; amplitude colour gradients were removed.
  · Key audition (Alt+P, on by default) and language preference are saved in ~/.config/rkt/config.json."#,
    ),
];

pub fn pages(lang: Lang) -> Vec<(&'static str, Vec<&'static str>)> {
    let src = if lang.is_zh() { ZH } else { EN };
    src.iter()
        .map(|(title, body)| (*title, body.lines().collect()))
        .collect()
}

pub fn page_count(lang: Lang) -> usize {
    if lang.is_zh() { ZH.len() } else { EN.len() }
}
