# RKT 界面截图索引

本目录包含 RKT 当前版本（v0.5.0）主要功能窗口的终端截图。截图由 release 二进制在 Linux Wayland / foot 1.28 终端中运行生成：

- 宽屏截图：150 列 × 46 行（默认自动主题）
- 窄屏布局截图：72 列 × 44 行
- 主题截图：分别按 `Ctrl+9` 切换后截取；所有彩色/单色主题在相同示例曲与窗口布局下拍摄
- 截图在未设置 `NO_COLOR` 的环境中拍摄（真实彩色；NO_COLOR 会使 crossterm 关闭颜色输出）；主题截图包含各自配套背景色
- 截图未做文字修改，仅按窗口内容区域裁剪

| 文件 | 功能位置 | 说明 |
| --- | --- | --- |
| [main_wide_zh.png](main_wide_zh.png) | 主界面 / Tracker 编曲 | 宽屏主界面：示波器、Pattern、简谱、硬件编码、歌曲与乐器、历史记录，含示例曲 |
| [main_narrow_zh.png](main_narrow_zh.png) | 自适应布局 | 72 列窄屏垂直堆叠布局与自适应顶栏/底栏 |
| [main_english.png](main_english.png) | 双语界面 | English 界面 |
| [playing.png](playing.png) | 播放 | 播放状态、播放头、顶栏状态标签 |
| [control_focus.png](control_focus.png) | 歌曲与乐器 / 合成引擎 | `Ctrl+2` 聚焦歌曲与乐器参数面板 |
| [history_focus.png](history_focus.png) | 历史记录 | `Ctrl+3` 聚焦历史记录面板与上下文底栏提示 |
| [fullscreen_scope.png](fullscreen_scope.png) | 示波器 | `F10` 全屏 8 通道示波器 |
| [note_panel_notes.png](note_panel_notes.png) | 音符/效果代码面板 | 清空输入后实时显示全部支持的音符提示 |
| [note_panel_instruments.png](note_panel_instruments.png) | 音符/效果代码面板 | 音符输入完成后显示全部乐器编码与名称 |
| [note_panel_effects.png](note_panel_effects.png) | 音符/效果代码面板 | 乐器输入完成后显示全部效果类型与参数范围 |
| [tab_search.png](tab_search.png) | Tab 搜索面板 | 字段表头、单行结果、零基行号与横向滚动布局 |
| [shortcut_help.png](shortcut_help.png) | 当前窗口帮助 | `Ctrl+F12` 可搜索帮助面板（示例搜索 F8） |
| [tutorial.png](tutorial.png) | 内置教程 | `F12` 双语 13 页教程 |
| [export_panel.png](export_panel.png) | 导出格式 | `F7` 导出格式面板 |
| [file_prompt.png](file_prompt.png) | 文件操作 | `F2` 打开/导入面板（路径输入 + 当前目录/格式/命令提示） |
| [file_commands.png](file_commands.png) | 文件操作 | F2 面板内 `cd src` + `ls` 输出，并用 `↑/↓` 选择结果（路径填入输入行，选中项高亮） |
| [rename_prompt.png](rename_prompt.png) | 项目重命名 | `F6` 修改项目名称 |
| [close_prompt.png](close_prompt.png) | 关闭/保存确认 | 修改项目后按 `F4` 的关闭确认面板 |
| [layout_edit.png](layout_edit.png) | 窗口布局 | `Ctrl+0` / `Alt+0` 布局调整模式（方向键缩放、Alt+方向键对调） |
| [themes.png](themes.png) | 主题 | 亮色 / 黑客绿 / 琥珀 / 单色 四套预设拼图 |
| [theme_light.png](theme_light.png) | 主题 | 亮色主题 |
| [theme_hacker_green.png](theme_hacker_green.png) | 主题 | 黑客绿主题 |
| [theme_amber.png](theme_amber.png) | 主题 | 琥珀主题 |
| [theme_mono.png](theme_mono.png) | 主题 | 单色主题 |

> 默认主题按终端深浅色自动选择，因此默认截图使用深色配色；亮色主题自带浅色背景，黑客绿 / 琥珀 / 单色各自带独立暗色背景。若你的终端设置了 `NO_COLOR`，所有主题都会变成单色。

