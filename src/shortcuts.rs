//! Keyboard shortcut reference derived from RKT-快捷键和功能.md.
//! Alternative keys are shown as "Key / Alt" and represented as one row.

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
                    ("Esc", "有弹出面板时关闭当前面板；无弹出面板时停止或取消当前所有操作"),
                    ("F1 / Ctrl+N", "新建项目（恢复默认项目设置并创建新的空白工程）"),
                    ("F2 / Ctrl+O", "打开或导入支持的文件或项目"),
                    ("F3 / Ctrl+S", "保存或另存为当前项目"),
                    ("F4 / Ctrl+Q", "关闭当前项目（提示是否保存）并创建新项目；有历史项目时返回历史项目；新建项目且无历史项目时询问是否退出应用"),
                    ("F5 / Ctrl+R", "重置当前项目所有设置为默认设置（包括主题和布局设置）"),
                    ("F6 / Ctrl+E", "重命名当前项目名称"),
                    ("F7 / Ctrl+D", "打开导出面板（JSON/WAV/MOD(8CHN)/XM/IT/VGM/MP3/ALL）"),
                    ("F8 / Ctrl+L", "开启或关闭循环播放功能"),
                    ("F9 / Ctrl+K", "循环切换示波器模式"),
                    ("F10 / Ctrl+P", "开启或关闭全屏显示示波器"),
                    ("F11 / Ctrl+U", "循环切换系统语言（中文 / English）"),
                    ("F12 / ?", "打开系统帮助菜单与详细教程"),
                    ("Ctrl+F12 / Ctrl+?", "打开当前窗口帮助面板：可搜索并执行当前窗口适用的快捷键"),
                    ("Ctrl+1", "切换到编曲窗口"),
                    ("Ctrl+2", "切换到歌曲与乐器窗口"),
                    ("Ctrl+3", "切换到历史记录窗口"),
                    ("Ctrl+8", "开启或关闭最大化当前焦点窗口（最大化时隐藏其他窗口）"),
                    ("Ctrl+9", "循环切换应用主题（5 套主题含各自配套背景色；保存到文件，下次启动自动读取）"),
                    ("Ctrl+0", "窗口布局调整模式：方向键调整焦点窗口大小（←减小宽度、→增加宽度、↑减小高度、↓增加高度），Alt+方向键与周围窗口对调；受影响窗口与内容随之变化；再按保存到文件并下次启动读取；若终端拦截 Ctrl+0（如 foot），使用等价键 Alt+0 或 Ctrl+Shift+0"),
                    ("h / ←", "向左移动一格或通道；聚焦其他窗口的可调设置时降低选项值"),
                    ("l / →", "向右移动一格或通道；聚焦其他窗口的可调设置时提高选项值"),
                    ("k / ↑", "向上移动一格；在其他窗口选择上一项 / 上一行"),
                    ("j / ↓", "向下移动一格；在其他窗口选择下一项 / 下一行"),
                ],
            },
            Group {
                title: "编曲窗口专用快捷键（忽略大小写，仅焦点在编曲窗口）",
                rows: vec![
                    ("1-7", "以简谱方式在当前选中格输入对应音符（当前八度 C D E F G A B）"),
                    ("8", "记录循环段落起点：从当前行开始记录，移动光标选结束行后按 9；Esc 取消记录"),
                    ("9", "记录循环段落终点，用于 Space 播放（若有循环段落仅播放循环段落；循环开关打开时循环播放）"),
                    ("0", "写入 OFF（休止 / 断音）"),
                    ("Enter", "打开音符 / 效果代码面板：可输入如 C-404445、G-403047 等代码；提示区随光标所在字段（音符/乐器/效果）实时显示当前位置支持的全部内容，每项按 具体编码：说明 格式并用“空格+||+空格”分隔，不显示括号；输入区可左右移动光标并单独修改光标位置的值，提示随光标位置实时切换；回车写入当前格"),
                    ("\\", "按键发声 开 / 关（默认开启；输入音符与调整设置时及时试听）"),
                    ("Tab", "打开搜索面板：不区分大小写按音符关键字搜索所有通道匹配格；搜索结果单行显示（不重复字段名称），搜索结果上方显示字段名称行（通道/行/代码/简谱/引擎/硬件编码），字段值按此顺序从左到右排列并与字段名称对齐；行号与编曲网格一致（从 00 开始）；内容超出窗口时 ←→ 方向键横向滚动；↑↓ 方向键选择结果（只有一个结果默认选中）；Enter 跳转到对应通道和格子；取消循环试听，按 Tab 仅试听当前选中结果一次（不循环、不切换引擎）；Esc 关闭面板（规范中 Tab 还定义了“按住显示当前格/通道详细信息”，两处定义冲突，详见 HELP.md）"),
                    ("=", "增加 BPM"),
                    ("-", "降低 BPM"),
                    ("u", "增加当前格音符八度"),
                    ("d", "降低当前格音符八度"),
                    ("Backspace", "删除当前格的内容，保留效果"),
                    ("Del", "删除当前格的所有内容（包括效果）"),
                    ("x", "删除当前行，下方行上移"),
                    ("o", "在当前格下方插入一行，光标移到新行，下方行下移"),
                    ("q", "切换到上一章节"),
                    ("e", "切换到下一章节"),
                    ("[", "删除当前章节，后面章节前移"),
                    ("]", "在当前章节后新增章节并切换，后面章节后移"),
                    ("Space", "从当前格开始播放或停止；有循环段落时仅播放或停止循环段落；循环开关打开时循环播放记录的段落"),
                    ("f", "试听当前选中格输出（包括效果）"),
                    ("g", "试听当前行所有通道输出（包括效果）"),
                    ("s", "关闭或启用当前光标通道（关闭后不发声）"),
                    ("z", "历史记录回滚到上一步"),
                    ("t", "历史记录恢复到下一步"),
                    ("c", "复制当前格到应用专用剪贴板（退出应用时清空）"),
                    ("v", "将应用剪贴板内容粘贴到当前格"),
                    (",", "增加当前章节速度"),
                    (".", "降低当前章节速度"),
                    ("b", "循环切换当前通道引擎，并播放切换引擎后的音符试听"),
                ],
            },
        ]
    } else {
        vec![
            Group {
                title: "Global (case-insensitive)",
                rows: vec![
                    ("Esc", "close active panel; otherwise stop or cancel all current operations"),
                    ("F1 / Ctrl+N", "new project (restore default project settings and create a blank project)"),
                    ("F2 / Ctrl+O", "open or import a supported file / project"),
                    ("F3 / Ctrl+S", "save or save as current project"),
                    ("F4 / Ctrl+Q", "close current project (prompt to save) and create new; return to project history if present; ask to exit on a new project with no history"),
                    ("F5 / Ctrl+R", "reset all current project settings to defaults (including theme and layout)"),
                    ("F6 / Ctrl+E", "rename current project"),
                    ("F7 / Ctrl+D", "open export panel (JSON/WAV/MOD(8CHN)/XM/IT/VGM/MP3/ALL)"),
                    ("F8 / Ctrl+L", "toggle song loop playback"),
                    ("F9 / Ctrl+K", "cycle oscilloscope mode"),
                    ("F10 / Ctrl+P", "toggle fullscreen oscilloscope"),
                    ("F11 / Ctrl+U", "cycle system language (Chinese / English)"),
                    ("F12 / ?", "open system help menu and detailed tutorial"),
                    ("Ctrl+F12 / Ctrl+?", "open current-window help panel: search and execute applicable shortcuts"),
                    ("Ctrl+1", "switch to Pattern window"),
                    ("Ctrl+2", "switch to Song & Instrument window"),
                    ("Ctrl+3", "switch to History window"),
                    ("Ctrl+8", "toggle maximize focused window (hide other windows)"),
                    ("Ctrl+9", "cycle application theme (5 themes each with matching background; saved to file; loaded on next start)"),
                    ("Ctrl+0", "window layout mode: arrows resize focused window (← decrease width, → increase width, ↑ decrease height, ↓ increase height), Alt+arrows swap with adjacent window; affected windows and content reflow; press again to save and load on next start; if terminal captures Ctrl+0 (e.g. foot), use Alt+0 or Ctrl+Shift+0 fallback"),
                    ("h / ←", "move left one cell or channel; on adjustable setting outside Pattern decrease the value"),
                    ("l / →", "move right one cell or channel; on adjustable setting outside Pattern increase the value"),
                    ("k / ↑", "move up one row; select previous item / row in other windows"),
                    ("j / ↓", "move down one row; select next item / row in other windows"),
                ],
            },
            Group {
                title: "Pattern window only (case-insensitive)",
                rows: vec![
                    ("1-7", "enter jianpu note on selected cell (current octave C D E F G A B)"),
                    ("8", "record loop range start: from current row, move to end row and press 9; Esc cancels"),
                    ("9", "record loop range end for Space playback (only loop range plays if present; loops when loop toggle is on)"),
                    ("0", "write OFF (rest / note off)"),
                    ("Enter", "open note / effect code panel: type codes like C-404445, G-403047; hint area shows all supported values for the cursor field (note/instrument/effect) in real time as code:description items separated by space+||+space without parentheses; move cursor left/right to edit a single position and hints follow cursor; Enter writes cell"),
                    ("\\", "toggle key audition (default on; note & setting keys preview audio)"),
                    ("Tab", "open search panel: case-insensitive keyword search across all channels; single-line results (field labels not repeated per row) with a field-name header row above results (channel/row/code/jianpu/engine/HW code); values ordered left-to-right and aligned with header labels; row numbers match Pattern grid (zero-based from 00); ←→ arrows scroll horizontally when content overflows; ↑↓ arrows select a result (single result auto-selected); Enter jumps to that channel and cell; Tab auditions only the selected result once (no looping / no engine cycling); Esc closes (spec also defines hold-Tab detail panel; conflict documented in HELP.md)"),
                    ("=", "increase BPM"),
                    ("-", "decrease BPM"),
                    ("u", "raise octave of current cell note"),
                    ("d", "lower octave of current cell note"),
                    ("Backspace", "delete current cell content, keep effect"),
                    ("Del", "delete all current cell content including effect"),
                    ("x", "delete current row, rows below shift up"),
                    ("o", "insert blank row below current cell, move cursor to it, rows below shift down"),
                    ("q", "switch to previous section"),
                    ("e", "switch to next section"),
                    ("[", "delete current section, later sections shift earlier"),
                    ("]", "insert section after current and switch, later sections shift later"),
                    ("Space", "play/stop from current cell; loop range only when recorded; loops recorded range when loop toggle is on"),
                    ("f", "audition selected cell output including effect"),
                    ("g", "audition current row all channel output including effect"),
                    ("s", "mute / unmute current cursor channel"),
                    ("z", "history rollback one step"),
                    ("t", "history restore forward one step"),
                    ("c", "copy current cell to application clipboard (cleared on exit)"),
                    ("v", "paste application clipboard into current cell"),
                    (",", "increase current section speed"),
                    (".", "decrease current section speed"),
                    ("b", "cycle current channel engine and audition the switched engine note"),
                ],
            },
        ]
    }
}

