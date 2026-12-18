//! Categorized keyboard shortcut reference (bilingual, one canonical key per function).

use crate::i18n::Lang;

pub struct Group {
    pub title: &'static str,
    pub rows: Vec<(&'static str, &'static str)>,
}

/// Footer category tags: (opening shortcut, group index in groups(), short label).
pub fn tag_groups(lang: Lang) -> Vec<(String, usize, &'static str)> {
    let labels: [&'static str; 7] = if lang.is_zh() {
        ["文件", "编辑", "章节", "视图", "导出", "历史", "帮助"]
    } else {
        ["File", "Edit", "Sect", "View", "Export", "History", "Help"]
    };
    labels
        .iter()
        .enumerate()
        .map(|(i, label)| (format!("Alt+{}", i + 1), i + 1, *label))
        .collect()
}

pub fn groups(lang: Lang) -> Vec<Group> {
    if lang.is_zh() {
        vec![
            Group {
                title: "全局",
                rows: vec![
                    ("Space", "播放 / 停止（从当前 order 与光标行开始）"),
                    ("Tab", "切换面板焦点：编曲 → 歌曲与乐器 → 历史记录 → 编曲"),
                    ("l", "整曲循环 开 / 关"),
                    ("Alt+P", "按键发声 开 / 关（默认开启；开启后输入音符与调整设置即时试听）"),
                    ("Ctrl+Z", "撤回上一步编辑（与历史记录同步，无限步数）"),
                    ("Ctrl+Y", "重做下一步编辑（与历史记录同步）"),
                    ("Ctrl+C", "退出程序"),
                    ("Esc", "关闭弹窗 / 退出全屏 / 停止播放"),
                ],
            },
            Group {
                title: "文件与工程",
                rows: vec![
                    ("Ctrl+O", "打开 / 导入支持格式（JSON/MOD/XM/IT/WAV/MP3/VGM）"),
                    ("Ctrl+W", "关闭项目（回到新建空白工程）"),
                    ("Ctrl+S", "保存当前 JSON 工程（必要时弹出另存为）"),
                    ("Alt+S", "另存为（原文件保留，切换到新文件）"),
                    ("Alt+R", "保存并重命名（旧 JSON 删除并切换）"),
                    ("Alt+A", "另存并重命名副本（保留原文件与当前路径）"),
                    ("Enter", "路径对话框确认（Esc 取消 · Ctrl+U 清空）"),
                ],
            },
            Group {
                title: "编曲编辑（Pattern）",
                rows: vec![
                    ("方向键", "移动行 / 通道光标"),
                    ("PgUp/PgDn", "向上 / 向下翻 16 行"),
                    ("Home/End", "跳到首行 / 末行"),
                    ("zsxdcvgbhnjm", "键盘模式：当前八度 C..B"),
                    ("q2w3er5t6y7u", "键盘模式：高一个八度 C..B"),
                    ("1-7", "简谱模式：当前八度 C D E F G A B；先按 # / b 再按 1-7 可输入升 / 降号（如 #1、b7）"),
                    ("0", "写入 OFF（休止/断音）"),
                    ("Alt+J", "切换 键盘音符 ↔ 简谱 1-7 输入"),
                    ("f", "循环效果预设（0xy/4xy/1xx/2xx/Axy）"),
                    ("[", "上一个乐器"),
                    ("]", "下一个乐器"),
                    ("8", "降低输入八度（低八度）"),
                    ("9", "升高输入八度（高八度）"),
                    ("Enter", "试听当前选中格的输出音频"),
                    ("Ctrl+Enter", "试听当前整行全部通道的输出音频"),
                    ("Delete", "清除当前光标单元格"),
                    ("Alt+T", "循环切换当前行速度覆盖（跟随章节/全局 → 1..16 ticks/行 → 跟随）"),
                    ("Ctrl+X", "一键清除当前 Pattern 全部单元格"),
                    ("Ctrl+N", "新增空 Pattern"),
                    ("Ctrl+D", "复制当前 Pattern"),
                    ("Ctrl+←", "上一个 order 槽位"),
                    ("Ctrl+→", "下一个 order 槽位"),
                ],
            },
            Group {
                title: "章节与歌曲设置",
                rows: vec![
                    ("Ctrl+B", "打开章节面板（内部：↑↓ 选择 · Enter 跳转 · ←/→ 章节速度 · Alt+8/9 章节行数 · n 新增 · r 重命名 · d 删除 · Esc 关闭）"),
                    ("Alt+N", "在当前 order 新增编曲章节"),
                    ("Alt+M", "重命名当前 order 的章节"),
                    ("Alt+X", "删除当前 order 的章节"),
                    ("Alt+8", "减少当前章节行数（最短 1 行，最多 1024 行）"),
                    ("Alt+9", "增加当前章节行数（最多 1024 行；超过 64 行循环 Pattern）"),
                    ("Alt+G", "循环切换全局引擎（跟随乐器 / 18 种引擎）"),
                    ("Alt+E", "循环切换当前光标通道的引擎（跟随全局 / 乐器 / 18 种引擎）"),
                    ("Alt+D", "关闭 / 启用当前光标通道（关闭后不发声）"),
                    ("↑↓", "歌曲与乐器面板：选择设置项"),
                    ("←→", "调整 BPM/Speed/八度/乐器/引擎/ADSR/FM/OPL2（即时生效并试听）"),
                    ("Home/End", "歌曲与乐器面板：首项 / 末项"),
                ],
            },
            Group {
                title: "示波器与视图",
                rows: vec![
                    ("F10", "示波器模式：混合 / 全部通道 / 活动通道"),
                    ("F12", "全屏示波器（8 通道从上到下单独排列；Esc 退出）"),
                    ("F9", "中文 / English 切换"),
                ],
            },
            Group {
                title: "导出",
                rows: vec![
                    ("F3", "导出 WAV（16-bit 44.1kHz 立体声）"),
                    ("F4", "导出 8 通道 MOD（8CHN）"),
                    ("F5", "导出 FastTracker XM"),
                    ("F6", "导出 Impulse Tracker IT"),
                    ("F7", "导出 VGM 芯片音乐（内嵌工程数据）"),
                    ("F8", "导出 MP3（ffmpeg/lame）"),
                    ("F11", "导出全部格式到 export/<slug>.*"),
                ],
            },
            Group {
                title: "历史记录（Tab 聚焦后）",
                rows: vec![
                    ("↑↓", "选择历史步骤（当前步骤之后已执行的操作灰色显示）"),
                    ("PgUp/PgDn", "快速滚动历史记录"),
                    ("Home/End", "跳到最早 / 最新历史步骤"),
                    ("Enter", "回溯到选中的历史步骤（类似撤回；后续记录保留并灰色显示，可再次选择回溯）"),
                ],
            },
            Group {
                title: "教程与帮助",
                rows: vec![
                    ("F1", "打开 / 关闭内置详细教程（12 页）"),
                    ("Alt+1", "打开「文件」快捷键标签小窗"),
                    ("Alt+2", "打开「编辑」快捷键标签小窗"),
                    ("Alt+3", "打开「章节/设置」快捷键标签小窗"),
                    ("Alt+4", "打开「视图」快捷键标签小窗"),
                    ("Alt+5", "打开「导出」快捷键标签小窗"),
                    ("Alt+6", "打开「历史」快捷键标签小窗"),
                    ("Alt+7", "打开「帮助」快捷键标签小窗"),

                    ("Ctrl+T", "打开 / 关闭快捷键分类弹窗（列出全部快捷键与功能说明）"),
                    ("←/→", "教程：翻页"),
                    ("1-9", "教程：直接跳页"),
                    ("↑/↓", "教程 / 快捷键弹窗：逐行滚动"),
                    ("PgUp/PgDn", "教程 / 快捷键弹窗：快速滚动"),
                    ("Home/End", "教程 / 快捷键弹窗：顶部 / 底部"),
                ],
            },
        ]
    } else {
        vec![
            Group {
                title: "Global",
                rows: vec![
                    ("Space", "play / stop from current order and cursor row"),
                    ("Tab", "cycle panel focus: Pattern -> Song & Instrument -> History -> Pattern"),
                    ("l", "toggle whole-song loop"),
                    ("Alt+P", "key audition on / off (default on; note & setting keys play audio when on)"),
                    ("Ctrl+Z", "undo last edit (synced with History, unlimited steps)"),
                    ("Ctrl+Y", "redo next step (synced with History)"),
                    ("Ctrl+C", "quit"),
                    ("Esc", "close popup / exit fullscreen / stop playback"),
                ],
            },
            Group {
                title: "File & Project",
                rows: vec![
                    ("Ctrl+O", "open / import (JSON/MOD/XM/IT/WAV/MP3/VGM)"),
                    ("Ctrl+W", "close project (back to new empty project)"),
                    ("Ctrl+S", "save current JSON project (prompts Save As if needed)"),
                    ("Alt+S", "save as (keep original, switch to new file)"),
                    ("Alt+R", "save + rename (delete old JSON and switch)"),
                    ("Alt+A", "save as + rename copy (keep original & current path)"),
                    ("Enter", "path dialog confirm (Esc cancel · Ctrl+U clear)"),
                ],
            },
            Group {
                title: "Pattern Editing",
                rows: vec![
                    ("Arrows", "move row / channel cursor"),
                    ("PgUp/PgDn", "jump 16 rows up / down"),
                    ("Home/End", "first / last row"),
                    ("zsxdcvgbhnjm", "piano mode: C..B in current octave"),
                    ("q2w3er5t6y7u", "piano mode: C..B one octave higher"),
                    ("1-7", "jianpu mode: C D E F G A B in current octave; prefix # / b then 1-7 for sharp/flat (e.g. #1, b7)"),
                    ("0", "write OFF (note off/release)"),
                    ("Alt+J", "toggle piano keys <-> jianpu 1-7"),
                    ("f", "cycle effect presets (0xy/4xy/1xx/2xx/Axy)"),
                    ("[", "previous instrument"),
                    ("]", "next instrument"),
                    ("8", "octave down (lower octave)"),
                    ("9", "octave up (higher octave)"),
                    ("Enter", "audition audio of the selected cell"),
                    ("Ctrl+Enter", "audition output of every channel in current row"),
                    ("Delete", "clear current cursor cell"),
                    ("Alt+T", "cycle current row speed override (follow section/global -> 1..16 ticks/row)"),
                    ("Ctrl+X", "one-key clear current Pattern"),
                    ("Ctrl+N", "new empty pattern"),
                    ("Ctrl+D", "duplicate current pattern"),
                    ("Ctrl+←", "previous order slot"),
                    ("Ctrl+→", "next order slot"),
                ],
            },
            Group {
                title: "Sections & Song Settings",
                rows: vec![
                    ("Ctrl+B", "section manager (↑↓ select · Enter jump · ←/→ section speed · Alt+8/9 section rows · n add · r rename · d delete · Esc close)"),
                    ("Alt+N", "add section at current order"),
                    ("Alt+M", "rename current order's section"),
                    ("Alt+X", "delete current order's section"),
                    ("Alt+8", "decrease current section rows (min 1, max 1024)"),
                    ("Alt+9", "increase current section rows (max 1024; >64 loops pattern)"),
                    ("Alt+G", "cycle global engine (follow instruments / 18 engines)"),
                    ("Alt+E", "cycle current cursor channel's engine (follow global/instrument / 18 engines)"),
                    ("Alt+D", "mute / unmute current cursor channel (silent when muted)"),
                    ("↑↓", "Song & Instrument panel: select setting"),
                    ("←→", "adjust BPM/Speed/octave/inst/synth/ADSR/FM/OPL2 (live + preview)"),
                    ("Home/End", "Song & Instrument panel: first / last setting"),
                ],
            },
            Group {
                title: "Scope & View",
                rows: vec![
                    ("F10", "scope mode: Mix / All channels / Active channels"),
                    ("F12", "fullscreen scopes (all 8 channels top-to-bottom; Esc exits)"),
                    ("F9", "Chinese / English toggle"),
                ],
            },
            Group {
                title: "Export",
                rows: vec![
                    ("F3", "export WAV (16-bit 44.1kHz stereo)"),
                    ("F4", "export 8-channel MOD (8CHN)"),
                    ("F5", "export FastTracker XM"),
                    ("F6", "export Impulse Tracker IT"),
                    ("F7", "export VGM chip music (embedded project data)"),
                    ("F8", "export MP3 (ffmpeg/lame)"),
                    ("F11", "export every format to export/<slug>.*"),
                ],
            },
            Group {
                title: "History (after Tab focus)",
                rows: vec![
                    ("↑↓", "select history step (executed steps after current are shown grayed)"),
                    ("PgUp/PgDn", "fast scroll history"),
                    ("Home/End", "jump to oldest / newest step"),
                    ("Enter", "roll back to selected step (later records stay grayed and selectable)"),
                ],
            },
            Group {
                title: "Tutorial & Help",
                rows: vec![
                    ("F1", "open / close built-in detailed tutorial (12 pages)"),
                    ("Alt+1", "open File shortcut tag popup"),
                    ("Alt+2", "open Edit shortcut tag popup"),
                    ("Alt+3", "open Sections/Settings shortcut tag popup"),
                    ("Alt+4", "open View shortcut tag popup"),
                    ("Alt+5", "open Export shortcut tag popup"),
                    ("Alt+6", "open History shortcut tag popup"),
                    ("Alt+7", "open Help shortcut tag popup"),

                    ("Ctrl+T", "open / close categorized shortcut popup (all keys + descriptions)"),
                    ("←/→", "tutorial: page turn"),
                    ("1-9", "tutorial: direct page jump"),
                    ("↑/↓", "tutorial / shortcut popup: scroll by line"),
                    ("PgUp/PgDn", "tutorial / shortcut popup: fast scroll"),
                    ("Home/End", "tutorial / shortcut popup: top / bottom"),
                ],
            },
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
            assert!(g.len() >= 6);
            assert!(g.iter().all(|group| !group.title.is_empty() && !group.rows.is_empty()));
        }
    }

    #[test]
    fn tag_groups_cover_non_global_groups() {
        for lang in [Lang::Zh, Lang::En] {
            let groups = groups(lang);
            assert_eq!(groups.len(), 8, "expected Global + 7 tag groups");
            let tags = tag_groups(lang);
            assert_eq!(tags.len(), 7);
            for (i, (key, group_idx, label)) in tags.iter().enumerate() {
                assert_eq!(key, &format!("Alt+{}", i + 1));
                assert_eq!(*group_idx, i + 1);
                assert!(!label.is_empty());
                assert!(*group_idx < groups.len());
            }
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
    fn shortcut_reference_has_one_canonical_key_per_function() {
        for lang in [Lang::Zh, Lang::En] {
            for group in groups(lang) {
                for (key, desc) in &group.rows {
                    assert!(!key.is_empty(), "empty key in {}", group.title);
                    assert!(
                        !key.contains(" / ") && !key.contains(" or "),
                        "alternate keys should be removed: {key} -> {desc}"
                    );
                    assert!(!key.contains("Ctrl+Shift"), "shift aliases removed: {key}");
                    assert!(!key.contains("Alt+K") && !key.contains("Ctrl+Q"), "alias removed: {key}");
                }
            }
        }
    }
}
