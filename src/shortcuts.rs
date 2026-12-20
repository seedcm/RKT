//! Concise bilingual shortcut reference for the current implementation.

use crate::i18n::Lang;

pub struct Group {
    pub title: &'static str,
    pub rows: Vec<(&'static str, &'static str)>,
}

pub fn groups(lang: Lang) -> Vec<Group> {
    if lang.is_zh() {
        vec![
            Group {
                title: "全局快捷键（忽略大小写）",
                rows: vec![
                    ("Esc", "有面板时关闭当前面板；否则停止或取消当前操作"),
                    ("F1 / Ctrl+N", "新建项目（恢复默认工程设置；当前项目压入内存历史）"),
                    ("F2 / Ctrl+O", "输入路径打开或导入文件；面板内支持 ls/cd/pwd/chmod/help 命令、Tab 路径补全；↑/↓ 选择 ls/Tab 结果并填入路径（无结果时历史），Enter 打开选中文件/进入选中并列出目录，或输入结果名称后 Enter 打开；PgUp/PgDn 滚动输出"),
                    ("F3 / Ctrl+S", "保存或另存为 JSON 工程"),
                    ("F4 / Ctrl+Q", "关闭当前项目：保存提示；有项目历史则返回上一项目；否则退出确认/新建空白"),
                    ("F5 / Ctrl+R", "重置当前工程、主题与布局为默认；保留语言偏好"),
                    ("F6 / Ctrl+E", "重命名当前项目（不重命名磁盘文件）"),
                    ("F7 / Ctrl+D", "打开导出面板（JSON/WAV/MOD/XM/IT/VGM/MP3/ALL，写入 export/）"),
                    ("F8 / Ctrl+L", "切换整曲循环播放开关"),
                    ("F9 / Ctrl+K", "循环切换示波器模式（MIX / ALL CH / ACTIVE）"),
                    ("F10 / Ctrl+P", "切换全屏示波器"),
                    ("F11 / Ctrl+U", "切换中文 / English 并保存语言偏好"),
                    ("F12 / ?", "打开或关闭内置教程（13 页）"),
                    ("Ctrl+F12 / Ctrl+?", "打开当前窗口可搜索帮助面板；Enter 执行可模拟的单键命令"),
                    ("Ctrl+1", "聚焦编曲窗口"),
                    ("Ctrl+2", "聚焦歌曲与乐器窗口"),
                    ("Ctrl+3", "聚焦历史记录窗口"),
                    ("Ctrl+8", "最大化/恢复当前焦点窗口（仅编曲、歌曲与乐器、历史记录）"),
                    ("Ctrl+9", "循环切换主题（5 套，各自含背景色；保存到配置）"),
                    ("Ctrl+0", "布局调整模式：←/→ 减少/增加宽度，↑/↓ 减少/增加高度，Alt+方向键与相邻窗口对调；Ctrl+1/2/3 切换焦点；再按保存并退出；终端拦截时用 Alt+0 或 Ctrl+Shift+0"),
                    ("h / ←", "向左移动一格或通道；在可调设置项上降低数值"),
                    ("l / →", "向右移动一格或通道；在可调设置项上提高数值"),
                    ("k / ↑", "向上移动一格或选择上一项"),
                    ("j / ↓", "向下移动一格或选择下一项"),
                ],
            },
            Group {
                title: "编曲窗口专用快捷键（忽略大小写）",
                rows: vec![
                    ("1-7", "在当前格按简谱输入当前八度音符（C D E F G A B）"),
                    ("8", "记录循环段落起点；移动光标后按 9 记录终点；Esc 取消；仅内存保存"),
                    ("9", "记录循环段落终点（用于 Space 播放；循环开关开启时循环该段）"),
                    ("0", "写入 OFF（休止/断音）"),
                    ("Enter", "打开音符/效果代码面板：输入 C-404445 或空格分隔格式；实时提示按光标字段显示；←/→/Home/End 移动光标并原地覆盖字符；Enter 写入"),
                    ("\\", "按键发声开关（默认开启；输入音符与调整设置时预听）"),
                    ("Tab", "打开搜索面板：不区分大小写搜索所有通道；上方显示字段表头（通道/行/代码/简谱/引擎/硬件编码），单行结果对齐；行号从 00 开始；←/→ 横向滚动；↑/↓ 选择；Enter 跳转；Tab 单次试听选中结果；Esc 关闭"),
                    ("=", "BPM 增加（范围 40..300）"),
                    ("-", "BPM 降低（范围 40..300）"),
                    ("u", "当前格音符八度升高"),
                    ("d", "当前格音符八度降低"),
                    ("Backspace", "删除当前格音符与乐器编号，保留效果"),
                    ("Del", "清除当前格全部内容（音符、乐器、效果）"),
                    ("x", "删除当前行，下方行上移"),
                    ("o", "在当前行下方插入空行并移动光标，下方行下移"),
                    ("q", "切换到上一章节"),
                    ("e", "切换到下一章节"),
                    ("[", "删除当前章节标记，后续章节顺序前移"),
                    ("]", "在当前章节后新增章节标记并切换，后续章节顺序后移"),
                    ("Space", "播放/停止；有循环段落时仅播放该段；循环开关开启时循环"),
                    ("f", "试听当前格（含效果）"),
                    ("g", "试听当前行全部通道（含效果）"),
                    ("s", "切换当前通道静音"),
                    ("z", "历史回滚上一步"),
                    ("t", "历史恢复到下一步"),
                    ("c", "复制当前格到应用剪贴板（不写入系统剪贴板）"),
                    ("v", "将应用剪贴板粘贴到当前格"),
                    (",", "当前章节速度增加"),
                    (".", "当前章节速度降低"),
                    ("b", "循环切换当前通道引擎并试听"),
                ],
            },
        ]
    } else {
        vec![
            Group {
                title: "Global (case-insensitive)",
                rows: vec![
                    ("Esc", "close active panel; otherwise stop or cancel current operation"),
                    ("F1 / Ctrl+N", "new project (default project settings; current project pushed to in-memory history)"),
                    ("F2 / Ctrl+O", "open or import a file by path; prompt supports ls/cd/pwd/chmod/help, Tab completion; ↑/↓ selects ls/Tab results and fills path (history when no results); Enter opens selected file/enters selected dir, or type a result name + Enter; PgUp/PgDn scroll output"),
                    ("F3 / Ctrl+S", "save or save as JSON project"),
                    ("F4 / Ctrl+Q", "close project: save prompt; restore project history if present; otherwise exit confirmation/new blank"),
                    ("F5 / Ctrl+R", "reset project, theme and layout to defaults; keep language preference"),
                    ("F6 / Ctrl+E", "rename current project (does not rename file on disk)"),
                    ("F7 / Ctrl+D", "open export panel (JSON/WAV/MOD/XM/IT/VGM/MP3/ALL, writes to export/)"),
                    ("F8 / Ctrl+L", "toggle song loop playback"),
                    ("F9 / Ctrl+K", "cycle oscilloscope mode (MIX / ALL CH / ACTIVE)"),
                    ("F10 / Ctrl+P", "toggle fullscreen oscilloscope"),
                    ("F11 / Ctrl+U", "switch Chinese / English and save language preference"),
                    ("F12 / ?", "open/close built-in 13-page tutorial"),
                    ("Ctrl+F12 / Ctrl+?", "open searchable current-window help; Enter executes simulatable single-key commands"),
                    ("Ctrl+1", "focus Pattern window"),
                    ("Ctrl+2", "focus Song & Instrument window"),
                    ("Ctrl+3", "focus History window"),
                    ("Ctrl+8", "maximize/restore focused window (only Pattern, Song & Instrument, History)"),
                    ("Ctrl+9", "cycle themes (5 presets, each with its own background; saved to config)"),
                    ("Ctrl+0", "layout edit mode: ←/→ decrease/increase width, ↑/↓ decrease/increase height, Alt+arrows swap with adjacent window; Ctrl+1/2/3 switch focus; press again to save and exit; use Alt+0 or Ctrl+Shift+0 if terminal captures it"),
                    ("h / ←", "move left one cell/channel; decrease adjustable value outside Pattern"),
                    ("l / →", "move right one cell/channel; increase adjustable value outside Pattern"),
                    ("k / ↑", "move up one row / select previous item"),
                    ("j / ↓", "move down one row / select next item"),
                ],
            },
            Group {
                title: "Pattern window only (case-insensitive)",
                rows: vec![
                    ("1-7", "enter jianpu note at current octave (C D E F G A B)"),
                    ("8", "record loop range start; move cursor then press 9 for end; Esc cancels; memory only"),
                    ("9", "record loop range end (used by Space playback; loops range when loop toggle is on)"),
                    ("0", "write OFF (rest / note off)"),
                    ("Enter", "open note/effect code panel: C-404445 or spaced format; live hints follow cursor field; ←/→/Home/End move cursor and overwrite in place; Enter writes"),
                    ("\\", "toggle key audition (default on; previews notes and setting changes)"),
                    ("Tab", "open search panel: case-insensitive search across channels; header row (channel/row/code/jianpu/engine/HW code) and aligned single-line results; zero-based rows from 00; ←/→ horizontal scroll; ↑/↓ select; Enter jumps; Tab auditions selected result once; Esc closes"),
                    ("=", "increase BPM (range 40..300)"),
                    ("-", "decrease BPM (range 40..300)"),
                    ("u", "raise current cell note octave"),
                    ("d", "lower current cell note octave"),
                    ("Backspace", "delete note and instrument number, keep effect"),
                    ("Del", "clear whole cell (note, instrument, effect)"),
                    ("x", "delete current row, rows below shift up"),
                    ("o", "insert blank row below current row and move cursor, rows below shift down"),
                    ("q", "switch to previous section"),
                    ("e", "switch to next section"),
                    ("[", "delete current section marker; later section order shifts earlier"),
                    ("]", "insert section marker after current and switch; later section order shifts later"),
                    ("Space", "play/stop; loop range only if recorded; loops when loop toggle is on"),
                    ("f", "audition current cell including effects"),
                    ("g", "audition all channels in current row including effects"),
                    ("s", "toggle current channel mute"),
                    ("z", "rollback history one step"),
                    ("t", "restore history forward one step"),
                    ("c", "copy current cell to in-app clipboard (not system clipboard)"),
                    ("v", "paste in-app clipboard to current cell"),
                    (",", "increase current section speed"),
                    (".", "decrease current section speed"),
                    ("b", "cycle current channel engine and audition"),
                ],
            },
        ]
    }
}