/// Shortcuts / functions that existed before this keymap migration and were
/// cancelled because they conflict with or are absent from the spec. Listed in
/// help documentation for the user to review and re-enable selectively.
pub fn canceled(lang: Lang) -> Vec<(&'static str, &'static str)> {
    if lang.is_zh() {
        vec![
            ("F1（旧）", "打开教程 → 已改为 F12 / ?；F1 现为新建项目"),
            ("Ctrl+N（旧）", "新增空 Pattern → 已取消（与新建项目 Ctrl+N 冲突）"),
            ("Ctrl+E（旧）", "新建空白工程 → 已改为 F6 / Ctrl+E 重命名项目"),
            ("Ctrl+D（旧）", "复制当前 Pattern → 已取消（与导出 Ctrl+D 冲突）"),
            ("Ctrl+W", "关闭项目 → 已取消（使用 F4 / Ctrl+Q）"),
            ("Ctrl+Z / Ctrl+Y", "撤回 / 重做 → 已取消，改用编曲窗口 z / t"),
            ("Ctrl+B", "章节管理器面板 → 已取消（章节按键改为 q/e/[/]/,/.）"),
            ("Ctrl+T", "内嵌快捷键分类面板 → 已取消，改用 Ctrl+F12 / Ctrl+? 搜索帮助"),
            ("Ctrl+C（保留）", "退出程序（规范未定义；为保留应急退出暂保留，待用户确认）"),
            ("Alt+S / Alt+R / Alt+A", "另存为 / 保存并重命名 / 另存副本 → 已取消"),
            ("Alt+J", "切换键盘音符 / 简谱模式 → 已取消（编曲固定 1-7 简谱输入）"),
            ("Alt+P", "按键发声开关 → 已改为编曲窗口 \\"),
            ("Alt+G / Alt+E", "全局引擎 / 通道引擎切换 → 已取消（可在歌曲与乐器面板调整）"),
            ("Alt+D", "通道静音 → 已改为编曲窗口 s"),
            ("Alt+T", "行速度覆盖循环 → 已取消（可在歌曲与乐器面板调整）"),
            ("Alt+1 … Alt+6", "快捷键分组面板 → 已取消"),
            ("Alt+8 / Alt+9", "章节行数减少 / 增加 → 已取消（可在歌曲与乐器面板调整）"),
            ("Alt+N / Alt+M / Alt+X", "新增 / 重命名 / 删除章节 → 已取消（使用 q/e/[/] 等）"),
            ("F3 … F8 / F11（旧）", "各格式单独导出 / 导出全部 → 已取消，统一为 F7 / Ctrl+D 导出面板"),
            ("F9（旧）", "语言切换 → 已改为 F11 / Ctrl+U"),
            ("F10（旧）", "示波器模式 → 已改为 F9 / Ctrl+K"),
            ("F12（旧）", "全屏示波器 → 已改为 F10 / Ctrl+P"),
            ("Tab（旧）", "循环切换面板焦点 → 已取消，改用 Ctrl+1 / Ctrl+2 / Ctrl+3"),
            ("Tab（编曲旧）", "切换焦点 / 搜索 / 按住详情存在规范冲突 → 当前实现为搜索面板，详见 HELP.md"),
            ("方向键 + PgUp/PgDn/Home/End", "旧翻页/首尾跳转快捷键 → 已取消（规范仅定义方向键与 h/j/k/l）"),
            ("zsxdcvgbhnjm / q2w3er5t6y7u", "键盘钢琴音符输入 → 已取消（改用 1-7 简谱输入与 Enter 代码面板）"),
            ("# / b", "简谱升降号前缀 → 已取消（可用 Enter 代码面板输入 C#4 等）"),
            ("Ctrl+X", "一键清除当前 Pattern → 已取消"),
            ("Ctrl+← / Ctrl+→", "切换 order 槽位 → 已取消（使用 q/e 切换章节）"),
            ("历史窗口 Enter 回滚", "已取消（保留 z / t 历史回滚/恢复；历史窗口仍可 Ctrl+3 聚焦与查看）"),
            ("Ctrl+Enter", "试听当前行 → 已改为 g；音符格试听 Enter 改为 f"),
            ("Alt+… 其他", "所有未列入新规范的 Alt 快捷键 → 已取消"),
        ]
    } else {
        vec![
            ("F1 (old)", "open tutorial -> moved to F12 / ?; F1 is now New Project"),
            ("Ctrl+N (old)", "new empty Pattern -> removed (conflicts with New Project Ctrl+N)"),
            ("Ctrl+E (old)", "new blank project -> now F6 / Ctrl+E renames project"),
            ("Ctrl+D (old)", "duplicate current Pattern -> removed (conflicts with Export Ctrl+D)"),
            ("Ctrl+W", "close project -> removed (use F4 / Ctrl+Q)"),
            ("Ctrl+Z / Ctrl+Y", "undo / redo -> removed; use Pattern z / t"),
            ("Ctrl+B", "section manager panel -> removed (section keys q/e/[/]/,/. now)"),
            ("Ctrl+T", "inline categorized shortcut panel -> removed; use Ctrl+F12 / Ctrl+? search help"),
            ("Ctrl+C (retained)", "quit (not in spec; retained as emergency quit pending user review)"),
            ("Alt+S / Alt+R / Alt+A", "save as / save+rename / save copy -> removed"),
            ("Alt+J", "keyboard piano / jianpu mode toggle -> removed (Pattern always 1-7 jianpu)"),
            ("Alt+P", "key audition toggle -> moved to Pattern \\"),
            ("Alt+G / Alt+E", "global / channel engine cycle -> removed (adjust in Song & Instrument panel)"),
            ("Alt+D", "channel mute -> moved to Pattern s"),
            ("Alt+T", "cycle row speed override -> removed (adjust in Song & Instrument panel)"),
            ("Alt+1 … Alt+6", "shortcut group panels -> removed"),
            ("Alt+8 / Alt+9", "section rows decrease / increase -> removed (adjust in Song & Instrument panel)"),
            ("Alt+N / Alt+M / Alt+X", "add / rename / delete section -> removed (use q/e/[/] etc.)"),
            ("F3 … F8 / F11 (old)", "per-format / all export -> removed; unified F7 / Ctrl+D export panel"),
            ("F9 (old)", "language toggle -> now F11 / Ctrl+U"),
            ("F10 (old)", "scope mode -> now F9 / Ctrl+K"),
            ("F12 (old)", "fullscreen scope -> now F10 / Ctrl+P"),
            ("Tab (old)", "cycle panel focus -> removed; use Ctrl+1 / Ctrl+2 / Ctrl+3"),
            ("Tab (Pattern old)", "spec conflict between hold-detail and search panels -> implemented as search panel, see HELP.md"),
            ("Arrows + PgUp/PgDn/Home/End", "old paging/jump shortcuts -> removed (spec defines arrows and h/j/k/l only)"),
            ("zsxdcvgbhnjm / q2w3er5t6y7u", "keyboard piano note input -> removed (use 1-7 jianpu and Enter code panel)"),
            ("# / b", "jianpu accidental prefixes -> removed (use Enter panel e.g. C#4)"),
            ("Ctrl+X", "clear current Pattern -> removed"),
            ("Ctrl+← / Ctrl+→", "switch order slot -> removed (use q/e section switching)"),
            ("History Enter rollback", "removed (Pattern z / t still rollback/redo; History can be focused/viewed with Ctrl+3)"),
            ("Ctrl+Enter", "audition row -> now g; cell audition Enter -> now f"),
            ("Alt+… others", "all Alt shortcuts not present in the new spec -> removed"),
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