/// Legacy shortcuts/functions that are no longer active.
pub fn canceled(lang: Lang) -> Vec<(&'static str, &'static str)> {
    if lang.is_zh() {
        vec![
            ("F1（旧）", "打开教程 → 已取消，改用 F12 / ?"),
            ("F3-F8 / F11（旧）", "分格式导出/导出全部 → 已取消，统一使用 F7 / Ctrl+D"),
            ("F9 / F10 / F12（旧）", "语言/示波器模式/全屏示波器 → 已取消，分别改用 F11 / F9 / F10"),
            ("Tab（旧）", "焦点切换 → 已取消，改用 Ctrl+1/2/3；编曲 Tab 现为搜索面板"),
            ("Ctrl+Z / Ctrl+Y", "撤销/重做 → 已取消，改用编曲 z / t"),
            ("Ctrl+N / Ctrl+D / Ctrl+E / Ctrl+W", "旧新建 Pattern/复制 Pattern/新建工程/关闭 → 已取消或改为当前 F 键功能"),
            ("Ctrl+B / Ctrl+T / Ctrl+X", "章节管理器/快捷键总览/清空 Pattern → 已取消"),
            ("Ctrl+← / Ctrl+→", "切换 order → 已取消"),
            ("Alt+*（旧）", "另存为、按键发声、引擎切换、静音、章节/行速度、快捷键分组等 → 已取消（当前功能改用列出的新键或在面板中调整）"),
            ("键盘钢琴 / # / b", "字母钢琴输入、简谱升降前缀 → 已取消，改用 1-7 与 Enter 代码面板"),
            ("PgUp / PgDn / Home / End（旧）", "编曲导航/翻页 → 已取消（输入框内文本编辑仍保留 Home/End）"),
            ("历史窗口 Enter / PgUp / PgDn / Home / End", "历史回滚与导航 → 已取消，改用 z / t；Ctrl+3 仍可聚焦查看"),
            ("Tab 按住详情", "按住显示格子/通道详情未实现（与搜索面板冲突，当前仅搜索面板）"),
            ("Ctrl+C", "立即退出程序（规范外保留的应急键）"),
        ]
    } else {
        vec![
            ("F1 (old)", "open tutorial -> cancelled; use F12 / ?"),
            ("F3-F8 / F11 (old)", "per-format/all export -> cancelled; use F7 / Ctrl+D"),
            ("F9 / F10 / F12 (old)", "language/scope mode/fullscreen scope -> cancelled; use F11 / F9 / F10"),
            ("Tab (old)", "focus cycle -> cancelled; use Ctrl+1/2/3; Pattern Tab is now search"),
            ("Ctrl+Z / Ctrl+Y", "undo/redo -> cancelled; use Pattern z / t"),
            ("Ctrl+N / Ctrl+D / Ctrl+E / Ctrl+W", "old new Pattern/duplicate Pattern/new project/close -> cancelled or remapped to current F keys"),
            ("Ctrl+B / Ctrl+T / Ctrl+X", "section manager/shortcut overview/clear Pattern -> cancelled"),
            ("Ctrl+← / Ctrl+→", "switch order -> cancelled"),
            ("Alt+* (old)", "save-as, key audition, engine cycle, mute, section/row speed, shortcut groups, etc. -> cancelled (use listed keys or control panel)"),
            ("Keyboard piano / # / b", "letter piano input and jianpu accidental prefixes -> cancelled; use 1-7 and Enter code panel"),
            ("PgUp / PgDn / Home / End (old)", "Pattern paging/jump -> cancelled (Home/End remain in text inputs)"),
            ("History Enter / PgUp / PgDn / Home / End", "history rollback/navigation -> cancelled; use z / t; Ctrl+3 still focuses History"),
            ("Hold-Tab details", "hold-to-show cell/channel details not implemented (conflicts with search; search panel only)"),
            ("Ctrl+C", "immediate quit (emergency key retained outside original spec)"),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorized_groups_exist_in_both_languages() {
        for lang in [Lang::Zh, Lang::En] {
            let g = groups(lang);
            assert!(g.len() >= 2);
            assert!(g.iter().all(|group| !group.title.is_empty() && !group.rows.is_empty()));
        }
    }

    #[test]
    fn keys_are_unique_within_each_group() {
        use std::collections::HashSet;
        for lang in [Lang::Zh, Lang::En] {
            for group in groups(lang) {
                let mut seen = HashSet::new();
                for (key, _) in &group.rows {
                    assert!(seen.insert(*key), "duplicate key {key} in {}", group.title);
                }
            }
        }
    }

    #[test]
    fn spec_shortcuts_present_and_no_ctrl_shift() {
        for lang in [Lang::Zh, Lang::En] {
            let all: Vec<&str> = groups(lang)
                .iter()
                .flat_map(|g| g.rows.iter().map(|(k, _)| *k))
                .collect();
            for needed in [
                "F1 / Ctrl+N", "F2 / Ctrl+O", "F3 / Ctrl+S", "F4 / Ctrl+Q",
                "F5 / Ctrl+R", "F6 / Ctrl+E", "F7 / Ctrl+D", "F8 / Ctrl+L",
                "F9 / Ctrl+K", "F10 / Ctrl+P", "F11 / Ctrl+U", "F12 / ?",
                "Ctrl+F12 / Ctrl+?", "Ctrl+1", "Ctrl+2", "Ctrl+3",
                "Ctrl+8", "Ctrl+9", "Ctrl+0", "h / ←", "l / →", "k / ↑", "j / ↓",
                "1-7", "8", "9", "0", "Enter", "Tab", "\\", "=", "-", "u", "d",
                "Backspace", "Del", "x", "o", "q", "e", "[", "]", "Space",
                "f", "g", "s", "z", "t", "c", "v", ",", ".", "b",
            ] {
                assert!(all.contains(&needed), "missing spec key {needed}");
            }
            assert!(all.iter().all(|k| !k.contains("Ctrl+Shift")));
            assert!(!canceled(lang).is_empty());
        }
    }
}
