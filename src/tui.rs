//! rtop-style monochrome terminal UI: tracker editor, per-channel scopes,
//! song/instrument panel, bilingual Chinese/English, export hotkeys.

use crate::audio::AudioHandle;
use crate::export::{save_project, write_it, write_mod, write_mp3, write_wav, write_xm};
use crate::i18n::Lang;
use crate::import::{import_file, supported_formats_hint, FileFormat};
use crate::song::{Cell, CellNote, Effect, Instrument, Section, Song, SynthType, CHANNELS, MAX_SECTION_ROWS, ROWS};
use crate::synth::{midi_to_freq, PlayInfo};
use crate::shortcuts;
use crate::theme::Theme;
use crate::tutorial;
use crate::vgm::write_vgm;
use crossterm::event::{
    self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, KeyboardEnhancementFlags,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{Canvas, Line as CanvasLine};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};
use ratatui::Frame;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Copy)]
struct ChannelCols {
    compact: bool,
    prefix_w: usize,
    sep_w: usize,
    sep_text: &'static str,
    cell_w: usize,
    vis_ch: usize,
}

const CONTROL_COUNT: usize = 36;
const FM_RATIOS: [f32; 8] = [0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0];
const OPL_WAVE_NAMES: [(&str, &str); 4] = [
    ("Sine", "正弦"),
    ("Half-sine", "半波正弦"),
    ("Abs-sine", "整流正弦"),
    ("Pulse-sine", "脉冲正弦"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    Pattern,
    Control,
    History,
}

#[derive(Clone)]
struct HistoryEntry {
    label_en: String,
    label_zh: String,
    song: Song,
    dirty: bool,
}

impl HistoryEntry {
    fn label(&self, lang: Lang) -> &str {
        if lang.is_zh() { &self.label_zh } else { &self.label_en }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScopeMode {
    Mix,
    All,
    Active,
}

impl ScopeMode {
    fn next(self) -> Self {
        match self {
            ScopeMode::Mix => ScopeMode::All,
            ScopeMode::All => ScopeMode::Active,
            ScopeMode::Active => ScopeMode::Mix,
        }
    }
    fn label(self, lang: Lang) -> &'static str {
        match self {
            ScopeMode::Mix => lang.pick("MIX", "混合"),
            ScopeMode::All => lang.pick("ALL CH", "全部通道"),
            ScopeMode::Active => lang.pick("ACTIVE", "活动通道"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PromptKind {
    Open,
    SaveAs,
    SaveRename,
    SaveAsRename,
}

struct FilePrompt {
    kind: PromptKind,
    input: Vec<char>,
    cursor: usize,
    error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InputMode {
    Piano,
    Jianpu,
}

impl InputMode {
    fn toggle(self) -> Self {
        match self {
            InputMode::Piano => InputMode::Jianpu,
            InputMode::Jianpu => InputMode::Piano,
        }
    }
    fn label(self, lang: Lang) -> &'static str {
        match self {
            InputMode::Piano => lang.pick("piano keys", "键盘音符"),
            InputMode::Jianpu => lang.pick("jianpu 1-7", "简谱 1-7"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SectionPromptKind {
    Add,
    Rename,
}

struct SectionPrompt {
    kind: SectionPromptKind,
    target: Option<usize>,
    input: Vec<char>,
    cursor: usize,
    error: Option<String>,
}

struct App {
    song: Song,
    cursor_row: usize,
    cursor_ch: usize,
    order_slot: usize,
    current_inst: usize,
    octave: u8,
    focus: Focus,
    control_row: usize,
    show_help: bool,
    tutorial_page: usize,
    tutorial_scroll: usize,
    scope_fullscreen: bool,
    lang: Lang,
    initial_lang: Lang,
    key_audition: bool,
    theme: Theme,
    scope_mode: ScopeMode,
    message: String,
    message_is_error: bool,
    audio: AudioHandle,
    scope_mix: Vec<f32>,
    scope_channels: [Vec<f32>; CHANNELS],
    active_channels: [bool; CHANNELS],
    last_info: PlayInfo,
    audio_status: String,
    pattern_scroll: usize,
    channel_scroll: usize,
    control_scroll: usize,
    current_path: Option<PathBuf>,
    file_format: Option<FileFormat>,
    file_size: u64,
    dirty: bool,
    file_prompt: Option<FilePrompt>,
    input_mode: InputMode,
    jianpu_accidental: i8,
    follow_playhead: bool,
    show_sections: bool,
    section_selected: usize,
    section_scroll: usize,
    section_prompt: Option<SectionPrompt>,
    history: Vec<HistoryEntry>,
    history_pos: usize,
    history_selected: usize,
    history_scroll: usize,
    baseline: Song,
    show_shortcuts: bool,
    shortcuts_group: Option<usize>,
    shortcuts_scroll: usize,
}

impl App {
    fn new(song: Song, no_audio: bool, lang: Lang) -> Self {
        let mut song = song;
        song.clamp();
        let baseline = song_without_samples(&song);
        let initial_history = HistoryEntry {
            label_en: "Initial state".into(),
            label_zh: "初始状态".into(),
            song: baseline.clone(),
            dirty: false,
        };
        let audio = AudioHandle::start(song.clone(), no_audio);
        let mut app = App {
            song,
            cursor_row: 0,
            cursor_ch: 0,
            order_slot: 0,
            current_inst: 0,
            octave: 4,
            focus: Focus::Pattern,
            control_row: 0,
            show_help: false,
            tutorial_page: 0,
            tutorial_scroll: 0,
            scope_fullscreen: false,
            lang,
            initial_lang: lang,
            key_audition: crate::i18n::load_key_audition(),
            theme: Theme::auto(),
            scope_mode: ScopeMode::All,
            message: String::new(),
            message_is_error: false,
            audio,
            scope_mix: Vec::new(),
            scope_channels: std::array::from_fn(|_| Vec::new()),
            active_channels: [false; CHANNELS],
            last_info: PlayInfo::default(),
            audio_status: String::new(),
            pattern_scroll: 0,
            channel_scroll: 0,
            control_scroll: 0,
            current_path: None,
            file_format: None,
            file_size: 0,
            dirty: false,
            file_prompt: None,
            input_mode: InputMode::Piano,
            jianpu_accidental: 0,
            follow_playhead: true,
            show_sections: false,
            section_selected: 0,
            section_scroll: 0,
            section_prompt: None,
            history: vec![initial_history],
            history_pos: 0,
            history_selected: 0,
            history_scroll: 0,
            baseline,
            show_shortcuts: false,
            shortcuts_group: None,
            shortcuts_scroll: 0,
        };
        app.refresh_shared();
        let status = app.audio_status.clone();
        app.set_msg_bi(
            format!("Ready · {status}"),
            format!("就绪 · {status}"),
        );
        app
    }

    fn tr(&self, en: &'static str, zh: &'static str) -> &'static str {
        self.lang.pick(en, zh)
    }

    fn refresh_shared(&mut self) {
        self.audio
            .scopes(&mut self.scope_mix, &mut self.scope_channels, &mut self.active_channels);
        self.last_info = self.audio.info();
        self.audio_status = self.audio.audio_status();
        self.file_size = self
            .current_path
            .as_ref()
            .and_then(|p| fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0);
        if self.last_info.playing {
            let op = self.last_info.order_pos;
            if op < self.song.order.len() {
                self.order_slot = op;
            }
            if self.follow_playhead {
                let row = self.last_info.row;
                if row < ROWS {
                    self.cursor_row = row;
                }
            }
        }
    }

    fn set_msg(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
        self.message_is_error = false;
    }

    fn set_err(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
        self.message_is_error = true;
    }

    fn set_msg_bi(&mut self, en: String, zh: String) {
        let msg = if self.lang.is_zh() { zh } else { en };
        self.set_msg(msg);
    }

    fn set_err_bi(&mut self, en: String, zh: String) {
        let msg = if self.lang.is_zh() { zh } else { en };
        self.set_err(msg);
    }

    fn sync_song(&mut self) {
        self.song.clamp();
        if self.order_slot >= self.song.order.len() {
            self.order_slot = self.song.order.len().saturating_sub(1);
        }
        if self.current_inst >= self.song.instruments.len() {
            self.current_inst = 0;
        }
        self.audio.update_song(&self.song);
        self.dirty = true;
    }

    fn channel_columns(&mut self, inner_width: usize) -> ChannelCols {
        let full_cell = 10usize;
        let compact_cell = 10usize;
        let full_sep = 3usize;
        let compact_sep = 1usize;
        let full_prefix = 8usize;
        let compact_prefix = 6usize;
        let full_need = full_prefix + CHANNELS * full_cell + (CHANNELS - 1) * full_sep;
        let compact_need = compact_prefix + CHANNELS * compact_cell + (CHANNELS - 1) * compact_sep;
        let (compact, prefix_w, sep_w, base_cell, vis_ch) = if inner_width >= full_need {
            (false, full_prefix, full_sep, full_cell, CHANNELS)
        } else if inner_width >= compact_need {
            (true, compact_prefix, compact_sep, compact_cell, CHANNELS)
        } else {
            let max_ch = ((inner_width.saturating_sub(compact_prefix) + compact_sep)
                / (compact_cell + compact_sep))
                .clamp(1, CHANNELS);
            (true, compact_prefix, compact_sep, compact_cell, max_ch)
        };
        let used = prefix_w + vis_ch * base_cell + vis_ch.saturating_sub(1) * sep_w;
        let extra = inner_width.saturating_sub(used);
        let cell_w = base_cell + if vis_ch > 0 { extra / vis_ch } else { 0 };
        if self.cursor_ch < self.channel_scroll {
            self.channel_scroll = self.cursor_ch;
        } else if self.cursor_ch >= self.channel_scroll + vis_ch {
            self.channel_scroll = self.cursor_ch + 1 - vis_ch;
        }
        if self.channel_scroll + vis_ch > CHANNELS {
            self.channel_scroll = CHANNELS.saturating_sub(vis_ch);
        }
        ChannelCols {
            compact,
            prefix_w,
            sep_w,
            sep_text: if compact { "│" } else { " │ " },
            cell_w,
            vis_ch,
        }
    }

    fn pattern_index(&self) -> usize {
        self.song
            .order
            .get(self.order_slot)
            .copied()
            .unwrap_or(0)
            .min(self.song.patterns.len().saturating_sub(1))
    }

    fn change_instrument(&mut self, dir: i32) {
        let n = self.song.instruments.len();
        if n == 0 {
            return;
        }
        let cur = self.current_inst.min(n - 1) as i32;
        self.current_inst = (cur + dir).rem_euclid(n as i32) as usize;
        let name = self.song.instruments[self.current_inst].name.clone();
        self.set_msg_bi(
            format!("Instrument {}/{}: {name}", self.current_inst + 1, n),
            format!("乐器 {}/{}：{name}", self.current_inst + 1, n),
        );
        let pitch = self.preview_pitch();
        self.preview_note(pitch);
    }


    fn preview_pitch(&self) -> u8 {
        let pat = self.pattern_index();
        if let Some(cell) = self
            .song
            .patterns
            .get(pat)
            .and_then(|p| p.rows.get(self.cursor_row))
            .and_then(|r| r.get(self.cursor_ch))
        {
            if let CellNote::Note(m) = cell.note {
                return m;
            }
        }
        (12 * (self.octave as i32 + 1)).clamp(0, 127) as u8
    }

    fn preview_note_on_channel(&self, midi: u8, ch: usize) {
        if !self.key_audition
            || self.song.instruments.is_empty()
            || self.song.channel_is_muted(ch)
        {
            return;
        }
        let idx = self.current_inst.min(self.song.instruments.len() - 1);
        if let Some(mut inst) = self.song.instruments.get(idx).cloned() {
            self.song.apply_engine_override(ch, &mut inst);
            self.audio.preview_note(midi, inst, ch);
        }
    }

    fn preview_note(&self, midi: u8) {
        self.preview_note_on_channel(midi, self.cursor_ch);
    }


    fn snapshot_song(&self) -> Song {
        song_without_samples(&self.song)
    }

    fn channel_modified(&self, ch: usize) -> bool {
        let pat_idx = self.pattern_index();
        self.song.channel_modified_vs(&self.baseline, pat_idx, ch)
    }

    fn record_history(&mut self, label_en: impl Into<String>, label_zh: impl Into<String>) {
        let entry = HistoryEntry {
            label_en: label_en.into(),
            label_zh: label_zh.into(),
            song: self.snapshot_song(),
            dirty: self.dirty,
        };
        let insert_at = (self.history_pos + 1).min(self.history.len());
        self.history.insert(insert_at, entry);
        self.history_pos = insert_at;
        self.history_selected = insert_at;
    }

    fn reset_history(&mut self) {
        self.history.clear();
        self.history.push(HistoryEntry {
            label_en: "Initial state".into(),
            label_zh: "初始状态".into(),
            song: self.snapshot_song(),
            dirty: false,
        });
        self.history_pos = 0;
        self.history_selected = 0;
        self.history_scroll = 0;
    }

    fn mark_saved_history(&mut self) {
        if let Some(entry) = self.history.get_mut(self.history_pos) {
            entry.dirty = false;
            entry.song = song_without_samples(&self.song);
        }
    }

    fn apply_history_entry(&mut self, idx: usize) {
        let Some(entry) = self.history.get(idx).cloned() else {
            return;
        };
        let _ = self.swap_song_with_snapshot(entry.song);
        self.dirty = entry.dirty;
        self.history_pos = idx;
        self.history_selected = idx;
    }

    fn apply_selected_history(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let idx = self.history_selected.min(self.history.len() - 1);
        self.apply_history_entry(idx);
        let label = self
            .history
            .get(idx)
            .map(|e| e.label(self.lang).to_string())
            .unwrap_or_default();
        let step = idx + 1;
        self.set_msg_bi(
            format!("History restored #{step}: {label}"),
            format!("已回溯到历史 #{step}：{label}"),
        );
    }

    fn swap_song_with_snapshot(&mut self, mut snap: Song) -> (Song, bool) {
        let current_dirty = self.dirty;
        let mut old = std::mem::replace(&mut self.song, Song::new());
        let mut samples: Vec<Option<Vec<f32>>> = old
            .instruments
            .iter_mut()
            .map(|inst| Some(std::mem::take(&mut inst.sample)))
            .collect();
        for (i, inst) in snap.instruments.iter_mut().enumerate() {
            if inst.sample.is_empty() {
                if let Some(slot) = samples.get_mut(i) {
                    if let Some(sample) = slot.take() {
                        inst.sample = sample;
                    }
                }
            }
        }
        self.song = snap;
        self.song.clamp();
        if self.order_slot >= self.song.order.len() {
            self.order_slot = self.song.order.len().saturating_sub(1);
        }
        self.current_inst = self.current_inst.min(self.song.instruments.len().saturating_sub(1));
        self.audio.update_song(&self.song);
        (old, current_dirty)
    }

    fn undo(&mut self) {
        if self.history_pos == 0 {
            self.set_msg_bi("Nothing to undo".into(), "没有可撤回的操作".into());
            return;
        }
        let new_pos = self.history_pos - 1;
        self.apply_history_entry(new_pos);
        let left = self.history_pos;
        let label = self.history[self.history_pos].label(self.lang).to_string();
        self.set_msg_bi(
            format!("Undo ({left} steps left): {label}"),
            format!("已撤回（剩余 {left} 步）：{label}"),
        );
    }

    fn redo(&mut self) {
        if self.history_pos + 1 >= self.history.len() {
            self.set_msg_bi("Nothing to redo".into(), "没有可重做的操作".into());
            return;
        }
        let new_pos = self.history_pos + 1;
        self.apply_history_entry(new_pos);
        let left = self.history.len().saturating_sub(1 + self.history_pos);
        let label = self.history[self.history_pos].label(self.lang).to_string();
        self.set_msg_bi(
            format!("Redo ({left} steps left): {label}"),
            format!("已重做（剩余 {left} 步）：{label}"),
        );
    }

    fn clear_current_pattern(&mut self) {
        let pat = self.pattern_index();
        let mut cleared = 0usize;
        if let Some(p) = self.song.patterns.get_mut(pat) {
            for row in &mut p.rows {
                for cell in row {
                    if *cell != Cell::default() {
                        cleared += 1;
                    }
                    cell.clear();
                }
            }
        }
        self.sync_song();
        self.record_history(
            format!("Clear pattern {} ({cleared} cells)", pat + 1),
            format!("清空 Pattern {}（{cleared} 个单元格）", pat + 1),
        );
        self.set_msg_bi(
            format!("Cleared pattern {} ({cleared} cells)", pat + 1),
            format!("已清除 Pattern {}（{cleared} 个单元格）", pat + 1),
        );
    }

    fn toggle_input_mode(&mut self) {
        self.input_mode = self.input_mode.toggle();
        self.jianpu_accidental = 0;
        let name = self.input_mode.label(self.lang).to_string();
        self.set_msg_bi(
            format!("Note input: {name}"),
            format!("音符输入模式：{name}"),
        );
    }

    fn open_sections(&mut self) {
        self.show_sections = !self.show_sections;
        if self.show_sections {
            self.show_help = false;
            self.section_selected = self
                .song
                .sections
                .iter()
                .position(|s| s.order == self.order_slot)
                .unwrap_or(0);
            self.section_scroll = 0;
        }
    }

    fn open_section_prompt(&mut self, kind: SectionPromptKind, target: Option<usize>) {
        let text = match (kind, target) {
            (SectionPromptKind::Rename, Some(idx)) => {
                self.song.sections.get(idx).map(|s| s.name.clone()).unwrap_or_default()
            }
            _ => String::new(),
        };
        self.show_help = false;
        self.section_prompt = Some(SectionPrompt {
            kind,
            target,
            cursor: text.chars().count(),
            input: text.chars().collect(),
            error: None,
        });
    }

    fn section_at_current_order(&self) -> Option<usize> {
        self.song.sections.iter().position(|s| s.order == self.order_slot)
    }

    fn delete_section(&mut self, idx: usize) {
        if idx < self.song.sections.len() {
            let sec = self.song.sections.remove(idx);
            if self.section_selected >= self.song.sections.len() {
                self.section_selected = self.song.sections.len().saturating_sub(1);
            }
            self.sync_song();
            self.record_history(
                format!("Delete section '{}'", sec.name),
                format!("删除章节 '{}'", sec.name),
            );
            self.set_msg_bi(
                format!("Deleted section: {}", sec.name),
                format!("已删除章节：{}", sec.name),
            );
        }
    }

    fn section_prompt_confirm(&mut self, prompt: &SectionPrompt) -> Result<(), String> {
        let raw: String = prompt.input.iter().collect();
        let name = raw.trim().to_string();
        match prompt.kind {
            SectionPromptKind::Add => {
                let final_name = if name.is_empty() {
                    let n = self.song.sections.len() + 1;
                    format!("{n} · {}", self.tr("Section", "章节"))
                } else {
                    name
                };
                let order = self.order_slot;
                self.song.sections.push(Section { name: final_name.clone(), order, speed: None, rows: ROWS as u16 });
                self.sync_song();
                self.record_history(
                    format!("Add section '{}' at order {}", final_name, order + 1),
                    format!("在顺序 {} 新增章节 '{}'", order + 1, final_name),
                );
                self.section_selected = self
                    .song
                    .sections
                    .iter()
                    .position(|s| s.name == final_name && s.order == order)
                    .unwrap_or(0);
                self.set_msg_bi(
                    format!("Added section '{}' at order {}", final_name, order + 1),
                    format!("已在顺序 {} 新增章节 '{}'", order + 1, final_name),
                );
            }
            SectionPromptKind::Rename => {
                if name.is_empty() {
                    return Err(self.tr("Section name is empty", "章节名称不能为空").to_string());
                }
                if let Some(idx) = prompt.target {
                    if let Some(sec) = self.song.sections.get_mut(idx) {
                        let old = sec.name.clone();
                        sec.name = name.clone();
                        self.sync_song();
                        self.record_history(
                            format!("Rename section '{}' → '{}'", old, name),
                            format!("重命名章节 '{}' → '{}'", old, name),
                        );
                        self.set_msg_bi(
                            format!("Renamed section '{}' → '{}'", old, name),
                            format!("章节已重命名 '{}' → '{}'", old, name),
                        );
                        return Ok(());
                    }
                }
                return Err(self.tr("Section not found", "未找到章节").to_string());
            }
        }
        Ok(())
    }

    fn handle_section_prompt_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) {
            return false;
        }
        let Some(mut prompt) = self.section_prompt.take() else { return true; };
        match key.code {
            KeyCode::Esc => {
                self.set_msg_bi("Cancelled".into(), "已取消".into());
            }
            KeyCode::Enter => match self.section_prompt_confirm(&prompt) {
                Ok(()) => {}
                Err(e) => {
                    prompt.error = Some(e);
                    self.section_prompt = Some(prompt);
                }
            },
            KeyCode::Backspace => {
                if prompt.cursor > 0 {
                    prompt.cursor -= 1;
                    prompt.input.remove(prompt.cursor);
                    prompt.error = None;
                }
                self.section_prompt = Some(prompt);
            }
            KeyCode::Delete => {
                if prompt.cursor < prompt.input.len() {
                    prompt.input.remove(prompt.cursor);
                    prompt.error = None;
                }
                self.section_prompt = Some(prompt);
            }
            KeyCode::Left => {
                prompt.cursor = prompt.cursor.saturating_sub(1);
                self.section_prompt = Some(prompt);
            }
            KeyCode::Right => {
                if prompt.cursor < prompt.input.len() {
                    prompt.cursor += 1;
                }
                self.section_prompt = Some(prompt);
            }
            KeyCode::Home => {
                prompt.cursor = 0;
                self.section_prompt = Some(prompt);
            }
            KeyCode::End => {
                prompt.cursor = prompt.input.len();
                self.section_prompt = Some(prompt);
            }
            KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
                prompt.input.clear();
                prompt.cursor = 0;
                prompt.error = None;
                self.section_prompt = Some(prompt);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                prompt.input.insert(prompt.cursor, c);
                prompt.cursor += 1;
                prompt.error = None;
                self.section_prompt = Some(prompt);
            }
            _ => {
                self.section_prompt = Some(prompt);
            }
        }
        true
    }

    fn handle_sections_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) {
            return false;
        }
        if alt {
            let count = self.song.sections.len();
            if count > 0 && self.section_selected < count {
                match key.code {
                    KeyCode::Char('8') => {
                        self.adjust_section_rows(self.section_selected, -1);
                    }
                    KeyCode::Char('9') => {
                        self.adjust_section_rows(self.section_selected, 1);
                    }
                    _ => {}
                }
            }
            return true;
        }
        let count = self.song.sections.len();
        match key.code {
            KeyCode::Esc => self.show_sections = false,
            KeyCode::Up => {
                if count > 0 {
                    self.section_selected = if self.section_selected == 0 { count - 1 } else { self.section_selected - 1 };
                }
            }
            KeyCode::Down => {
                if count > 0 {
                    self.section_selected = (self.section_selected + 1) % count;
                }
            }
            KeyCode::Home => self.section_selected = 0,
            KeyCode::End => self.section_selected = count.saturating_sub(1),
            KeyCode::Left | KeyCode::Right => {
                if count > 0 && self.section_selected < count {
                    let step = if matches!(key.code, KeyCode::Left) { -1 } else { 1 };
                    if let Some((name, next, global)) =
                        self.set_section_speed_override(self.section_selected, step)
                    {
                        self.sync_song();
                        let (en, zh) = self.section_speed_msg(&name, next, global);
                        self.record_history(en.clone(), zh.clone());
                        self.set_msg_bi(en, zh);
                    }
                }
            }
            KeyCode::Enter => {
                if let Some(sec) = self.song.sections.get(self.section_selected) {
                    self.order_slot = sec.order.min(self.song.order.len().saturating_sub(1));
                    let name = sec.name.clone();
                    let order = self.order_slot + 1;
                    self.show_sections = false;
                    self.set_msg_bi(
                        format!("Jumped to section '{}' (order {})", name, order),
                        format!("跳转到章节 '{}'（顺序 {}）", name, order),
                    );
                }
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                self.open_section_prompt(SectionPromptKind::Add, None);
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                if let Some(sec) = self.song.sections.get(self.section_selected) {
                    let idx = self.section_selected;
                    let _ = sec;
                    self.open_section_prompt(SectionPromptKind::Rename, Some(idx));
                } else {
                    self.set_err_bi("No section to rename".into(), "没有可重命名的章节".into());
                }
            }
            KeyCode::Char('d') | KeyCode::Char('D') => {
                if count > 0 {
                    self.delete_section(self.section_selected);
                }
            }
            _ => {}
        }
        true
    }

    fn draw_sections(&mut self, frame: &mut Frame, area: Rect) {
        let theme = self.theme;
        let count = self.song.sections.len();
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(
                format!(" {} · {} ", self.tr("SECTIONS", "编曲章节"), count),
                theme.title_style(),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let nav_h = 1u16.min(inner.height);
        let list_h = inner.height.saturating_sub(nav_h);
        let list_area = Rect::new(inner.x, inner.y, inner.width, list_h);
        if count == 0 {
            frame.render_widget(
                Paragraph::new(self.tr(
                    " No sections yet. Press n to add one at the current order.",
                    " 暂无章节。按 n 在当前顺序新增章节。",
                ))
                .style(theme.muted_style())
                .wrap(Wrap { trim: false }),
                list_area,
            );
        } else {
            let visible = list_area.height.max(1) as usize;
            if self.section_selected < self.section_scroll {
                self.section_scroll = self.section_selected;
            } else if self.section_selected >= self.section_scroll + visible {
                self.section_scroll = self.section_selected + 1 - visible;
            }
            let max_scroll = count.saturating_sub(visible);
            self.section_scroll = self.section_scroll.min(max_scroll);
            let mut lines: Vec<Line> = Vec::new();
            for v in 0..visible {
                let idx = self.section_scroll + v;
                if idx >= count {
                    break;
                }
                let sec = &self.song.sections[idx];
                let selected = idx == self.section_selected;
                let current = sec.order == self.order_slot;
                let speed_text = match sec.speed {
                    Some(sp) => format!("{} {}", self.tr("SPEED", "速度"), sp),
                    None => format!("{} {}", self.tr("SPEED", "速度"), self.tr("default", "默认")),
                };
                let rows_text = format!(
                    "{} {}/{}",
                    self.tr("ROWS", "行数"),
                    sec.rows.clamp(1, MAX_SECTION_ROWS as u16),
                    MAX_SECTION_ROWS
                );
                let text = format!(
                    " {:<2}  {} {:02} · Pattern {:02} · {} · {} · {}{}",
                    idx + 1,
                    self.tr("ORDER", "顺序"),
                    sec.order + 1,
                    self.song.order.get(sec.order).copied().unwrap_or(0) + 1,
                    sec.name,
                    speed_text,
                    rows_text,
                    if current { self.tr("  [current]", "  [当前]") } else { "" }
                );
                let style = if selected { theme.selected_bold_style() } else if current { theme.accent_style() } else { theme.text_style() };
                lines.push(Line::from(Span::styled(text, style)));
            }
            frame.render_widget(Paragraph::new(lines), list_area);
        }
        let nav = if self.lang.is_zh() {
            " ↑↓ 选择 · Enter 跳转 · ←/→ 速度 · Alt+8/9 行数 · n 新增 · r 重命名 · d 删除 · Esc 关闭 "
        } else {
            " ↑↓ select · Enter jump · ←/→ speed · Alt+8/9 rows · n add · r rename · d delete · Esc close "
        };
        frame.render_widget(
            Paragraph::new(Span::styled(nav, theme.muted_style())),
            Rect::new(inner.x, inner.y + list_h, inner.width, nav_h),
        );
    }


    fn draw_section_prompt(&self, frame: &mut Frame, area: Rect) {
        let Some(prompt) = &self.section_prompt else { return; };
        let theme = self.theme;
        let (title, desc) = if self.lang.is_zh() {
            match prompt.kind {
                SectionPromptKind::Add => ("新增编曲章节", "输入章节名称（留空自动命名），将标记在当前 order 位置。"),
                SectionPromptKind::Rename => ("重命名章节", "输入新的章节名称。"),
            }
        } else {
            match prompt.kind {
                SectionPromptKind::Add => ("Add Section", "Enter a section name (empty = automatic), placed at the current order."),
                SectionPromptKind::Rename => ("Rename Section", "Enter the new section name."),
            }
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(format!(" {} ", title), theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let input_w = inner.width.saturating_sub(4) as usize;
        let start = if prompt.cursor > input_w { prompt.cursor - input_w } else { 0 };
        let end = (start + input_w).min(prompt.input.len());
        let shown: String = prompt.input[start..end].iter().collect();
        let mut lines: Vec<Line> = vec![
            Line::from(Span::styled(desc, theme.text_style())),
            Line::from(vec![
                Span::styled(" > ", theme.accent_style()),
                Span::styled(shown, theme.text_style()),
                Span::styled("▌", theme.selected_bold_style()),
            ]),
            Line::from(Span::styled(
                self.tr(
                    "Enter confirm · Esc cancel · Ctrl+U clear · Backspace/Delete erase",
                    "Enter 确认 · Esc 取消 · Ctrl+U 清空 · Backspace/Delete 删除",
                ),
                theme.muted_style(),
            )),
        ];
        if let Some(err) = &prompt.error {
            lines.push(Line::from(Span::styled(format!(" ! {err}"), theme.error_style())));
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    }



    fn open_shortcuts(&mut self) {
        self.show_shortcuts = !self.show_shortcuts;
        if self.show_shortcuts {
            self.shortcuts_group = None;
            self.shortcuts_scroll = 0;
            self.show_help = false;
            self.show_sections = false;
        }
    }

    fn open_shortcut_group(&mut self, group_idx: usize) {
        let count = shortcuts::groups(self.lang).len();
        if group_idx >= count {
            return;
        }
        self.shortcuts_group = Some(group_idx);
        self.show_shortcuts = true;
        self.shortcuts_scroll = 0;
        self.show_help = false;
        self.show_sections = false;
    }

    fn handle_shortcuts_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) {
            return false;
        }
        if alt {
            if let KeyCode::Char(c @ '1'..='6') = key.code {
                let idx = c.to_digit(10).unwrap_or(0) as usize;
                self.shortcuts_group = Some(idx);
                self.shortcuts_scroll = 0;
            }
            return true;
        }
        if ctrl && matches!(key.code, KeyCode::Char('t') | KeyCode::Char('T')) {
            self.show_shortcuts = false;
            return true;
        }
        match key.code {
            KeyCode::Esc => self.show_shortcuts = false,
            KeyCode::Up => self.shortcuts_scroll = self.shortcuts_scroll.saturating_sub(1),
            KeyCode::Down => self.shortcuts_scroll = self.shortcuts_scroll.saturating_add(1),
            KeyCode::PageUp => self.shortcuts_scroll = self.shortcuts_scroll.saturating_sub(8),
            KeyCode::PageDown => self.shortcuts_scroll = self.shortcuts_scroll.saturating_add(8),
            KeyCode::Home => self.shortcuts_scroll = 0,
            KeyCode::End => self.shortcuts_scroll = self.shortcuts_scroll.saturating_add(9999),
            _ => {}
        }
        true
    }

    fn draw_shortcuts(&mut self, frame: &mut Frame, area: Rect) {
        let theme = self.theme;
        let mut all_groups = shortcuts::groups(self.lang);
        let single_idx = self
            .shortcuts_group
            .filter(|i| *i < all_groups.len());
        let (title, groups, single) = if let Some(i) = single_idx {
            let group = all_groups.remove(i);
            (
                format!("{} · {}", self.tr("SHORTCUTS", "快捷键"), group.title),
                vec![group],
                true,
            )
        } else {
            (
                self.tr("SHORTCUTS BY CATEGORY", "快捷键分类总览").to_string(),
                all_groups,
                false,
            )
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(format!(" {} ", title), theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let inner_w = inner.width.max(1) as usize;
        let key_col = groups
            .iter()
            .flat_map(|g| g.rows.iter())
            .map(|(k, _)| text_display_width(k))
            .max()
            .unwrap_or(10)
            .min(16);
        let prefix_w = 2 + key_col + 1;
        let desc_width = inner_w.saturating_sub(prefix_w).max(8);
        let mut lines: Vec<Line<'static>> = Vec::new();
        for (gi, group) in groups.iter().enumerate() {
            if !single {
                if gi > 0 {
                    lines.push(Line::from(""));
                }
                lines.push(Line::from(Span::styled(
                    format!("▌{}", group.title),
                    theme.title_style(),
                )));
            }
            for (key, desc) in &group.rows {
                let kw = text_display_width(key);
                let key_text = format!(
                    "  {}{} ",
                    key,
                    " ".repeat(key_col.saturating_sub(kw))
                );
                let mut parts = wrap_text_chars(desc, desc_width);
                if parts.is_empty() {
                    parts.push(String::new());
                }
                let first = parts.remove(0);
                lines.push(Line::from(vec![
                    Span::styled(key_text, theme.accent_style()),
                    Span::styled(first, theme.text_style()),
                ]));
                let indent = " ".repeat(prefix_w);
                for cont in parts {
                    lines.push(Line::from(Span::styled(
                        format!("{indent}{cont}"),
                        theme.text_style(),
                    )));
                }
            }
        }
        let nav_h = 1u16.min(inner.height);
        let content_h = inner.height.saturating_sub(nav_h);
        let content_area = Rect::new(inner.x, inner.y, inner.width, content_h);
        let nav_area = Rect::new(inner.x, inner.y + content_h, inner.width, nav_h);
        let max_scroll = lines.len().saturating_sub(content_area.height.max(1) as usize);
        self.shortcuts_scroll = self.shortcuts_scroll.min(max_scroll);
        let scroll = self.shortcuts_scroll as u16;
        frame.render_widget(
            Paragraph::new(lines)
                .style(theme.text_style())
                .scroll((scroll, 0)),
            content_area,
        );
        let nav = if self.lang.is_zh() {
            if single {
                " Alt+1-6 切换分组 · ↑↓/PgUp/PgDn 滚动 · Esc 关闭 · Ctrl+T 关闭 "
            } else {
                " ↑↓/PgUp/PgDn 滚动 · Home/End 首尾 · Esc 关闭 · Ctrl+T 开启/关闭本窗口 "
            }
        } else if single {
            " Alt+1-6 switch group · ↑↓/PgUp/PgDn scroll · Esc close · Ctrl+T close "
        } else {
            " ↑↓/PgUp/PgDn scroll · Home/End · Esc close · Ctrl+T opens/closes this window "
        };
        frame.render_widget(
            Paragraph::new(Span::styled(nav, theme.muted_style())),
            nav_area,
        );
    }



    fn cell_preview_instrument(&self, cell: &Cell, ch: usize) -> Instrument {
        let inst_idx = cell
            .inst
            .map(|i| i as usize)
            .filter(|i| *i < self.song.instruments.len())
            .unwrap_or(0);
        let mut inst = self
            .song
            .instruments
            .get(inst_idx)
            .cloned()
            .unwrap_or_else(|| Instrument::new("triangle", SynthType::Triangle));
        self.song.apply_engine_override(ch, &mut inst);
        inst
    }

    fn preview_current_cell(&mut self) {
        if self.song.channel_is_muted(self.cursor_ch) {
            self.set_msg_bi(
                "Channel is muted (Alt+D to enable)".into(),
                "通道已关闭（Alt+D 启用）".into(),
            );
            return;
        }
        let pat_idx = self.pattern_index();
        let cell = self
            .song
            .patterns
            .get(pat_idx)
            .and_then(|p| p.rows.get(self.cursor_row))
            .and_then(|row| row.get(self.cursor_ch))
            .copied()
            .unwrap_or_default();
        match cell.note {
            CellNote::Note(midi) => {
                let inst = self.cell_preview_instrument(&cell, self.cursor_ch);
                let name = inst.name.clone();
                let note = cell.note_text();
                self.audio
                    .preview_notes(vec![(self.cursor_ch, midi, inst, cell.effect)]);
                let ch = self.cursor_ch + 1;
                let row = self.cursor_row + 1;
                self.set_msg_bi(
                    format!("Audition CH{ch} row {row}: {note} ({name})"),
                    format!("试听 CH{ch} 第 {row} 行：{note}（{name}）"),
                );
            }
            CellNote::Off => {
                self.set_msg_bi(
                    "Current cell is OFF (no audio)".into(),
                    "当前格为 OFF（无音频）".into(),
                );
            }
            CellNote::Empty => {
                self.set_msg_bi(
                    "No note in current cell".into(),
                    "当前格没有音符".into(),
                );
            }
        }
    }

    fn preview_current_row(&mut self) {
        let pat_idx = self.pattern_index();
        let row = self.cursor_row.min(ROWS - 1);
        let cells = self
            .song
            .patterns
            .get(pat_idx)
            .and_then(|p| p.rows.get(row))
            .cloned()
            .unwrap_or_default();
        let mut notes = Vec::new();
        for (ch, cell) in cells.iter().enumerate().take(CHANNELS) {
            if self.song.channel_is_muted(ch) {
                continue;
            }
            if let CellNote::Note(midi) = cell.note {
                let inst = self.cell_preview_instrument(cell, ch);
                notes.push((ch, midi, inst, cell.effect));
            }
        }
        let count = notes.len();
        if notes.is_empty() {
            self.set_msg_bi(
                "No audible notes in this row (muted channels skipped)".into(),
                "当前行没有可发声音符（已跳过关闭的通道）".into(),
            );
            return;
        }
        self.audio.preview_notes(notes);
        self.set_msg_bi(
            format!("Audition row {}: {} channel(s)", row + 1, count),
            format!("试听整行 {}：{} 个通道", row + 1, count),
        );
    }

    fn current_section_index(&self) -> Option<usize> {
        self.song.sections.iter().position(|s| s.order == self.order_slot)
    }

    fn set_row_speed_override(&mut self, step: i32) -> (usize, Option<u16>, u16) {
        let pat_idx = self.pattern_index();
        let row = self.cursor_row.min(ROWS - 1);
        let cur = self
            .song
            .patterns
            .get(pat_idx)
            .and_then(|p| p.row_speed(row));
        let next = Song::cycle_speed_override(cur, step);
        if let Some(p) = self.song.patterns.get_mut(pat_idx) {
            p.set_row_speed(row, next);
        }
        let effective = self.song.speed_at(self.order_slot, row);
        (row, next, effective)
    }

    fn set_section_speed_override(
        &mut self,
        idx: usize,
        step: i32,
    ) -> Option<(String, Option<u16>, u16)> {
        let cur = self.song.sections.get(idx)?.speed;
        let next = Song::cycle_speed_override(cur, step);
        self.song.sections.get_mut(idx)?.speed = next;
        let name = self.song.sections.get(idx)?.name.clone();
        Some((name, next, self.song.speed))
    }

    fn row_speed_msg(&self, row: usize, next: Option<u16>, effective: u16) -> (String, String) {
        let n = row + 1;
        match next {
            Some(sp) => (
                format!("Row {n} speed: {sp} ticks/row"),
                format!("第 {n} 行速度：{sp} ticks/行"),
            ),
            None => (
                format!("Row {n} speed: follow section/global ({effective})"),
                format!("第 {n} 行速度：跟随章节/全局（{effective} ticks/行）"),
            ),
        }
    }

    fn adjust_section_rows(&mut self, idx: usize, delta: i32) -> bool {
        if delta == 0 {
            return false;
        }
        let Some(sec) = self.song.sections.get(idx) else {
            return false;
        };
        let name = sec.name.clone();
        let cur = sec.rows.clamp(1, MAX_SECTION_ROWS as u16) as i32;
        let next = (cur + if delta > 0 { 1 } else { -1 }).clamp(1, MAX_SECTION_ROWS as i32);
        if next == cur {
            if next >= MAX_SECTION_ROWS as i32 {
                self.set_msg_bi(
                    format!("Section '{name}' rows: max {MAX_SECTION_ROWS}"),
                    format!("章节 '{name}' 行数：已达最大 {MAX_SECTION_ROWS} 行"),
                );
            } else {
                self.set_msg_bi(
                    format!("Section '{name}' rows: min 1"),
                    format!("章节 '{name}' 行数：已达最小 1 行"),
                );
            }
            return false;
        }
        if let Some(sec) = self.song.sections.get_mut(idx) {
            sec.rows = next as u16;
        }
        self.sync_song();
        let (en, zh) = (
            format!("Section '{name}' rows: {next}/{MAX_SECTION_ROWS}"),
            format!("章节 '{name}' 行数：{next}/{MAX_SECTION_ROWS}"),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        true
    }

    fn adjust_current_section_rows(&mut self, delta: i32) -> bool {
        if let Some(idx) = self.current_section_index() {
            self.adjust_section_rows(idx, delta)
        } else {
            self.set_err_bi(
                "No section at current order".into(),
                "当前顺序位置没有章节".into(),
            );
            false
        }
    }

    fn section_speed_msg(&self, name: &str, next: Option<u16>, global: u16) -> (String, String) {
        match next {
            Some(sp) => (
                format!("Section '{name}' speed: {sp} ticks/row"),
                format!("章节 '{name}' 速度：{sp} ticks/行"),
            ),
            None => (
                format!("Section '{name}' speed: follow global ({global})"),
                format!("章节 '{name}' 速度：跟随全局（{global} ticks/行）"),
            ),
        }
    }

    fn engine_override_text(&self, opt: Option<SynthType>, channel: bool) -> String {
        let zh = self.lang.is_zh();
        match opt {
            Some(s) => s.label_in(zh).to_string(),
            None if channel => self.tr("follow global / instrument", "跟随全局 / 乐器").into(),
            None => self.tr("follow instruments", "跟随乐器").into(),
        }
    }

    fn cycle_row_speed_key(&mut self) {
        let (row, next, effective) = self.set_row_speed_override(1);
        self.sync_song();
        let (en, zh) = self.row_speed_msg(row, next, effective);
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn toggle_channel_mute_key(&mut self) {
        let ch = self.cursor_ch.min(CHANNELS - 1);
        self.song.toggle_channel_mute(ch);
        let muted = self.song.channel_is_muted(ch);
        let (en, zh) = if muted {
            (
                format!("CH{} mute: on (silent)", ch + 1),
                format!("通道 {} 关闭：开（不发声）", ch + 1),
            )
        } else {
            (
                format!("CH{} mute: off (enabled)", ch + 1),
                format!("通道 {} 关闭：关（恢复发声）", ch + 1),
            )
        };
        self.sync_song();
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        if !muted {
            let pitch = self.preview_pitch();
            self.preview_note_on_channel(pitch, ch);
        }
    }

    fn cycle_channel_engine_key(&mut self) {
        let ch = self.cursor_ch.min(CHANNELS - 1);
        self.song.cycle_channel_engine(ch, 1);
        let label = self.engine_override_text(self.song.channel_engines[ch], true);
        let (en, zh) = (
            format!("CH{} engine: {label}", ch + 1),
            format!("通道 {} 引擎：{label}", ch + 1),
        );
        self.sync_song();
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        let pitch = self.preview_pitch();
        self.preview_note_on_channel(pitch, ch);
    }

    fn cycle_global_engine_key(&mut self) {
        self.song.cycle_global_engine(1);
        let label = self.engine_override_text(self.song.global_engine, false);
        let (en, zh) = (
            format!("Global engine: {label}"),
            format!("全局引擎：{label}"),
        );
        self.sync_song();
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        let pitch = self.preview_pitch();
        self.preview_note_on_channel(pitch, self.cursor_ch);
    }

    fn toggle_key_audition(&mut self) {
        self.key_audition = !self.key_audition;
        crate::i18n::save_preferences(self.lang, self.key_audition);
        if self.key_audition {
            self.set_msg_bi(
                "Key audition: on (note/setting keys play audio)".into(),
                "按键发声：开（输入音符 / 调整设置时即时播放音频）".into(),
            );
        } else {
            self.set_msg_bi(
                "Key audition: off (silent editing; Enter still auditions)".into(),
                "按键发声：关（静默编辑；Enter 仍可显式试听）".into(),
            );
        }
    }

    fn toggle_play(&mut self) {
        if self.audio.is_playing() || self.last_info.playing {
            self.audio.stop();
            self.refresh_shared();
            self.set_msg_bi("Stopped".into(), "已停止".into());
        } else {
            self.order_slot = self.order_slot.min(self.song.order.len().saturating_sub(1));
            self.follow_playhead = true;
            self.audio.play(self.order_slot, self.cursor_row);
            self.refresh_shared();
            let order = self.order_slot + 1;
            let total = self.song.order.len();
            let pat = self.pattern_index() + 1;
            let row = self.cursor_row;
            let loop_on = self.song.loop_song;
            self.set_msg_bi(
                format!("Playing order {order}/{total} · pattern {pat} · row {row} · loop={loop_on}"),
                format!("播放中 顺序 {order}/{total} · Pattern {pat} · 行 {row} · 循环={loop_on}"),
            );
        }
    }

    fn export_dir(&self) -> PathBuf {
        PathBuf::from("export")
    }

    fn slug(&self) -> String {
        self.song.slug()
    }

    fn reset_view_after_load(&mut self) {
        self.cursor_row = 0;
        self.cursor_ch = 0;
        self.order_slot = 0;
        self.current_inst = 0;
        self.focus = Focus::Pattern;
        self.control_row = 0;
        self.pattern_scroll = 0;
        self.channel_scroll = 0;
        self.control_scroll = 0;
        self.follow_playhead = true;
        self.jianpu_accidental = 0;
    }

    fn default_new_json_path(&self) -> PathBuf {
        if let Some(p) = &self.current_path {
            let parent = p.parent().unwrap_or_else(|| Path::new(""));
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("project");
            let mut cand = parent.join(format!("{stem}.json"));
            if cand.exists() || Some(&cand) == self.current_path.as_ref() {
                cand = parent.join(format!("{stem}-project.json"));
            }
            if cand.exists() {
                let mut n = 2;
                loop {
                    let c = parent.join(format!("{stem}-project-{n}.json"));
                    if !c.exists() {
                        cand = c;
                        break;
                    }
                    n += 1;
                }
            }
            cand
        } else {
            self.export_dir().join(format!("{}.json", self.slug()))
        }
    }

    fn unique_json_path(&self, base: PathBuf) -> PathBuf {
        if !base.exists() && Some(&base) != self.current_path.as_ref() {
            return base;
        }
        let parent = base.parent().unwrap_or_else(|| Path::new("")).to_path_buf();
        let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("project").to_string();
        let mut n = 2;
        loop {
            let c = parent.join(format!("{stem}-{n}.json"));
            if !c.exists() && Some(&c) != self.current_path.as_ref() {
                return c;
            }
            n += 1;
        }
    }

    fn default_save_path(&self, kind: PromptKind) -> PathBuf {
        let current_json = self
            .current_path
            .as_ref()
            .filter(|p| FileFormat::from_path(p) == Some(FileFormat::Json))
            .cloned();
        match kind {
            PromptKind::SaveAs | PromptKind::SaveRename => {
                current_json.unwrap_or_else(|| self.default_new_json_path())
            }
            PromptKind::SaveAsRename => {
                if let Some(p) = current_json {
                    let parent = p.parent().unwrap_or_else(|| Path::new(""));
                    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("project");
                    self.unique_json_path(parent.join(format!("{stem}-renamed.json")))
                } else {
                    self.default_new_json_path()
                }
            }
            PromptKind::Open => PathBuf::new(),
        }
    }

    fn open_prompt(&mut self, kind: PromptKind) {
        let text = if kind == PromptKind::Open {
            String::new()
        } else {
            self.default_save_path(kind).display().to_string()
        };
        self.show_help = false;
        self.file_prompt = Some(FilePrompt {
            kind,
            cursor: text.chars().count(),
            input: text.chars().collect(),
            error: None,
        });
    }

    fn save_current(&mut self) {
        if let (Some(path), Some(FileFormat::Json)) = (self.current_path.clone(), self.file_format) {
            match save_project(&path, &self.song) {
                Ok(()) => {
                    self.dirty = false;
                    self.baseline = song_without_samples(&self.song);
                    self.mark_saved_history();
                    self.file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    let p = path.display().to_string();
                    self.set_msg_bi(format!("Saved project → {p}"), format!("已保存工程 → {p}"));
                }
                Err(e) => self.set_err_bi(format!("Save failed: {e}"), format!("保存失败：{e}")),
            }
        } else {
            self.open_prompt(PromptKind::SaveAs);
        }
    }

    fn reset_to_blank_project(&mut self) {
        self.audio.stop();
        let mut song = Song::new();
        song.title = "Untitled".into();
        self.song = song;
        self.current_path = None;
        self.file_format = None;
        self.file_size = 0;
        self.dirty = false;
        self.baseline = song_without_samples(&self.song);
        self.reset_history();
        self.reset_view_after_load();
        self.audio.update_song(&self.song);
        self.refresh_shared();
    }

    fn new_project(&mut self) {
        self.reset_to_blank_project();
        self.set_msg_bi("New blank project created".into(), "已新建空白工程".into());
    }

    fn close_project(&mut self) {
        self.reset_to_blank_project();
        self.set_msg_bi("Project closed".into(), "已关闭项目".into());
    }

    fn prompt_confirm(&mut self, kind: PromptKind, raw: &str) -> Result<(), String> {
        let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
        if trimmed.is_empty() {
            return Err(self.tr("Path is empty", "路径不能为空").to_string());
        }
        let mut path = expand_path(trimmed);
        if kind == PromptKind::Open {
            let imp = import_file(&path)?;
            self.audio.stop();
            self.song = imp.song;
            self.song.clamp();
            self.current_path = Some(path.clone());
            self.file_format = Some(imp.format);
            self.file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            self.dirty = false;
            self.baseline = song_without_samples(&self.song);
            self.reset_history();
            self.reset_view_after_load();
            self.audio.update_song(&self.song);
            self.refresh_shared();
            let p = path.display().to_string();
            let summary = imp.summary.clone();
            self.set_msg_bi(
                format!("Imported {summary} → {p}"),
                format!("已导入 {summary} → {p}"),
            );
            return Ok(());
        }
        if path.extension().is_none() {
            path.set_extension("json");
        }
        match kind {
            PromptKind::SaveAs => {
                save_project(&path, &self.song)?;
                self.current_path = Some(path.clone());
                self.file_format = Some(FileFormat::Json);
                self.dirty = false;
                self.baseline = song_without_samples(&self.song);
                self.mark_saved_history();
                self.file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                let p = path.display().to_string();
                self.set_msg_bi(format!("Saved as → {p}"), format!("另存为 → {p}"));
            }
            PromptKind::SaveRename => {
                let old_json = self
                    .current_path
                    .clone()
                    .filter(|p| FileFormat::from_path(p) == Some(FileFormat::Json));
                save_project(&path, &self.song)?;
                if let Some(old) = old_json {
                    if old != path {
                        let _ = fs::remove_file(&old);
                    }
                }
                self.current_path = Some(path.clone());
                self.file_format = Some(FileFormat::Json);
                self.dirty = false;
                self.baseline = song_without_samples(&self.song);
                self.mark_saved_history();
                self.file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                let p = path.display().to_string();
                self.set_msg_bi(format!("Saved & renamed → {p}"), format!("保存并重命名 → {p}"));
            }
            PromptKind::SaveAsRename => {
                save_project(&path, &self.song)?;
                let p = path.display().to_string();
                if self.current_path.is_some() {
                    self.file_size = self
                        .current_path
                        .as_ref()
                        .and_then(|cur| fs::metadata(cur).ok())
                        .map(|m| m.len())
                        .unwrap_or(self.file_size);
                    self.set_msg_bi(
                        format!("Saved renamed copy → {p} (current project kept)"),
                        format!("已另存重命名副本 → {p}（当前项目不变）"),
                    );
                } else {
                    self.current_path = Some(path.clone());
                    self.file_format = Some(FileFormat::Json);
                    self.dirty = false;
                    self.baseline = song_without_samples(&self.song);
                    self.mark_saved_history();
                    self.file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                    self.set_msg_bi(format!("Saved as → {p}"), format!("另存重命名 → {p}"));
                }
            }
            PromptKind::Open => {}
        }
        Ok(())
    }

    fn handle_prompt_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) {
            return false;
        }
        let Some(mut prompt) = self.file_prompt.take() else { return true; };
        match key.code {
            KeyCode::Esc => {
                self.set_msg_bi("Cancelled".into(), "已取消".into());
            }
            KeyCode::Enter => {
                let raw: String = prompt.input.iter().collect();
                match self.prompt_confirm(prompt.kind, &raw) {
                    Ok(()) => {}
                    Err(e) => {
                        prompt.error = Some(e);
                        self.file_prompt = Some(prompt);
                    }
                }
            }
            KeyCode::Backspace => {
                if prompt.cursor > 0 {
                    prompt.cursor -= 1;
                    prompt.input.remove(prompt.cursor);
                    prompt.error = None;
                }
                self.file_prompt = Some(prompt);
            }
            KeyCode::Delete => {
                if prompt.cursor < prompt.input.len() {
                    prompt.input.remove(prompt.cursor);
                    prompt.error = None;
                }
                self.file_prompt = Some(prompt);
            }
            KeyCode::Left => {
                prompt.cursor = prompt.cursor.saturating_sub(1);
                self.file_prompt = Some(prompt);
            }
            KeyCode::Right => {
                if prompt.cursor < prompt.input.len() {
                    prompt.cursor += 1;
                }
                self.file_prompt = Some(prompt);
            }
            KeyCode::Home => {
                prompt.cursor = 0;
                self.file_prompt = Some(prompt);
            }
            KeyCode::End => {
                prompt.cursor = prompt.input.len();
                self.file_prompt = Some(prompt);
            }
            KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
                prompt.input.clear();
                prompt.cursor = 0;
                prompt.error = None;
                self.file_prompt = Some(prompt);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                prompt.input.insert(prompt.cursor, c);
                prompt.cursor += 1;
                prompt.error = None;
                self.file_prompt = Some(prompt);
            }
            _ => {
                self.file_prompt = Some(prompt);
            }
        }
        true
    }

    fn draw_prompt(&self, frame: &mut Frame, area: Rect) {
        let Some(prompt) = &self.file_prompt else { return; };
        let theme = self.theme;
        let (title, desc, hint) = if self.lang.is_zh() {
            match prompt.kind {
                PromptKind::Open => (
                    "打开 / 导入文件",
                    "输入要播放与编辑的文件路径（相对当前目录或绝对路径，支持 ~）。",
                    format!("支持格式：{} · 当前目录：{}", supported_formats_hint(), current_dir_display()),
                ),
                PromptKind::SaveAs => (
                    "另存为",
                    "保存到新路径，并把当前编辑文件切换到新文件（原文件保留）。",
                    "输入 .json 路径；省略扩展名会自动追加 .json。".into(),
                ),
                PromptKind::SaveRename => (
                    "保存并重命名",
                    "保存到新路径，重命名当前文件（删除旧的 JSON 文件）并切换过去。",
                    "输入新的 .json 路径。".into(),
                ),
                PromptKind::SaveAsRename => (
                    "另存并重命名（副本）",
                    "另存一份新文件名副本（保留原文件与当前编辑路径）。",
                    "输入副本 .json 路径。".into(),
                ),
            }
        } else {
            match prompt.kind {
                PromptKind::Open => (
                    "Open / Import File",
                    "Type a file path to play and edit (relative, absolute, or ~).",
                    format!("Supported: {} · cwd: {}", supported_formats_hint(), current_dir_display()),
                ),
                PromptKind::SaveAs => (
                    "Save As",
                    "Save to a new path and switch the current project to the new file (original kept).",
                    "Enter a .json path (extension added automatically if omitted).".into(),
                ),
                PromptKind::SaveRename => (
                    "Save + Rename",
                    "Save to a new path, rename the current JSON file (old removed) and switch to it.",
                    "Enter the new .json path.".into(),
                ),
                PromptKind::SaveAsRename => (
                    "Save As + Rename (copy)",
                    "Save a renamed copy while keeping the original file and current project path.",
                    "Enter the copy .json path.".into(),
                ),
            }
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(format!(" {} ", title), theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let input_w = inner.width.saturating_sub(4) as usize;
        let start = if prompt.cursor > input_w {
            prompt.cursor.saturating_sub(input_w)
        } else {
            0
        };
        let end = (start + input_w).min(prompt.input.len());
        let shown: String = prompt.input[start..end].iter().collect();
        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(Span::styled(desc, theme.text_style())));
        lines.push(Line::from(vec![
            Span::styled(" > ", theme.accent_style()),
            Span::styled(shown, theme.text_style()),
            Span::styled("▌", theme.selected_bold_style()),
        ]));
        lines.push(Line::from(Span::styled(hint, theme.muted_style())));
        lines.push(Line::from(Span::styled(
            self.tr(
                "Enter confirm · Esc cancel · Ctrl+U clear · ←/→ Home/End · Backspace/Delete erase",
                "Enter 确认 · Esc 取消 · Ctrl+U 清空 · ←/→ Home/End 光标 · Backspace/Delete 删除",
            ),
            theme.muted_style(),
        )));
        if let Some(err) = &prompt.error {
            lines.push(Line::from(Span::styled(format!(" ! {err}"), theme.error_style())));
        }
        frame.render_widget(
            Paragraph::new(lines).wrap(Wrap { trim: false }),
            inner,
        );
    }


    fn export_wav(&mut self) {
        let path = self.export_dir().join(format!("{}.wav", self.slug()));
        match write_wav(&path, &self.song) {
            Ok(s) => {
                let p = path.display().to_string();
                self.set_msg_bi(
                    format!("Exported WAV → {p} ({:.1}s, peak {:.2})", s.seconds, s.peak),
                    format!("已导出 WAV → {p}（{:.1}s，峰值 {:.2}）", s.seconds, s.peak),
                );
            }
            Err(e) => self.set_err_bi(format!("WAV export failed: {e}"), format!("WAV 导出失败：{e}")),
        }
    }

    fn export_mod(&mut self) {
        let path = self.export_dir().join(format!("{}.mod", self.slug()));
        match write_mod(&path, &self.song) {
            Ok(()) => {
                let p = path.display().to_string();
                self.set_msg_bi(format!("Exported MOD → {p}"), format!("已导出 MOD → {p}"));
            }
            Err(e) => self.set_err_bi(format!("MOD export failed: {e}"), format!("MOD 导出失败：{e}")),
        }
    }

    fn export_xm(&mut self) {
        let path = self.export_dir().join(format!("{}.xm", self.slug()));
        match write_xm(&path, &self.song) {
            Ok(()) => {
                let p = path.display().to_string();
                self.set_msg_bi(format!("Exported XM → {p}"), format!("已导出 XM → {p}"));
            }
            Err(e) => self.set_err_bi(format!("XM export failed: {e}"), format!("XM 导出失败：{e}")),
        }
    }

    fn export_it(&mut self) {
        let path = self.export_dir().join(format!("{}.it", self.slug()));
        match write_it(&path, &self.song) {
            Ok(()) => {
                let p = path.display().to_string();
                self.set_msg_bi(format!("Exported IT → {p}"), format!("已导出 IT → {p}"));
            }
            Err(e) => self.set_err_bi(format!("IT export failed: {e}"), format!("IT 导出失败：{e}")),
        }
    }

    fn export_vgm(&mut self) {
        let path = self.export_dir().join(format!("{}.vgm", self.slug()));
        match write_vgm(&path, &self.song) {
            Ok(()) => {
                let p = path.display().to_string();
                self.set_msg_bi(format!("Exported VGM → {p}"), format!("已导出 VGM → {p}"));
            }
            Err(e) => self.set_err_bi(format!("VGM export failed: {e}"), format!("VGM 导出失败：{e}")),
        }
    }

    fn export_mp3(&mut self) {
        let path = self.export_dir().join(format!("{}.mp3", self.slug()));
        match write_mp3(&path, &self.song) {
            Ok(s) => {
                let p = path.display().to_string();
                self.set_msg_bi(
                    format!("Exported MP3 → {p} ({:.1}s)", s.seconds),
                    format!("已导出 MP3 → {p}（{:.1}s）", s.seconds),
                );
            }
            Err(e) => self.set_err_bi(format!("MP3 export failed: {e}"), format!("MP3 导出失败：{e}")),
        }
    }

    fn export_all(&mut self) {
        let dir = self.export_dir();
        let slug = self.slug();
        let mut errors: Vec<String> = Vec::new();
        let json = dir.join(format!("{slug}.json"));
        if let Err(e) = save_project(&json, &self.song) {
            errors.push(format!("json: {e}"));
        }
        let wav = dir.join(format!("{slug}.wav"));
        if let Err(e) = write_wav(&wav, &self.song) {
            errors.push(format!("wav: {e}"));
        }
        let modf = dir.join(format!("{slug}.mod"));
        if let Err(e) = write_mod(&modf, &self.song) {
            errors.push(format!("mod: {e}"));
        }
        let xmf = dir.join(format!("{slug}.xm"));
        if let Err(e) = write_xm(&xmf, &self.song) {
            errors.push(format!("xm: {e}"));
        }
        let itf = dir.join(format!("{slug}.it"));
        if let Err(e) = write_it(&itf, &self.song) {
            errors.push(format!("it: {e}"));
        }
        let vgmf = dir.join(format!("{slug}.vgm"));
        if let Err(e) = write_vgm(&vgmf, &self.song) {
            errors.push(format!("vgm: {e}"));
        }
        let mp3f = dir.join(format!("{slug}.mp3"));
        if let Err(e) = write_mp3(&mp3f, &self.song) {
            errors.push(format!("mp3: {e}"));
        }
        if errors.is_empty() {
            let d = dir.display().to_string();
            self.set_msg_bi(
                format!("Exported all formats (json/wav/mod/xm/it/vgm/mp3) → {d}/"),
                format!("已导出全部格式（json/wav/mod/xm/it/vgm/mp3）→ {d}/"),
            );
        } else {
            self.set_err_bi(
                format!("Export all finished with errors: {}", errors.join("; ")),
                format!("导出全部完成但有错误：{}", errors.join("；")),
            );
        }
    }

    fn enter_note(&mut self, midi: u8) {
        let inst = self.current_inst.min(self.song.instruments.len().saturating_sub(1)) as u8;
        let row = self.cursor_row;
        let ch = self.cursor_ch;
        let pat = self.pattern_index();
        if let Some(cell) = self.song.patterns[pat].rows[row].get_mut(ch) {
            cell.note = CellNote::Note(midi);
            cell.inst = Some(inst);
        }
        let note_text = Cell {
            note: CellNote::Note(midi),
            ..Cell::default()
        }
        .note_text();
        let (suffix_en, suffix_zh) = if self.song.channel_is_muted(ch) {
            (" (channel muted)", "（通道已关闭）")
        } else if !self.key_audition {
            (" (key audition off)", "（按键发声已关）")
        } else {
            ("", "")
        };
        let (en, zh) = (
            format!("Note {note_text} · CH{} row {}{suffix_en}", ch + 1, row + 1),
            format!("输入音符 {note_text} · CH{} 第 {} 行{suffix_zh}", ch + 1, row + 1),
        );
        self.sync_song();
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        self.preview_note(midi);
        self.advance_row();
    }

    fn note_midi_for_key(&mut self, c: char) -> Option<u8> {
        let semi = match self.input_mode {
            InputMode::Piano => key_to_semitone(c),
            InputMode::Jianpu => jianpu_semitone(c),
        }?;
        let acc = if self.input_mode == InputMode::Jianpu {
            self.jianpu_accidental
        } else {
            0
        };
        self.jianpu_accidental = 0;
        Some((12 * (self.octave as i32 + 1) + semi as i32 + acc as i32).clamp(0, 127) as u8)
    }

    fn unmapped_note_key_hint(&mut self, c: char) {
        if self.input_mode == InputMode::Jianpu {
            self.set_msg_bi(
                format!("Key '{c}' is not mapped in jianpu mode (1-7; #/b accidentals; Alt+J keyboard)"),
                format!("键 '{c}' 未映射到简谱音符（1-7；#/b 升降号；Alt+J 切键盘）"),
            );
        } else {
            self.set_msg_bi(
                format!("Key '{c}' is not mapped (keyboard: zsxdcvgbhnjm / q2w3er5t6y7u; Alt+J jianpu)"),
                format!("键 '{c}' 未映射到键盘音符（键盘：zsxdcvgbhnjm / q2w3er5t6y7u；Alt+J 切简谱）"),
            );
        }
    }

    fn set_jianpu_accidental(&mut self, acc: i8) {
        self.jianpu_accidental = acc;
        if acc > 0 {
            self.set_msg_bi(
                "Jianpu sharp (#): enter 1-7".into(),
                "简谱升号（#）：请输入 1-7".into(),
            );
        } else {
            self.set_msg_bi(
                "Jianpu flat (b): enter 1-7".into(),
                "简谱降号（b）：请输入 1-7".into(),
            );
        }
    }

    fn note_off(&mut self) {
        self.jianpu_accidental = 0;
        let row = self.cursor_row;
        let ch = self.cursor_ch;
        let pat = self.pattern_index();
        if let Some(cell) = self.song.patterns[pat].rows[row].get_mut(ch) {
            cell.note = CellNote::Off;
            cell.inst = None;
        }
        self.sync_song();
        let (en, zh) = (
            format!("OFF · CH{} row {}", ch + 1, row + 1),
            format!("OFF · CH{} 第 {} 行", ch + 1, row + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        self.advance_row();
    }

    fn delete_note(&mut self) {
        self.jianpu_accidental = 0;
        let row = self.cursor_row;
        let ch = self.cursor_ch;
        let pat = self.pattern_index();
        let Some(cell) = self
            .song
            .patterns
            .get_mut(pat)
            .and_then(|p| p.rows.get_mut(row))
            .and_then(|r| r.get_mut(ch))
        else {
            return;
        };
        if cell.note == CellNote::Empty && cell.inst.is_none() {
            self.set_msg_bi(
                "No note to delete".into(),
                "当前格没有可删除的音符".into(),
            );
            return;
        }
        cell.note = CellNote::Empty;
        cell.inst = None;
        self.sync_song();
        let (en, zh) = (
            format!("Delete note · CH{} row {}", ch + 1, row + 1),
            format!("删除音符 · CH{} 第 {} 行", ch + 1, row + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn clear_cell(&mut self) {
        self.jianpu_accidental = 0;
        let row = self.cursor_row;
        let ch = self.cursor_ch;
        let pat = self.pattern_index();
        if let Some(cell) = self.song.patterns[pat].rows[row].get_mut(ch) {
            cell.clear();
        }
        self.sync_song();
        let (en, zh) = (
            format!("Clear cell · CH{} row {}", ch + 1, row + 1),
            format!("清除单元格 · CH{} 第 {} 行", ch + 1, row + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn cycle_effect(&mut self) {
        let row = self.cursor_row;
        let ch = self.cursor_ch;
        let pat = self.pattern_index();
        let mut label = String::new();
        let mut text = String::new();
        if let Some(cell) = self.song.patterns[pat].rows[row].get_mut(ch) {
            cell.effect = cell.effect.next_preset();
            label = cell.effect.label().to_string();
            text = cell.effect.text();
        }
        self.set_msg_bi(format!("Effect: {label} ({text})"), format!("效果：{label}（{text}）"));
        self.sync_song();
        self.record_history(
            format!("Effect {label} · CH{} row {}", ch + 1, row + 1),
            format!("效果 {label} · CH{} 第 {} 行", ch + 1, row + 1),
        );
    }

    fn advance_row(&mut self) {
        self.cursor_row = (self.cursor_row + 1) % ROWS;
    }

    fn control_edit_label(&self, row: usize) -> (String, String) {
        match row {
            0 => ("BPM changed".into(), "修改 BPM".into()),
            1 => ("Speed changed".into(), "修改速度".into()),
            4 => ("Synth engine changed".into(), "修改合成引擎".into()),
            5 => ("Pulse duty changed".into(), "修改脉冲占空比".into()),
            6 => ("Attack changed".into(), "修改起音 Attack".into()),
            7 => ("Decay changed".into(), "修改衰减 Decay".into()),
            8 => ("Sustain changed".into(), "修改延音 Sustain".into()),
            9 => ("Release changed".into(), "修改释音 Release".into()),
            10 => ("Volume changed".into(), "修改音量".into()),
            11 => ("FM ratio changed".into(), "修改 FM 倍率".into()),
            12 => ("FM index changed".into(), "修改 FM 调制深度".into()),
            13 => ("FM feedback changed".into(), "修改 FM 反馈".into()),
            14 => ("OPL2 waveform changed".into(), "修改 OPL2 波形".into()),
            _ => ("Setting changed".into(), "修改设置".into()),
        }
    }

    fn adjust_control(&mut self, dir: i32) {
        if dir == 0 {
            return;
        }
        let step = if dir > 0 { 1 } else { -1 };
        let song_edit = matches!(self.control_row, 0 | 1 | 4..=14 | 16..=35);
        if self.control_row == 15 {
            self.toggle_key_audition();
            return;
        }
        if self.control_row == 16 {
            self.song.cycle_global_engine(step);
            let label = self.engine_override_text(self.song.global_engine, false);
            let (en, zh) = (
                format!("Global engine: {label}"),
                format!("全局引擎：{label}"),
            );
            self.sync_song();
            self.record_history(en.clone(), zh.clone());
            self.set_msg_bi(en, zh);
            let pitch = self.preview_pitch();
            self.preview_note_on_channel(pitch, self.cursor_ch);
            return;
        }
        if (17..=24).contains(&self.control_row) {
            let ch = self.control_row - 17;
            self.song.cycle_channel_engine(ch, step);
            let label = self.engine_override_text(self.song.channel_engines[ch], true);
            let (en, zh) = (
                format!("CH{} engine: {label}", ch + 1),
                format!("通道 {} 引擎：{label}", ch + 1),
            );
            self.sync_song();
            self.record_history(en.clone(), zh.clone());
            self.set_msg_bi(en, zh);
            let pitch = self.preview_pitch();
            self.preview_note_on_channel(pitch, ch);
            return;
        }
        if (25..=32).contains(&self.control_row) {
            let ch = self.control_row - 25;
            self.song.toggle_channel_mute(ch);
            let muted = self.song.channel_is_muted(ch);
            let (en, zh) = if muted {
                (
                    format!("CH{} mute: on (silent)", ch + 1),
                    format!("通道 {} 关闭：开（不发声）", ch + 1),
                )
            } else {
                (
                    format!("CH{} mute: off (enabled)", ch + 1),
                    format!("通道 {} 关闭：关（恢复发声）", ch + 1),
                )
            };
            self.sync_song();
            self.record_history(en.clone(), zh.clone());
            self.set_msg_bi(en, zh);
            if !muted {
                let pitch = self.preview_pitch();
                self.preview_note_on_channel(pitch, ch);
            }
            return;
        }
        if self.control_row == 33 {
            let (row, next, effective) = self.set_row_speed_override(step);
            self.sync_song();
            let (en, zh) = self.row_speed_msg(row, next, effective);
            self.record_history(en.clone(), zh.clone());
            self.set_msg_bi(en, zh);
            return;
        }
        if self.control_row == 34 {
            if let Some(idx) = self.current_section_index() {
                if let Some((name, next, global)) = self.set_section_speed_override(idx, step) {
                    self.sync_song();
                    let (en, zh) = self.section_speed_msg(&name, next, global);
                    self.record_history(en.clone(), zh.clone());
                    self.set_msg_bi(en, zh);
                }
            } else {
                self.set_err_bi(
                    "No section at current order".into(),
                    "当前顺序位置没有章节".into(),
                );
            }
            return;
        }
        if self.control_row == 35 {
            self.adjust_current_section_rows(step);
            return;
        }
        match self.control_row {
            0 => {
                self.song.bpm = (self.song.bpm as i32 + step * 2).clamp(40, 300) as u16;
                let text = format!("{} BPM", self.song.bpm);
                self.set_msg_bi(format!("BPM: {text}"), format!("BPM：{text}"));
            }
            1 => {
                self.song.speed = (self.song.speed as i32 + step).clamp(1, 16) as u16;
                let n = self.song.speed;
                self.set_msg_bi(
                    format!("Speed: {n} ticks/row"),
                    format!("速度：{n} ticks/行"),
                );
            }
            2 => {
                let next = (self.octave as i32 + step).clamp(1, 7) as u8;
                self.octave = next;
                self.set_msg_bi(format!("Octave: {next}"), format!("八度：{next}"));
            }
            3 => self.change_instrument(step),
            row => {
                let idx = self.current_inst.min(self.song.instruments.len().saturating_sub(1));
                if let Some(inst) = self.song.instruments.get_mut(idx) {
                    match row {
                        4 => inst.synth = if step > 0 { inst.synth.next() } else { inst.synth.prev() },
                        5 => inst.duty = (((inst.duty * 40.0).round() as i32 + step).clamp(2, 30) as f32) / 40.0,
                        6 => inst.attack_ms = (inst.attack_ms as i32 + step * 5).clamp(0, 1000) as u32,
                        7 => inst.decay_ms = (inst.decay_ms as i32 + step * 10).clamp(0, 1500) as u32,
                        8 => inst.sustain = (((inst.sustain * 20.0).round() as i32 + step).clamp(0, 20) as f32) / 20.0,
                        9 => inst.release_ms = (inst.release_ms as i32 + step * 10).clamp(0, 1500) as u32,
                        10 => inst.volume = (inst.volume as i32 + step).clamp(0, 15) as u8,
                        11 => {
                            let cur = FM_RATIOS
                                .iter()
                                .position(|r| (*r - inst.fm_ratio).abs() < 0.01)
                                .unwrap_or(3);
                            let n = (cur as i32 + step).rem_euclid(FM_RATIOS.len() as i32) as usize;
                            inst.fm_ratio = FM_RATIOS[n];
                        }
                        12 => inst.fm_index = ((inst.fm_index * 2.0).round() as i32 + step).clamp(0, 20) as f32 / 2.0,
                        13 => inst.fm_feedback = (inst.fm_feedback as i32 + step).clamp(0, 7) as u8,
                        14 => inst.opl_wave = (inst.opl_wave as i32 + step).rem_euclid(4) as u8,
                        _ => {}
                    }
                }
            }
        }
        if song_edit {
            self.sync_song();
            let (en, zh) = self.control_edit_label(self.control_row);
            self.record_history(en, zh);
        }
        let pitch = self.preview_pitch();
        self.preview_note(pitch);
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        if self.file_prompt.is_some() {
            return self.handle_prompt_key(key);
        }
        if self.section_prompt.is_some() {
            return self.handle_section_prompt_key(key);
        }
        if self.show_sections {
            return self.handle_sections_key(key);
        }
        if self.show_shortcuts {
            return self.handle_shortcuts_key(key);
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if self.focus == Focus::Pattern && key.code == KeyCode::Enter && !alt {
            if ctrl {
                self.preview_current_row();
            } else {
                self.preview_current_cell();
            }
            return true;
        }
        if alt {
            if !shift {
                match key.code {
                    KeyCode::Char('s') | KeyCode::Char('S') => self.open_prompt(PromptKind::SaveAs),
                    KeyCode::Char('a') | KeyCode::Char('A') => self.open_prompt(PromptKind::SaveAsRename),
                    KeyCode::Char('r') | KeyCode::Char('R') => self.open_prompt(PromptKind::SaveRename),
                    KeyCode::Char('j') | KeyCode::Char('J') => self.toggle_input_mode(),
                    KeyCode::Char('p') | KeyCode::Char('P') => self.toggle_key_audition(),
                    KeyCode::Char('g') | KeyCode::Char('G') => self.cycle_global_engine_key(),
                    KeyCode::Char('e') | KeyCode::Char('E') => self.cycle_channel_engine_key(),
                    KeyCode::Char('d') | KeyCode::Char('D') => self.toggle_channel_mute_key(),
                    KeyCode::Char('t') | KeyCode::Char('T') => self.cycle_row_speed_key(),
                    KeyCode::Char(c @ '1'..='6') => {
                        let idx = c.to_digit(10).unwrap_or(0) as usize;
                        self.open_shortcut_group(idx);
                    }
                    KeyCode::Char('8') => {
                        self.adjust_current_section_rows(-1);
                    }
                    KeyCode::Char('9') => {
                        self.adjust_current_section_rows(1);
                    }
                    KeyCode::Char('n') | KeyCode::Char('N') => self.open_section_prompt(SectionPromptKind::Add, None),
                    KeyCode::Char('m') | KeyCode::Char('M') => {
                        if let Some(idx) = self.section_at_current_order() {
                            self.open_section_prompt(SectionPromptKind::Rename, Some(idx));
                        } else {
                            self.set_err_bi(
                                "No section at current order".into(),
                                "当前顺序位置没有章节".into(),
                            );
                        }
                    }
                    KeyCode::Char('x') | KeyCode::Char('X') => {
                        if let Some(idx) = self.section_at_current_order() {
                            self.delete_section(idx);
                        } else {
                            self.set_err_bi(
                                "No section at current order".into(),
                                "当前顺序位置没有章节".into(),
                            );
                        }
                    }
                    _ => {}
                }
            }
            return true;
        }
        if ctrl {
            if !shift {
            match key.code {
                KeyCode::Char('c') | KeyCode::Char('C') => return false,
                KeyCode::Char('o') | KeyCode::Char('O') => {
                    self.open_prompt(PromptKind::Open);
                    return true;
                }
                KeyCode::Char('e') | KeyCode::Char('E') => {
                    self.new_project();
                    return true;
                }
                KeyCode::Char('w') | KeyCode::Char('W') => {
                    self.close_project();
                    return true;
                }
                KeyCode::Char('s') | KeyCode::Char('S') => {
                    self.save_current();
                    return true;
                }
                KeyCode::Char('b') | KeyCode::Char('B') => {
                    self.open_sections();
                    return true;
                }
                KeyCode::Char('x') | KeyCode::Char('X') => {
                    self.clear_current_pattern();
                    return true;
                }
                KeyCode::Char('z') | KeyCode::Char('Z') => {
                    self.undo();
                    return true;
                }
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    self.redo();
                    return true;
                }
                KeyCode::Char('t') | KeyCode::Char('T') => {
                    self.open_shortcuts();
                    return true;
                }
                KeyCode::Left => {
                    if self.order_slot > 0 {
                        self.order_slot -= 1;
                        let o = self.order_slot + 1;
                        let total = self.song.order.len();
                        let p = self.pattern_index() + 1;
                        self.set_msg_bi(format!("Order {o}/{total} · pattern {p}"), format!("顺序 {o}/{total} · Pattern {p}"));
                    }
                }
                KeyCode::Right => {
                    if self.order_slot + 1 < self.song.order.len() {
                        self.order_slot += 1;
                        let o = self.order_slot + 1;
                        let total = self.song.order.len();
                        let p = self.pattern_index() + 1;
                        self.set_msg_bi(format!("Order {o}/{total} · pattern {p}"), format!("顺序 {o}/{total} · Pattern {p}"));
                    }
                }
                KeyCode::Char('n') | KeyCode::Char('N') => {
                    if let Some(idx) = self.song.add_pattern() {
                        self.order_slot = self.song.order.len() - 1;
                        self.set_msg_bi(format!("Added empty pattern {}", idx + 1), format!("已新增空 Pattern {}", idx + 1));
                        self.sync_song();
                        self.record_history(
                            format!("Add pattern {}", idx + 1),
                            format!("新增空 Pattern {}", idx + 1),
                        );
                    } else {
                        self.set_err_bi("Pattern/order limit reached".into(), "已达 Pattern/顺序上限".into());
                    }
                }
                KeyCode::Char('d') | KeyCode::Char('D') => {
                    let p = self.pattern_index();
                    if let Some(idx) = self.song.duplicate_current_pattern(p) {
                        self.order_slot = self.song.order.len() - 1;
                        self.set_msg_bi(format!("Duplicated pattern → {}", idx + 1), format!("已复制 Pattern → {}", idx + 1));
                        self.sync_song();
                        self.record_history(
                            format!("Duplicate pattern → {}", idx + 1),
                            format!("复制 Pattern → {}", idx + 1),
                        );
                    } else {
                        self.set_err_bi("Pattern/order limit reached".into(), "已达 Pattern/顺序上限".into());
                    }
                }
                _ => {}
            }
            }
            return true;
        }

        if self.show_help {
            let count = tutorial::page_count(self.lang);
            match key.code {
                KeyCode::Esc | KeyCode::F(1) => self.show_help = false,
                KeyCode::Left => {
                    self.tutorial_page = if self.tutorial_page == 0 { count - 1 } else { self.tutorial_page - 1 };
                    self.tutorial_scroll = 0;
                }
                KeyCode::Right => {
                    self.tutorial_page = (self.tutorial_page + 1) % count.max(1);
                    self.tutorial_scroll = 0;
                }
                KeyCode::Up => self.tutorial_scroll = self.tutorial_scroll.saturating_sub(1),
                KeyCode::Down => self.tutorial_scroll = self.tutorial_scroll.saturating_add(1),
                KeyCode::PageUp => self.tutorial_scroll = self.tutorial_scroll.saturating_sub(10),
                KeyCode::PageDown => self.tutorial_scroll = self.tutorial_scroll.saturating_add(10),
                KeyCode::Home => self.tutorial_scroll = 0,
                KeyCode::End => self.tutorial_scroll = self.tutorial_scroll.saturating_add(99),
                KeyCode::Char(c) if c.is_ascii_digit() => {
                    let n = c.to_digit(10).unwrap_or(0) as usize;
                    if n >= 1 && n <= count {
                        self.tutorial_page = n - 1;
                        self.tutorial_scroll = 0;
                    }
                }
                _ => {}
            }
            return true;
        }

        match key.code {
            KeyCode::F(1) => {
                self.show_help = true;
                self.tutorial_page = 0;
                self.tutorial_scroll = 0;
                return true;
            }
            KeyCode::F(3) => {
                self.export_wav();
                return true;
            }
            KeyCode::F(4) => {
                self.export_mod();
                return true;
            }
            KeyCode::F(5) => {
                self.export_xm();
                return true;
            }
            KeyCode::F(6) => {
                self.export_it();
                return true;
            }
            KeyCode::F(7) => {
                self.export_vgm();
                return true;
            }
            KeyCode::F(8) => {
                self.export_mp3();
                return true;
            }
            KeyCode::F(9) => {
                self.lang.toggle();
                self.lang.save_preference();
                let l = self.lang.display().to_string();
                self.set_msg_bi(format!("Language: {l}"), format!("界面语言：{l}"));
                return true;
            }
            KeyCode::F(10) => {
                self.scope_mode = self.scope_mode.next();
                let name = self.scope_mode.label(self.lang).to_string();
                self.set_msg_bi(format!("Oscilloscope: {name}"), format!("示波器：{name}"));
                return true;
            }
            KeyCode::F(11) => {
                self.export_all();
                return true;
            }
            KeyCode::F(12) => {
                self.scope_fullscreen = !self.scope_fullscreen;
                if self.scope_fullscreen {
                    self.set_msg_bi("Fullscreen scopes: on (F12/Esc exit)".into(), "全屏示波器：开（F12/Esc 退出）".into());
                } else {
                    self.set_msg_bi("Fullscreen scopes: off".into(), "全屏示波器：关".into());
                }
                return true;
            }
            KeyCode::Char(' ') => {
                self.toggle_play();
                return true;
            }
            KeyCode::Char('l') | KeyCode::Char('L') => {
                self.song.loop_song = !self.song.loop_song;
                let on = self.song.loop_song;
                self.sync_song();
                if on {
                    self.record_history("Loop song: on", "整曲循环：开");
                } else {
                    self.record_history("Loop song: off", "整曲循环：关");
                }
                if on {
                    self.set_msg_bi("Loop song: on".into(), "整曲循环：开".into());
                } else {
                    self.set_msg_bi("Loop song: off".into(), "整曲循环：关".into());
                }
                return true;
            }
            KeyCode::Char('[') => {
                self.change_instrument(-1);
                return true;
            }
            KeyCode::Char(']') => {
                self.change_instrument(1);
                return true;
            }
            KeyCode::Char('8') => {
                self.octave = self.octave.saturating_sub(1).max(1);
                let o = self.octave;
                self.set_msg_bi(format!("Octave: {o}"), format!("八度：{o}"));
                return true;
            }
            KeyCode::Char('9') => {
                self.octave = (self.octave + 1).min(7);
                let o = self.octave;
                self.set_msg_bi(format!("Octave: {o}"), format!("八度：{o}"));
                return true;
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::Pattern => Focus::Control,
                    Focus::Control => Focus::History,
                    Focus::History => Focus::Pattern,
                };
                self.jianpu_accidental = 0;
                return true;
            }
            KeyCode::Esc => {
                if self.scope_fullscreen {
                    self.scope_fullscreen = false;
                    self.set_msg_bi("Fullscreen scopes: off".into(), "全屏示波器：关".into());
                } else {
                    self.audio.stop();
                    self.refresh_shared();
                    self.set_msg_bi("Stopped".into(), "已停止".into());
                }
                return true;
            }
            _ => {}
        }

        match self.focus {
            Focus::Pattern => {
                if self.last_info.playing && self.follow_playhead {
                    self.follow_playhead = false;
                }
                match key.code {
                    KeyCode::Up => self.cursor_row = self.cursor_row.saturating_sub(1),
                    KeyCode::Down => self.cursor_row = (self.cursor_row + 1).min(ROWS - 1),
                    KeyCode::Left => self.cursor_ch = self.cursor_ch.saturating_sub(1),
                    KeyCode::Right => self.cursor_ch = (self.cursor_ch + 1).min(CHANNELS - 1),
                    KeyCode::PageUp => self.cursor_row = self.cursor_row.saturating_sub(16),
                    KeyCode::PageDown => self.cursor_row = (self.cursor_row + 16).min(ROWS - 1),
                    KeyCode::Home => self.cursor_row = 0,
                    KeyCode::End => self.cursor_row = ROWS - 1,
                    KeyCode::Backspace => self.delete_note(),
                    KeyCode::Delete => self.clear_cell(),
                    KeyCode::Char('0') => self.note_off(),
                    KeyCode::Char('f') | KeyCode::Char('F') => {
                        self.jianpu_accidental = 0;
                        self.cycle_effect();
                    }
                    KeyCode::Char('#') if self.input_mode == InputMode::Jianpu => {
                        self.set_jianpu_accidental(1);
                    }
                    KeyCode::Char('b') | KeyCode::Char('B') if self.input_mode == InputMode::Jianpu => {
                        self.set_jianpu_accidental(-1);
                    }
                    KeyCode::Char(c) => {
                        if let Some(midi) = self.note_midi_for_key(c) {
                            self.enter_note(midi);
                        } else {
                            self.unmapped_note_key_hint(c);
                        }
                    }
                    _ => {}
                }
            }
            Focus::Control => match key.code {
                KeyCode::Up => {
                    self.control_row = if self.control_row == 0 { CONTROL_COUNT - 1 } else { self.control_row - 1 };
                }
                KeyCode::Down => self.control_row = (self.control_row + 1) % CONTROL_COUNT,
                KeyCode::Left => self.adjust_control(-1),
                KeyCode::Right => self.adjust_control(1),
                KeyCode::Home => self.control_row = 0,
                KeyCode::End => self.control_row = CONTROL_COUNT - 1,
                KeyCode::Char('#') if self.input_mode == InputMode::Jianpu => {
                    self.set_jianpu_accidental(1);
                }
                KeyCode::Char('b') | KeyCode::Char('B') if self.input_mode == InputMode::Jianpu => {
                    self.set_jianpu_accidental(-1);
                }
                KeyCode::Char(c) => {
                    if let Some(midi) = self.note_midi_for_key(c) {
                        let note = Cell {
                            note: CellNote::Note(midi),
                            ..Cell::default()
                        }
                        .note_text();
                        let muted = self.song.channel_is_muted(self.cursor_ch);
                        if muted {
                            self.set_msg_bi(
                                format!("Channel {} is muted; preview skipped (Tab to Pattern to edit)", self.cursor_ch + 1),
                                format!("通道 {} 已关闭，未试听（Tab 返回编曲输入）", self.cursor_ch + 1),
                            );
                        } else if !self.key_audition {
                            self.set_msg_bi(
                                format!("Key audition is off; key {note} preview skipped (Alt+P; Tab to Pattern to edit)"),
                                format!("按键发声已关闭，未试听 {note}（Alt+P 开启；Tab 返回编曲输入）"),
                            );
                        } else {
                            self.preview_note(midi);
                            self.set_msg_bi(
                                format!("Preview {note} · CH{} (Tab to Pattern to edit)", self.cursor_ch + 1),
                                format!("试听 {note} · CH{}（Tab 返回编曲输入）", self.cursor_ch + 1),
                            );
                        }
                    }
                }
                _ => {}
            },
            Focus::History => match key.code {
                KeyCode::Up => {
                    self.history_selected = self.history_selected.saturating_sub(1);
                }
                KeyCode::Down => {
                    let last = self.history.len().saturating_sub(1);
                    self.history_selected = (self.history_selected + 1).min(last);
                }
                KeyCode::PageUp => {
                    self.history_selected = self.history_selected.saturating_sub(10);
                }
                KeyCode::PageDown => {
                    let last = self.history.len().saturating_sub(1);
                    self.history_selected = (self.history_selected + 10).min(last);
                }
                KeyCode::Home => self.history_selected = 0,
                KeyCode::End => {
                    self.history_selected = self.history.len().saturating_sub(1);
                }
                KeyCode::Enter => {
                    self.apply_selected_history();
                }
                KeyCode::Char('0') => {
                    self.focus = Focus::Pattern;
                    self.note_off();
                }
                KeyCode::Char('f') | KeyCode::Char('F') => {
                    self.focus = Focus::Pattern;
                    self.cycle_effect();
                }
                KeyCode::Backspace => {
                    self.focus = Focus::Pattern;
                    self.delete_note();
                }
                KeyCode::Delete => {
                    self.focus = Focus::Pattern;
                    self.clear_cell();
                }
                KeyCode::Char('#') if self.input_mode == InputMode::Jianpu => {
                    self.focus = Focus::Pattern;
                    self.set_jianpu_accidental(1);
                }
                KeyCode::Char('b') | KeyCode::Char('B') if self.input_mode == InputMode::Jianpu => {
                    self.focus = Focus::Pattern;
                    self.set_jianpu_accidental(-1);
                }
                KeyCode::Char(c) => {
                    if let Some(midi) = self.note_midi_for_key(c) {
                        self.focus = Focus::Pattern;
                        if self.last_info.playing && self.follow_playhead {
                            self.follow_playhead = false;
                        }
                        self.enter_note(midi);
                    } else {
                        self.unmapped_note_key_hint(c);
                    }
                }
                _ => {}
            },
        }
        true
    }

    fn active_modal(&self) -> u8 {
        if self.file_prompt.is_some() {
            1
        } else if self.section_prompt.is_some() {
            2
        } else if self.show_sections {
            3
        } else if self.show_shortcuts {
            4
        } else if self.show_help {
            5
        } else {
            0
        }
    }

    fn draw_modal_panel(&mut self, frame: &mut Frame, area: Rect) {
        match self.active_modal() {
            1 => self.draw_prompt(frame, area),
            2 => self.draw_section_prompt(frame, area),
            3 => self.draw_sections(frame, area),
            4 => self.draw_shortcuts(frame, area),
            5 => self.draw_tutorial(frame, area),
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        let modal = self.active_modal();
        if self.scope_fullscreen && modal == 0 {
            self.draw_scopes(frame, area);
            return;
        }
        let width = area.width.max(1) as usize;
        let header_all = self.header_lines(width);
        let (hint_lines, msg_lines) = self.footer_lines(width);
        let max_header = area.height.saturating_sub(6).max(1) as usize;
        let header_h = header_all.len().clamp(1, max_header) as u16;
        let header_lines: Vec<Line> = header_all.into_iter().take(header_h as usize).collect();
        let mut footer_all = hint_lines;
        footer_all.extend(msg_lines);
        let max_footer = area.height.saturating_sub(header_h + 5).max(1) as usize;
        let footer_h = footer_all.len().clamp(1, max_footer) as u16;
        let footer_lines: Vec<Line> = footer_all.into_iter().take(footer_h as usize).collect();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(header_h), Constraint::Min(4), Constraint::Length(footer_h)])
            .split(area);
        frame.render_widget(Paragraph::new(header_lines), chunks[0]);
        let body = chunks[1];
        if body.width >= 100 {
            let ctrl_w = ((body.width as u32 * 30 + 50) / 100).clamp(36, 56) as u16;
            let pat_w = body.width.saturating_sub(ctrl_w);
            let outer = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(pat_w), Constraint::Length(ctrl_w)])
                .split(body);
            let left = outer[0];
            let scope_h = (((body.height as u32 * 20 + 50) / 100) as u16)
                .clamp(6, 10)
                .min(body.height.saturating_sub(8).max(1));
            let jianpu_h = (((body.height as u32 * 25 + 50) / 100) as u16)
                .clamp(7, 12)
                .min(body.height.saturating_sub(scope_h + 6).max(1));
            let pattern_h = body.height.saturating_sub(scope_h + jianpu_h).max(1);
            let left_rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(scope_h),
                    Constraint::Length(pattern_h),
                    Constraint::Length(jianpu_h),
                ])
                .split(left);
            let inner_w = left.width.saturating_sub(2) as usize;
            let channel_cols = self.channel_columns(inner_w);
            self.draw_main_scopes(frame, left_rows[0], channel_cols);
            if modal != 0 {
                self.draw_modal_panel(frame, left_rows[1]);
            } else {
                self.draw_pattern(frame, left_rows[1], channel_cols);
            }
            self.draw_jianpu(frame, left_rows[2], channel_cols);

            let max_controls = body.height.saturating_sub(4).max(1);
            let controls_h = (((body.height as u32 * 24 + 50) / 100) as u16)
                .clamp(6, 14)
                .min(max_controls);
            let rem = body.height.saturating_sub(controls_h);
            let history_h = (((rem as u32 * 26 + 50) / 100) as u16)
                .clamp(5, 10)
                .min(rem.max(1));
            let hardware_h = rem.saturating_sub(history_h).max(1);
            let right = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(hardware_h),
                    Constraint::Length(controls_h),
                    Constraint::Length(history_h),
                ])
                .split(outer[1]);
            self.draw_hardware(frame, right[0]);
            self.draw_controls(frame, right[1]);
            self.draw_history(frame, right[2]);
        } else {
            let history_h = (((body.height as u32 * 15 + 50) / 100) as u16)
                .clamp(5, 8)
                .min(body.height);
            let scope_h = (((body.height as u32 * 13 + 50) / 100) as u16)
                .clamp(5, 8)
                .min(body.height.saturating_sub(history_h + 4).max(1));
            let jianpu_h = (((body.height as u32 * 13 + 50) / 100) as u16)
                .clamp(5, 8)
                .min(body.height.saturating_sub(history_h + scope_h + 4).max(1));
            let remaining = body.height.saturating_sub(history_h + scope_h + jianpu_h);
            let pattern_h = ((remaining as u32 * 55 + 50) / 100) as u16;
            let pattern_h = pattern_h.max(1).min(remaining.saturating_sub(2).max(1));
            let rest = remaining.saturating_sub(pattern_h);
            let hardware_h = ((rest as u32 * 40 + 50) / 100) as u16;
            let controls_h = rest.saturating_sub(hardware_h);
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(scope_h),
                    Constraint::Length(pattern_h),
                    Constraint::Length(jianpu_h),
                    Constraint::Length(hardware_h),
                    Constraint::Length(controls_h),
                    Constraint::Length(history_h),
                ])
                .split(body);
            let inner_w = body.width.saturating_sub(2) as usize;
            let channel_cols = self.channel_columns(inner_w);
            self.draw_main_scopes(frame, rows[0], channel_cols);
            if modal != 0 {
                self.draw_modal_panel(frame, rows[1]);
            } else {
                self.draw_pattern(frame, rows[1], channel_cols);
            }
            self.draw_jianpu(frame, rows[2], channel_cols);
            self.draw_hardware(frame, rows[3]);
            self.draw_controls(frame, rows[4]);
            self.draw_history(frame, rows[5]);
        }
        frame.render_widget(Paragraph::new(footer_lines), chunks[2]);
    }

    fn header_lines(&self, width: usize) -> Vec<Line<'static>> {
        wrap_styled_spans(self.header_spans(), width.max(1))
    }

    fn header_spans(&self) -> Vec<Span<'static>> {
        let theme = self.theme;
        let muted = theme.muted_style();
        let playing = self.last_info.playing;
        let zh = self.lang.is_zh();
        let sep = || Span::styled("  ·  ", muted);
        let mut spans: Vec<Span<'static>> = Vec::new();
        spans.push(Span::styled(" RKT ", theme.accent_style()));
        spans.push(Span::styled("RUST-KEYGEN-TUI 0.5.0", muted));
        spans.push(sep());
        spans.push(Span::styled(
            self.song.title.clone(),
            theme.text_style().add_modifier(Modifier::BOLD),
        ));
        spans.push(sep());
        let pat_idx_hdr = self.pattern_index();
        let cur_row_hdr = self.cursor_row.min(ROWS - 1);
        let row_override_hdr = self
            .song
            .patterns
            .get(pat_idx_hdr)
            .and_then(|p| p.row_speed(cur_row_hdr));
        let sec_override_hdr = self.song.section_speed_at(self.order_slot);
        let (spd_text, spd_active) = if let Some(sp) = row_override_hdr {
            (format!("SPD {sp} ({})", self.tr("ROW", "行")), true)
        } else if let Some(sp) = sec_override_hdr {
            (format!("SPD {sp} ({})", self.tr("SECTION", "章节")), true)
        } else {
            (format!("SPD {}", self.song.speed), false)
        };
        spans.push(Span::styled(format!("BPM {}  ", self.song.bpm), muted));
        spans.push(Span::styled(
            spd_text,
            if spd_active { theme.tab_selected_style() } else { muted },
        ));
        spans.push(Span::styled(
            format!(
                "  INST {:02}/{:02}  OCT {}",
                self.current_inst + 1,
                self.song.instruments.len().max(1),
                self.octave
            ),
            muted,
        ));
        let global_label = self
            .song
            .global_engine
            .map(|s| s.label_in(zh))
            .unwrap_or(self.tr("follow instruments", "跟随乐器"));
        spans.push(sep());
        spans.push(Span::styled(
            format!("{} {}", self.tr("ENGINE", "引擎"), global_label),
            if self.song.global_engine.is_some() {
                theme.tab_selected_style()
            } else {
                muted
            },
        ));
        let overridden: Vec<String> = self
            .song
            .channel_engines
            .iter()
            .enumerate()
            .filter_map(|(i, eng)| eng.map(|_| format!("CH{}", i + 1)))
            .collect();
        if !overridden.is_empty() {
            spans.push(sep());
            spans.push(Span::styled(
                format!("{} {}", self.tr("CH ENG", "通道引擎"), overridden.join(",")),
                theme.tab_selected_style(),
            ));
        }
        let muted_list: Vec<String> = self
            .song
            .channel_muted
            .iter()
            .enumerate()
            .filter_map(|(i, muted)| muted.then(|| format!("CH{}", i + 1)))
            .collect();
        if !muted_list.is_empty() {
            spans.push(sep());
            spans.push(Span::styled(
                format!("{} {}", self.tr("MUTED", "关闭通道"), muted_list.join(",")),
                theme.red_highlight_style(),
            ));
        }
        spans.push(sep());
        spans.push(Span::styled(
            self.lang.display().to_string(),
            if self.lang != self.initial_lang {
                theme.tab_selected_style()
            } else {
                muted
            },
        ));
        spans.push(sep());
        spans.push(Span::styled(
            self.input_mode.label(self.lang).to_string(),
            if self.input_mode == InputMode::Jianpu {
                theme.tab_selected_style()
            } else {
                muted
            },
        ));
        spans.push(sep());
        spans.push(Span::styled(
            format!(
                "{} {}",
                self.tr("KEY SOUND", "按键发声"),
                if self.key_audition { self.tr("on", "开") } else { self.tr("off", "关") }
            ),
            if self.key_audition {
                theme.tab_selected_style()
            } else {
                muted
            },
        ));
        spans.push(sep());
        let play_text = if playing {
            format!(
                " ▶ {} {}/{} row {:02} ",
                self.tr("PLAY", "播放"),
                self.last_info.order_pos + 1,
                self.song.order.len(),
                self.last_info.row + 1
            )
        } else {
            format!(" ■ {} ", self.tr("STOP", "停止"))
        };
        spans.push(Span::styled(
            play_text,
            if playing { theme.tab_selected_style() } else { muted },
        ));
        spans.push(sep());
        spans.push(Span::styled(
            format!(
                "{} {:02}/{:02}  Pattern {:02}/{:02}",
                self.tr("ORDER", "顺序"),
                self.order_slot + 1,
                self.song.order.len(),
                self.pattern_index() + 1,
                self.song.patterns.len()
            ),
            muted,
        ));
        spans.push(sep());
        spans.push(Span::styled(
            format!(
                "{} {}",
                self.tr("LOOP", "循环"),
                if self.song.loop_song { self.tr("on", "开") } else { self.tr("off", "关") }
            ),
            if self.song.loop_song {
                theme.tab_selected_style()
            } else {
                muted
            },
        ));
        spans.push(sep());
        spans.push(Span::styled(
            format!("{} {}", self.tr("SCOPE", "示波器"), self.scope_mode.label(self.lang)),
            if self.scope_mode != ScopeMode::All {
                theme.tab_selected_style()
            } else {
                muted
            },
        ));
        if let Some(sec) = self.song.sections.iter().find(|s| s.order == self.order_slot) {
            spans.push(sep());
            spans.push(Span::styled(format!("§ {}", sec.name), theme.accent_style()));
            let rows = sec.rows.clamp(1, MAX_SECTION_ROWS as u16);
            if rows != ROWS as u16 {
                let suffix = if rows as usize > ROWS { " (循环)" } else { "" };
                let suffix_en = if rows as usize > ROWS { " (loop)" } else { "" };
                spans.push(sep());
                spans.push(Span::styled(
                    format!(
                        "{} {}{}",
                        self.tr("SECTION ROWS", "章节行数"),
                        rows,
                        if self.lang.is_zh() { suffix } else { suffix_en }
                    ),
                    theme.tab_selected_style(),
                ));
            }
        }
        spans.push(sep());
        spans.push(Span::styled(format!("{}: ", self.tr("FORMAT", "格式")), muted));
        let format_label = self
            .file_format
            .map(|f| f.label())
            .unwrap_or(self.tr("NEW", "新建"));
        spans.push(Span::styled(format_label.to_string(), theme.accent_style()));
        spans.push(sep());
        spans.push(Span::styled(format!("{}: ", self.tr("SIZE", "大小")), muted));
        spans.push(Span::styled(format_size(self.file_size), theme.ok_style()));
        if self.dirty {
            let modified_chs: Vec<String> = (0..CHANNELS)
                .filter(|ch| self.channel_modified(*ch))
                .map(|ch| format!("CH{}", ch + 1))
                .collect();
            let text = if modified_chs.is_empty() {
                self.tr(" · modified *", " · 已修改 *").to_string()
            } else {
                format!(
                    " · {} {} *",
                    self.tr("modified", "已修改"),
                    modified_chs.join(",")
                )
            };
            spans.push(Span::styled(text, theme.yellow_highlight_style()));
        }
        spans.push(sep());
        spans.push(Span::styled(format!("{}: ", self.tr("FILE", "文件")), muted));
        let path_text = self
            .current_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| self.tr("(unsaved)", "(未保存)").to_string());
        spans.push(Span::styled(path_text, theme.text_style()));
        spans
    }




    fn draw_pattern(&mut self, frame: &mut Frame, area: Rect, cols: ChannelCols) {
        let theme = self.theme;
        let pat_idx = self.pattern_index();
        let focused = self.focus == Focus::Pattern;
        let ch_range = format!(
            "CH {}-{}/{}",
            self.channel_scroll + 1,
            self.channel_scroll + cols.vis_ch,
            CHANNELS
        );
        let title = if area.width < 68 {
            format!(
                " {} {:02}/{:02} · {} ",
                self.tr("PAT", "编曲"),
                pat_idx + 1,
                self.song.patterns.len(),
                ch_range
            )
        } else {
            format!(
                " {} · Pattern {:02}/{:02} · Order {:02}/{:02} · {} · {} ",
                self.tr("TRACKER", "编曲"),
                pat_idx + 1,
                self.song.patterns.len(),
                self.order_slot + 1,
                self.song.order.len(),
                ch_range,
                if focused { self.tr("EDIT", "编辑") } else { self.tr("VIEW", "查看") }
            )
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(title, theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let width = inner.width as usize;
        let visible_rows = inner.height.saturating_sub(4) as usize;
        if visible_rows > 0 {
            let max_scroll = ROWS.saturating_sub(visible_rows);
            let playing_here = self.last_info.playing && self.last_info.order_pos == self.order_slot;
            if playing_here && self.follow_playhead {
                let pr = self.last_info.row.min(ROWS - 1);
                self.cursor_row = pr;
                self.pattern_scroll = pr.saturating_sub(visible_rows / 2).min(max_scroll);
            } else {
                if self.cursor_row < self.pattern_scroll {
                    self.pattern_scroll = self.cursor_row;
                } else if self.cursor_row >= self.pattern_scroll + visible_rows {
                    self.pattern_scroll = self.cursor_row + 1 - visible_rows;
                }
                if self.pattern_scroll > max_scroll {
                    self.pattern_scroll = max_scroll;
                }
            }
        }
        let zh = self.lang.is_zh();
        let row_now = if self.last_info.playing && self.last_info.order_pos == self.order_slot {
            self.last_info.row.min(ROWS - 1)
        } else {
            self.cursor_row.min(ROWS - 1)
        };
        let speed = self.song.speed_at(self.order_slot, row_now);
        let empty_inst = Instrument::new("empty", SynthType::Pulse);
        let mut engine_vals: Vec<&'static str> = Vec::with_capacity(CHANNELS);
        let mut inst_vals: Vec<String> = Vec::with_capacity(CHANNELS);
        for ch in 0..CHANNELS {
            let (_, _, inst_idx) = self.channel_display_state(pat_idx, row_now, ch);
            let inst = inst_idx
                .and_then(|i| self.song.instruments.get(i))
                .unwrap_or(&empty_inst);
            let eff = self.song.effective_engine(ch, inst.synth);
            engine_vals.push(engine_short_label(eff, zh));
            inst_vals.push(format!(
                "{:02} {}",
                inst_idx.map(|i| i + 1).unwrap_or(0),
                inst.name
            ));
        }
        let header_labels = [
            self.tr("CHANNEL", "通道"),
            self.tr("ENGINE", "引擎"),
            self.tr("INST", "乐器"),
            self.tr("SPD", "行速"),
        ];
        let speed_unit = self.tr("ticks/row", "ticks/行");
        let mut out_lines: Vec<Line> = Vec::with_capacity(4 + visible_rows);
        for (line_idx, label) in header_labels.iter().enumerate() {
            let mut spans: Vec<Span> = vec![Span::styled(
                fit_text_padded(&format!(" {label} "), cols.prefix_w),
                theme.muted_style(),
            )];
            for slot in 0..cols.vis_ch {
                let ch = self.channel_scroll + slot;
                if ch >= CHANNELS {
                    break;
                }
                let (value, style) = match line_idx {
                    0 => {
                        let modified = self.channel_modified(ch);
                        let muted = self.song.channel_is_muted(ch);
                        let style = if muted {
                            theme.red_highlight_style()
                        } else if modified {
                            theme.yellow_highlight_style()
                        } else if focused && ch == self.cursor_ch {
                            theme.tab_selected_style()
                        } else {
                            theme.muted_style()
                        };
                        (format!("CH{}", ch + 1), style)
                    }
                    1 => (engine_vals[ch].to_string(), theme.text_style()),
                    2 => (inst_vals[ch].clone(), theme.text_style()),
                    _ => (
                        format!("{} {}", speed, speed_unit),
                        theme.text_style(),
                    ),
                };
                spans.push(Span::styled(center_text(&value, cols.cell_w), style));
                if slot + 1 < cols.vis_ch {
                    spans.push(Span::styled(cols.sep_text, theme.border_style()));
                }
            }
            out_lines.push(Line::from(spans));
        }
        let pattern = &self.song.patterns[pat_idx];
        let row_used = cols.prefix_w
            + cols.vis_ch * cols.cell_w
            + cols.vis_ch.saturating_sub(1) * cols.sep_w;
        for v in 0..visible_rows {
            let row = self.pattern_scroll + v;
            if row >= ROWS {
                break;
            }
            let playhead = self.last_info.playing
                && self.last_info.order_pos == self.order_slot
                && self.last_info.row == row;
            let cursor_row = row == self.cursor_row;
            let row_current = playhead || cursor_row;
            let row_bg = if row_current { Some(theme.selected_bg) } else { None };
            let marker = if playhead {
                ">"
            } else if cursor_row {
                "·"
            } else {
                " "
            };
            let oct = self.octave;
            let prefix = if cols.compact {
                format!("{}{:02} o{}", marker, row, oct)
            } else {
                format!("{}{:02} O{}  ", marker, row, oct)
            };
            let prefix_style = if row_current {
                theme.selected_bold_style()
            } else {
                theme.muted_style()
            };
            let prefix_style = if let Some(bg) = row_bg {
                prefix_style.bg(bg)
            } else {
                prefix_style
            };
            let mut spans: Vec<Span> = vec![Span::styled(prefix, prefix_style)];
            for slot in 0..cols.vis_ch {
                let ch = self.channel_scroll + slot;
                if ch >= CHANNELS {
                    break;
                }
                let cell = pattern
                    .rows
                    .get(row)
                    .and_then(|r| r.get(ch))
                    .copied()
                    .unwrap_or_default();
                let selected =
                    self.focus == Focus::Pattern && row == self.cursor_row && ch == self.cursor_ch;
                push_cell_spans(
                    &mut spans,
                    cell,
                    cols.cell_w,
                    cols.compact,
                    selected,
                    &theme,
                    row_bg,
                );
                if slot + 1 < cols.vis_ch {
                    let sep_style = if row_current {
                        theme.border_style().bg(theme.selected_bg)
                    } else {
                        theme.border_style()
                    };
                    spans.push(Span::styled(cols.sep_text, sep_style));
                }
            }
            if row_current && row_used < width {
                let fill_style = theme.text_style().bg(theme.selected_bg);
                spans.push(Span::styled(" ".repeat(width - row_used), fill_style));
            }
            out_lines.push(Line::from(spans));
        }
        frame.render_widget(Paragraph::new(out_lines), inner);
    }

    fn draw_main_scopes(&self, frame: &mut Frame, area: Rect, cols: ChannelCols) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme;
        let mode_label = self.scope_mode.label(self.lang);
        let mode_style = if self.scope_mode != ScopeMode::All {
            theme.tab_selected_style()
        } else {
            theme.title_style()
        };
        let title = Line::from(vec![
            Span::styled(format!(" {} · ", self.tr("OSCILLOSCOPE", "示波器")), theme.title_style()),
            Span::styled(mode_label, mode_style),
            Span::styled(" · F10 ", theme.title_style()),
        ]);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(title);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        if self.scope_mode == ScopeMode::Mix {
            let hint = if self.last_info.playing {
                None
            } else {
                Some(self.tr("press SPACE to play · live waveform", "按空格播放 · 实时波形"))
            };
            draw_scope_canvas(frame, inner, &theme, &self.scope_mix, theme.accent, hint);
            return;
        }
        let label_y = inner.y;
        let plot_y = inner.y + 1;
        let plot_h = inner.height.saturating_sub(1);
        for slot in 0..cols.vis_ch {
            let ch = self.channel_scroll + slot;
            if ch >= CHANNELS {
                break;
            }
            let muted = self.song.channel_is_muted(ch);
            let active = self.channel_is_active(ch) && !muted;
            let show = self.scope_mode == ScopeMode::All || active;
            let x = inner.x + cols.prefix_w as u16 + (slot * (cols.cell_w + cols.sep_w)) as u16;
            if show {
                let mark = if muted {
                    "×"
                } else if active {
                    "●"
                } else {
                    "○"
                };
                let label = format!("CH{} {}", ch + 1, mark);
                let label_style = if muted {
                    theme.red_highlight_style()
                } else if active {
                    theme.selected_style()
                } else {
                    theme.muted_style()
                };
                frame.render_widget(
                    Paragraph::new(Line::from(Span::styled(
                        center_text(&label, cols.cell_w),
                        label_style,
                    ))),
                    Rect::new(x, label_y, cols.cell_w as u16, 1),
                );
                if plot_h > 0 {
                    draw_scope_canvas(
                        frame,
                        Rect::new(x, plot_y, cols.cell_w as u16, plot_h),
                        &theme,
                        &self.scope_channels[ch],
                        theme.accent,
                        None,
                    );
                }
            }
            if slot + 1 < cols.vis_ch && cols.sep_w > 0 {
                let sep_x = x + cols.cell_w as u16;
                let lines: Vec<Line> = (0..inner.height)
                    .map(|_| Line::from(Span::styled("│", theme.border_style())))
                    .collect();
                frame.render_widget(
                    Paragraph::new(lines),
                    Rect::new(sep_x, inner.y, 1, inner.height),
                );
            }
        }
    }


    fn channel_is_active(&self, ch: usize) -> bool {
        self.active_channels[ch]
    }

    fn draw_scopes(&self, frame: &mut Frame, area: Rect) {
        let theme = self.theme;
        let playing = self.last_info.playing;
        let mode_label = self.scope_mode.label(self.lang);
        let hint_key = if self.scope_fullscreen {
            self.tr("F12/Esc exit", "F12/Esc 退出")
        } else {
            "F10"
        };
        let title_line = Line::from(vec![
            Span::styled(
                format!(" {} · ", self.tr("OSCILLOSCOPE", "示波器")),
                theme.title_style(),
            ),
            Span::styled(
                mode_label,
                if self.scope_mode != ScopeMode::All {
                    theme.tab_selected_style()
                } else {
                    theme.title_style()
                },
            ),
            Span::styled(
                format!(
                    " · {} · {} ",
                    if playing { self.tr("LIVE", "实时") } else { self.tr("idle", "空闲") },
                    hint_key
                ),
                theme.title_style(),
            ),
        ]);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(title_line);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        match self.scope_mode {
            ScopeMode::Mix => {
                let hint = if playing {
                    self.tr("waiting for samples...", "等待采样...")
                } else {
                    self.tr("press SPACE to play · live waveform", "按空格播放 · 实时波形")
                };
                draw_scope_canvas(
                    frame,
                    inner,
                    &theme,
                    &self.scope_mix,
                    theme.accent,
                    Some(hint),
                );
            }
            ScopeMode::All => {
                let channels: Vec<usize> = (0..CHANNELS).collect();
                self.draw_scope_grid(frame, inner, &channels, playing);
            }
            ScopeMode::Active => {
                let active: Vec<usize> = (0..CHANNELS).filter(|&i| self.channel_is_active(i)).collect();
                if active.is_empty() {
                    let hint = self.tr("no active channels · press SPACE to play", "暂无活动通道 · 按空格播放");
                    frame.render_widget(
                        Paragraph::new(hint)
                            .style(theme.muted_style())
                            .alignment(Alignment::Center),
                        Rect::new(inner.x, inner.y + inner.height / 2, inner.width, 1),
                    );
                } else {
                    self.draw_scope_grid(frame, inner, &active, playing);
                }
            }
        }
    }

    fn draw_scope_grid(&self, frame: &mut Frame, inner: Rect, channels: &[usize], playing: bool) {
        if channels.is_empty() {
            return;
        }
        let theme = self.theme;
        let cols = if self.scope_fullscreen {
            1
        } else if channels.len() > 1 && inner.width >= 34 {
            2
        } else {
            1
        };
        let rows = (channels.len() + cols - 1) / cols;
        let row_constraints: Vec<Constraint> = (0..rows).map(|_| Constraint::Ratio(1, rows as u32)).collect();
        let row_rects = Layout::default()
            .direction(Direction::Vertical)
            .constraints(row_constraints)
            .split(inner);
        let col_constraints: Vec<Constraint> = (0..cols).map(|_| Constraint::Ratio(1, cols as u32)).collect();
        for (idx, &ch) in channels.iter().enumerate() {
            let r = idx / cols;
            let c = idx % cols;
            let Some(&row_rect) = row_rects.get(r) else { continue; };
            let col_rects = Layout::default()
                .direction(Direction::Horizontal)
                .constraints(col_constraints.clone())
                .split(row_rect);
            let cell = col_rects.get(c).copied().unwrap_or(row_rect);
            let muted = self.song.channel_is_muted(ch);
            let active = self.channel_is_active(ch) && !muted;
            draw_channel_cell(
                frame,
                cell,
                &theme,
                ch,
                &self.scope_channels[ch],
                active,
                muted,
                playing,
            );
        }
    }


    fn control_rows(&self) -> Vec<(String, String, bool)> {
        let empty_inst = Instrument::new("empty", SynthType::Pulse);
        let inst = self
            .song
            .instruments
            .get(self.current_inst)
            .unwrap_or(&empty_inst);
        let synth = inst.synth;
        let pulse_like = matches!(
            synth,
            SynthType::Pulse
                | SynthType::GameBoyPulse
                | SynthType::NesPulse
                | SynthType::SidPulse
        );
        let fm_like = matches!(synth, SynthType::Fm | SynthType::Opl2);
        let opl = synth == SynthType::Opl2;
        let zh = self.lang.is_zh();
        let synth_label = synth.label_in(zh);
        let wave_idx = (inst.opl_wave & 3) as usize;
        let wave_name = if zh { OPL_WAVE_NAMES[wave_idx].1 } else { OPL_WAVE_NAMES[wave_idx].0 };
        let mut rows = vec![
            (self.tr("BPM", "BPM").into(), format!("{} BPM", self.song.bpm), true),
            (self.tr("Speed (ticks/row)", "速度 (ticks/行)").into(), format!("{}", self.song.speed), true),
            (
                self.tr("Octave", "八度").into(),
                format!(
                    "{} ({} MIDI {})",
                    self.octave,
                    if zh { "中央 C 基准" } else { "C-4" },
                    12 * (self.octave as u16 + 1)
                ),
                true,
            ),
            (
                self.tr("Instrument", "乐器").into(),
                format!("{:02}/{:02} {}", self.current_inst + 1, self.song.instruments.len().max(1), inst.name),
                true,
            ),
            (self.tr("Synth engine", "合成引擎").into(), synth_label.into(), true),
            (self.tr("Pulse duty / width", "脉冲占空比 / 脉宽").into(), format!("{:.1}%", inst.duty * 100.0), pulse_like),
            (self.tr("Attack", "起音 Attack").into(), format!("{} ms", inst.attack_ms), true),
            (self.tr("Decay", "衰减 Decay").into(), format!("{} ms", inst.decay_ms), true),
            (self.tr("Sustain", "延音 Sustain").into(), format!("{:.2}", inst.sustain), true),
            (self.tr("Release", "释音 Release").into(), format!("{} ms", inst.release_ms), true),
            (self.tr("Volume", "音量").into(), format!("{}/15", inst.volume), true),
            (self.tr("FM ratio", "FM 倍率").into(), format!("{:.1}x", inst.fm_ratio), fm_like),
            (self.tr("FM index", "FM 调制深度").into(), format!("{:.1}", inst.fm_index), fm_like),
            (self.tr("FM feedback", "FM 反馈").into(), format!("{}", inst.fm_feedback), fm_like),
            (self.tr("OPL2 waveform", "OPL2 波形").into(), format!("{} ({wave_name})", inst.opl_wave & 3), opl),
            (
                self.tr("Key audition", "按键发声").into(),
                if self.key_audition { self.tr("on", "开") } else { self.tr("off", "关") }.to_string(),
                true,
            ),
        ];
        rows.push((
            self.tr("Global engine", "全局引擎").into(),
            self.engine_override_text(self.song.global_engine, false),
            true,
        ));
        for ch in 0..CHANNELS {
            rows.push((
                format!("{} {} {}", self.tr("Channel", "通道"), ch + 1, self.tr("engine", "引擎")),
                self.engine_override_text(self.song.channel_engines[ch], true),
                true,
            ));
        }
        for ch in 0..CHANNELS {
            rows.push((
                format!("{} {} {}", self.tr("Channel", "通道"), ch + 1, self.tr("mute", "关闭")),
                if self.song.channel_is_muted(ch) {
                    self.tr("on", "开")
                } else {
                    self.tr("off", "关")
                }
                .to_string(),
                true,
            ));
        }
        let pat_idx = self.pattern_index();
        let row = self.cursor_row.min(ROWS - 1);
        let row_override = self.song.patterns.get(pat_idx).and_then(|p| p.row_speed(row));
        let row_effective = self.song.speed_at(self.order_slot, row);
        let row_value = match row_override {
            Some(sp) => format!("{sp} ticks/row"),
            None => format!(
                "{} ({row_effective})",
                self.tr("follow section / global", "跟随章节 / 全局")
            ),
        };
        rows.push((
            self.tr("Row speed", "当前行速度").into(),
            row_value,
            true,
        ));
        let has_section = self.current_section_index().is_some();
        let sec_value = if has_section {
            match self.song.section_speed_at(self.order_slot) {
                Some(sp) => format!("{sp} ticks/row"),
                None => format!(
                    "{} ({})",
                    self.tr("follow global", "跟随全局"),
                    self.song.speed
                ),
            }
        } else {
            self.tr("no section", "无章节").into()
        };
        rows.push((
            self.tr("Section speed", "当前章节速度").into(),
            sec_value,
            has_section,
        ));
        let sec_rows_value = if has_section {
            format!(
                "{}/{}",
                self.song.section_rows_at(self.order_slot),
                MAX_SECTION_ROWS
            )
        } else {
            self.tr("no section", "无章节").into()
        };
        rows.push((
            self.tr("Section rows", "当前章节行数").into(),
            sec_rows_value,
            has_section,
        ));
        rows
    }


    fn draw_controls(&mut self, frame: &mut Frame, area: Rect) {
        let theme = self.theme;
        let focused = self.focus == Focus::Control;
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(
                format!(
                    " {} · {} · [Tab] {} ",
                    self.tr("SONG & INSTRUMENT", "歌曲与乐器"),
                    if focused { self.tr("EDIT", "编辑") } else { self.tr("VIEW", "查看") },
                    self.tr("switch", "切换")
                ),
                theme.title_style(),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let visible = inner.height as usize;
        if self.control_row < self.control_scroll {
            self.control_scroll = self.control_row;
        } else if self.control_row >= self.control_scroll + visible {
            self.control_scroll = self.control_row + 1 - visible;
        }
        let max_scroll = CONTROL_COUNT.saturating_sub(visible);
        if self.control_scroll > max_scroll {
            self.control_scroll = max_scroll;
        }
        let rows = self.control_rows();
        let wide = inner.width >= 52;
        let label_w: usize = if wide { 22 } else { ((inner.width / 2) as usize).max(8) };
        let mut lines: Vec<Line> = Vec::new();
        for v in 0..visible {
            let idx = self.control_scroll + v;
            if idx >= rows.len() {
                break;
            }
            let selected = focused && idx == self.control_row;
            let (label, value, enabled) = &rows[idx];
            if selected {
                let st = theme.selected_bold_style();
                lines.push(Line::from(vec![
                    Span::styled(" ▸ ", st),
                    Span::styled(format!("{:<label_w$} ", label), st),
                    Span::styled(value.clone(), st),
                ]));
            } else {
                let label_style = if *enabled { theme.muted_style() } else { theme.border_style() };
                let value_style = if *enabled { theme.text_style() } else { theme.border_style() };
                lines.push(Line::from(vec![
                    Span::styled("   ", theme.text_style()),
                    Span::styled(format!("{:<label_w$} ", label), label_style),
                    Span::styled(value.clone(), value_style),
                ]));
            }
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }


    fn footer_lines(&self, width: usize) -> (Vec<Line<'static>>, Vec<Line<'static>>) {
        let w = width.max(1);
        let hints = wrap_styled_spans(self.footer_hint_spans(), w);
        let theme = self.theme;
        let msg_style = if self.message_is_error {
            theme.error_style().add_modifier(Modifier::BOLD)
        } else {
            theme.ok_style()
        };
        let msgs = wrap_styled_spans(
            vec![Span::styled(format!(" {}", self.message), msg_style)],
            w,
        )
        .into_iter()
        .take(2)
        .collect();
        (hints, msgs)
    }

    fn channel_display_state(&self, pat_idx: usize, row: usize, ch: usize) -> (Cell, Option<u8>, Option<usize>) {
        let pattern = self.song.patterns.get(pat_idx);
        let mut found: Option<Cell> = None;
        if let Some(p) = pattern {
            let row = row.min(ROWS - 1);
            for r in (0..=row).rev() {
                let cell = p.rows.get(r).and_then(|r| r.get(ch)).copied().unwrap_or_default();
                if cell.note != CellNote::Empty || cell.inst.is_some() {
                    found = Some(cell);
                    break;
                }
            }
            if found.is_none() {
                for r in ((row + 1).min(ROWS - 1)..ROWS).rev() {
                    let cell = p.rows.get(r).and_then(|r| r.get(ch)).copied().unwrap_or_default();
                    if cell.note != CellNote::Empty || cell.inst.is_some() {
                        found = Some(cell);
                        break;
                    }
                }
            }
        }
        let cell = found.unwrap_or_default();
        let note_opt = match cell.note {
            CellNote::Note(m) => Some(m),
            _ => None,
        };
        let inst_idx = if let Some(i) = cell.inst {
            let i = i as usize;
            if i < self.song.instruments.len() { Some(i) } else { None }
        } else if note_opt.is_some() {
            if self.song.instruments.is_empty() { None } else { Some(0) }
        } else if self.song.instruments.is_empty() {
            None
        } else {
            Some(self.current_inst.min(self.song.instruments.len() - 1))
        };
        (cell, note_opt, inst_idx)
    }

    fn draw_hardware(&self, frame: &mut Frame, area: Rect) {
        if area.height == 0 || area.width == 0 {
            return;
        }
        let theme = self.theme;
        let zh = self.lang.is_zh();
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(
                format!(
                    " {} · {} ",
                    self.tr("CHANNEL HW & CODES", "通道硬件与编码"),
                    self.tr("engine · registers · cell bytes", "引擎 · 寄存器 · 格子编码")
                ),
                theme.title_style(),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let pat_idx = self.pattern_index();
        let row = if self.last_info.playing && self.last_info.order_pos == self.order_slot {
            self.last_info.row.min(ROWS - 1)
        } else {
            self.cursor_row.min(ROWS - 1)
        };
        let two_lines = inner.height >= (CHANNELS as u16) * 2;
        let mut lines: Vec<Line> = Vec::new();
        for ch in 0..CHANNELS {
            if lines.len() >= inner.height as usize {
                break;
            }
            let (cell, note_opt, inst_idx) = self.channel_display_state(pat_idx, row, ch);
            let muted = self.song.channel_is_muted(ch);
            let active = self.channel_is_active(ch) && !muted;
            let mark = if muted {
                "×"
            } else if active {
                "●"
            } else {
                "○"
            };
            let marker_style = if muted {
                theme.red_highlight_style()
            } else if active {
                theme.selected_style()
            } else {
                theme.muted_style()
            };
            let inst = inst_idx.and_then(|i| self.song.instruments.get(i));
            let effective_synth = inst.map(|i| self.song.effective_engine(ch, i.synth));
            let hw_label = effective_synth
                .map(|s| s.label_in(zh))
                .unwrap_or("—");
            let inst_name = inst.map(|i| i.name.as_str()).unwrap_or("—");
            let hw_code = match (inst, effective_synth) {
                (Some(i), Some(s)) => hardware_code(i, note_opt, s),
                _ => "—".into(),
            };
            let cell_code = encode_cell(cell);
            let note_text = if note_opt.is_some() {
                cell.note_text()
            } else if matches!(cell.note, CellNote::Off) {
                "OFF".into()
            } else {
                "—".into()
            };
            let width = inner.width as usize;
            let prefix = format!(" CH{} {} ", ch + 1, mark);
            let prefix_w = text_display_width(&prefix);
            if two_lines {
                let note_label = format!("{} {}", self.tr("NOTE", "音符"), note_text);
                let full_line1 =
                    format!("{prefix}{hw_label} · {inst_name} · {note_label}");
                let show_note = text_display_width(&full_line1) <= width;
                let mut spans1 = vec![
                    Span::styled(format!(" CH{} {} ", ch + 1, mark), marker_style),
                    Span::styled(hw_label.to_string(), theme.title_style()),
                    Span::styled(format!(" · {inst_name}"), theme.text_style()),
                ];
                if show_note {
                    spans1.push(Span::styled(
                        format!(" · {note_label}"),
                        theme.muted_style(),
                    ));
                }
                let cell_label = format!("{} ", self.tr("CELL", "格码"));
                let cell_label_w = text_display_width(&cell_label);
                let line2_text = if show_note {
                    let budget = width.saturating_sub(4 + 3 + cell_label_w + 11);
                    let hw_fit = fit_hw_tokens(&hw_code, budget);
                    if hw_fit.is_empty() {
                        format!("    {cell_label}{cell_code} ")
                    } else {
                        format!("    {hw_fit} · {cell_label}{cell_code} ")
                    }
                } else {
                    let budget = width.saturating_sub(4 + text_display_width(&note_text) + 6 + 11);
                    let hw_fit = fit_hw_tokens(&hw_code, budget);
                    if hw_fit.is_empty() {
                        format!("    {note_text} · {cell_code} ")
                    } else {
                        format!("    {note_text} · {hw_fit} · {cell_code} ")
                    }
                };
                lines.push(Line::from(spans1));
                lines.push(Line::from(vec![Span::styled(
                    line2_text,
                    theme.muted_style(),
                )]));
            } else {
                let rem = width.saturating_sub(prefix_w);
                let full = format!("{hw_label} · {inst_name} · {note_text} · {hw_code} · {cell_code}");
                let no_hw = format!("{hw_label} · {inst_name} · {note_text} · {cell_code}");
                let engine_cell = format!("{hw_label} · {cell_code}");
                let hw_budget = rem.saturating_sub(text_display_width(&engine_cell) + 3);
                let hw_fit = fit_hw_tokens(&hw_code, hw_budget);
                let with_hw = if hw_fit.is_empty() {
                    String::new()
                } else {
                    format!("{hw_label} · {hw_fit} · {cell_code}")
                };
                let engine_note_cell = format!("{hw_label} · {note_text} · {cell_code}");
                let engine_note = format!("{hw_label} · {note_text}");
                let detail = if text_display_width(&full) <= rem {
                    full
                } else if !with_hw.is_empty() && text_display_width(&with_hw) <= rem {
                    with_hw
                } else if text_display_width(&no_hw) <= rem {
                    no_hw
                } else if text_display_width(&engine_note_cell) <= rem {
                    engine_note_cell
                } else if text_display_width(&engine_note) <= rem {
                    engine_note
                } else {
                    engine_cell
                };
                lines.push(Line::from(vec![
                    Span::styled(prefix, marker_style),
                    Span::styled(detail, theme.text_style()),
                ]));
            }
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn draw_jianpu(&self, frame: &mut Frame, area: Rect, cols: ChannelCols) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme;
        let inner_w = area.width.saturating_sub(2) as usize;
        let inner_h = area.height.saturating_sub(2) as usize;
        if inner_w == 0 || inner_h == 0 {
            return;
        }
        let play_row = if self.last_info.playing && self.last_info.order_pos == self.order_slot {
            Some(self.last_info.row.min(ROWS - 1))
        } else {
            None
        };
        let center = play_row.unwrap_or(self.cursor_row.min(ROWS - 1));
        let visible_rows = inner_h.min(ROWS);
        let start = center
            .saturating_sub(visible_rows / 2)
            .min(ROWS.saturating_sub(visible_rows));
        let end = (start + visible_rows - 1).min(ROWS - 1);
        let title = if inner_w >= 34 {
            format!(
                " {} · {:02}-{:02}/64 · 1=C ",
                self.tr("JIANPU · LIVE", "简谱 · 实时"),
                start,
                end
            )
        } else {
            format!(" {} ", self.tr("JIANPU · LIVE", "简谱 · 实时"))
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(title, theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let width = inner.width as usize;
        let pattern = self.song.patterns.get(self.pattern_index());
        let row_used = cols.prefix_w
            + cols.vis_ch * cols.cell_w
            + cols.vis_ch.saturating_sub(1) * cols.sep_w;
        let mut lines: Vec<Line> = Vec::new();
        for offset in 0..inner.height as usize {
            let row = start + offset;
            if row >= ROWS {
                break;
            }
            let is_current = row == center;
            let row_bg = if is_current { Some(theme.selected_bg) } else { None };
            let prefix_style = if is_current {
                theme.selected_style()
            } else {
                theme.muted_style()
            };
            let sep_style = if let Some(bg) = row_bg {
                theme.border_style().bg(bg)
            } else {
                theme.border_style()
            };
            let mut spans: Vec<Span> = vec![Span::styled(
                fit_text_padded(&format!(" {:02}", row), cols.prefix_w),
                prefix_style,
            )];
            for slot in 0..cols.vis_ch {
                let ch = self.channel_scroll + slot;
                if ch >= CHANNELS {
                    break;
                }
                let cell = pattern
                    .and_then(|p| p.rows.get(row))
                    .and_then(|r| r.get(ch))
                    .copied()
                    .unwrap_or_default();
                let token = jianpu_cell_token(cell);
                let cursor_cell =
                    play_row.is_none() && row == self.cursor_row && ch == self.cursor_ch;
                let style = if cursor_cell {
                    theme.tab_selected_style()
                } else if is_current {
                    theme.selected_style()
                } else {
                    match cell.note {
                        CellNote::Note(_) => theme.accent_style(),
                        CellNote::Off => theme.warn_style(),
                        CellNote::Empty => theme.muted_style(),
                    }
                };
                spans.push(Span::styled(center_text(&token, cols.cell_w), style));
                if slot + 1 < cols.vis_ch {
                    spans.push(Span::styled(cols.sep_text, sep_style));
                }
            }
            if let Some(bg) = row_bg {
                if row_used < width {
                    spans.push(Span::styled(
                        " ".repeat(width - row_used),
                        theme.text_style().bg(bg),
                    ));
                }
            }
            lines.push(Line::from(spans));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }


    fn draw_history(&mut self, frame: &mut Frame, area: Rect) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme;
        let focused = self.focus == Focus::History;
        let total = self.history.len();
        let current = (self.history_pos + 1).min(total.max(1));
        let title = format!(
            " {} · {}/{} · {} ",
            self.tr("HISTORY", "历史记录"),
            current,
            total,
            if focused { self.tr("SELECT", "选择") } else { self.tr("[Tab]", "[Tab]") }
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(title, theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 || total == 0 {
            return;
        }
        let visible = inner.height as usize;
        if self.history_selected >= total {
            self.history_selected = total - 1;
        }
        if self.history_selected < self.history_scroll {
            self.history_scroll = self.history_selected;
        } else if self.history_selected >= self.history_scroll + visible {
            self.history_scroll = self.history_selected + 1 - visible;
        }
        let max_scroll = total.saturating_sub(visible);
        self.history_scroll = self.history_scroll.min(max_scroll);
        let width = inner.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        for v in 0..visible {
            let idx = self.history_scroll + v;
            if idx >= total {
                break;
            }
            let entry = &self.history[idx];
            let is_future = idx > self.history_pos;
            let is_current = idx == self.history_pos;
            let is_sel = idx == self.history_selected;
            let sel_mark = if focused && is_sel { "▸" } else { " " };
            let cur_mark = if is_current {
                "●"
            } else if is_future {
                "○"
            } else {
                " "
            };
            let mut text = format!(
                " {}{} {:02} {} ",
                sel_mark,
                cur_mark,
                idx + 1,
                entry.label(self.lang)
            );
            while !text.is_empty() && text_display_width(&text) > width {
                text.pop();
            }
            let style = if is_sel && focused {
                if is_future {
                    theme.muted_style().add_modifier(Modifier::REVERSED)
                } else {
                    theme.selected_bold_style()
                }
            } else if is_future {
                theme.muted_style()
            } else if is_current {
                theme.accent_style()
            } else {
                theme.text_style()
            };
            lines.push(Line::from(Span::styled(text, style)));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn footer_hint_spans(&self) -> Vec<Span<'static>> {
        let theme = self.theme;
        let style = theme.muted_style();
        let zh = self.lang.is_zh();
        let modal_hint: Option<&'static str> = if self.file_prompt.is_some() {
            Some(if zh {
                "文件路径：Enter 确认 · Esc 取消 · Ctrl+U 清空 · ←/→ Home/End · Backspace/Delete 删除"
            } else {
                "File path: Enter confirm · Esc cancel · Ctrl+U clear · ←/→ Home/End · Backspace/Delete erase"
            })
        } else if self.section_prompt.is_some() {
            Some(if zh {
                "章节名称：Enter 确认 · Esc 取消 · Ctrl+U 清空 · Backspace/Delete 删除"
            } else {
                "Section name: Enter confirm · Esc cancel · Ctrl+U clear · Backspace/Delete erase"
            })
        } else if self.show_sections {
            Some(if zh {
                "章节：↑↓ 选择 · Enter 跳转 · ←/→ 速度 · Alt+8/9 行数 · n 新增 · r 重命名 · d 删除 · Esc 关闭"
            } else {
                "Sections: ↑↓ select · Enter jump · ←/→ speed · Alt+8/9 rows · n add · r rename · d delete · Esc close"
            })
        } else if self.show_shortcuts {
            Some(if zh {
                "快捷键：↑↓/PgUp/PgDn 滚动 · Home/End 首尾 · Alt+1..6 切换分组 · Esc/Ctrl+T 关闭"
            } else {
                "Shortcuts: ↑↓/PgUp/PgDn scroll · Home/End · Alt+1..6 switch group · Esc/Ctrl+T close"
            })
        } else if self.show_help {
            Some(if zh {
                "帮助/教程：←/→ 翻页 · ↑↓/PgUp/PgDn 滚动 · 1-9 跳页 · Home 顶部 · F1/Esc 关闭"
            } else {
                "Help/tutorial: ←/→ page · ↑↓/PgUp/PgDn scroll · 1-9 jump · Home top · F1/Esc close"
            })
        } else {
            None
        };
        let hint = modal_hint.unwrap_or(match self.focus {
            Focus::Pattern => {
                if zh {
                    "编曲：音符键输入 · Enter 试听格 · Ctrl+Enter 试听行 · Backspace 删音符 · Del 清格 · f 效果"
                } else {
                    "Pattern: note keys · Enter audition · Ctrl+Enter row · Backspace delete note · Del clear cell · f effect"
                }
            }
            Focus::Control => {
                if zh {
                    "歌曲与乐器：↑↓ 选择 · ←→ 调整 · Home/End 首尾"
                } else {
                    "Song & Instrument: ↑↓ select · ←→ adjust · Home/End first/last"
                }
            }
            Focus::History => {
                if zh {
                    "历史记录：↑↓ 选择 · PgUp/PgDn 翻页 · Enter 回溯 · Backspace 删音符"
                } else {
                    "History: ↑↓ select · PgUp/PgDn page · Enter restore · Backspace delete note"
                }
            }
        });
        vec![
            Span::styled(if zh { "F1 帮助 · " } else { "F1 Help · " }, style),
            Span::styled(hint, style),
        ]
    }












    fn draw_tutorial(&mut self, frame: &mut Frame, area: Rect) {
        let theme = self.theme;
        let pages = tutorial::pages(self.lang);
        if pages.is_empty() {
            return;
        }
        let page_idx = self.tutorial_page.min(pages.len() - 1);
        let (page_title, page_lines) = &pages[page_idx];
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(
                format!(
                    " {} {}/{} · {} ",
                    self.tr("TUTORIAL", "RKT 教程"),
                    page_idx + 1,
                    pages.len(),
                    page_title
                ),
                theme.title_style(),
            ));
        let popup = block.inner(area);
        frame.render_widget(block, area);
        if popup.height == 0 || popup.width == 0 {
            return;
        }
        let inner = popup;
        let nav_h = 1u16.min(inner.height);
        let content_h = inner.height.saturating_sub(nav_h);
        let content_area = Rect::new(inner.x, inner.y, inner.width, content_h);
        let nav_area = Rect::new(inner.x, inner.y + content_h, inner.width, nav_h);
        let inner_w = inner.width.max(1) as usize;
        let wrapped_lines = wrap_tutorial_lines(&page_lines.join("\n"), inner_w);
        let max_scroll = wrapped_lines
            .len()
            .saturating_sub(content_area.height as usize) as u16;
        let scroll = (self.tutorial_scroll as u16).min(max_scroll);
        self.tutorial_scroll = scroll as usize;
        let visible: Vec<Line<'static>> = wrapped_lines
            .iter()
            .skip(scroll as usize)
            .take(content_area.height as usize)
            .map(|line| Line::from(Span::styled(line.clone(), theme.text_style())))
            .collect();
        frame.render_widget(
            Paragraph::new(visible).style(theme.text_style()),
            content_area,
        );
        let nav = if self.lang.is_zh() {
            format!(
                " ←/→ 翻页 ({}/{}) · ↑/↓ PgUp/PgDn 滚动 ({}) · 1-9 跳页 · Home/End 顶部 · F1/Esc 关闭 ",
                page_idx + 1,
                pages.len(),
                scroll
            )
        } else {
            format!(
                " ←/→ page ({}/{}) · ↑/↓ PgUp/PgDn scroll ({}) · 1-9 jump · Home top · F1/Esc close ",
                page_idx + 1,
                pages.len(),
                scroll
            )
        };
        frame.render_widget(
            Paragraph::new(Span::styled(nav, theme.muted_style())),
            nav_area,
        );
    }
}

fn expand_path(raw: &str) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    } else if raw == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(raw)
}

fn current_dir_display() -> String {
    std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| ".".into())
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn text_display_width(s: &str) -> usize {
    s.chars().map(char_cell_width).sum()
}

fn fit_hw_tokens(code: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if code.chars().count() <= max_chars {
        return code.to_string();
    }
    let mut out = String::new();
    for tok in code.split_whitespace() {
        let add = if out.is_empty() { tok.len() } else { out.len() + 1 + tok.len() };
        if add > max_chars {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(tok);
    }
    out
}

fn jianpu_note_token(midi: u8) -> String {
    const DIGITS: [&str; 12] = ["1", "#1", "2", "#2", "3", "4", "#4", "5", "#5", "6", "#6", "7"];
    let semi = (midi % 12) as usize;
    let mut out = DIGITS[semi].to_string();
    let octave = midi as i32 / 12 - 1;
    let diff = octave - 4;
    if diff > 0 {
        for _ in 0..diff.min(3) {
            out.push('\'');
        }
    } else if diff < 0 {
        for _ in 0..(-diff).min(3) {
            out.push(',');
        }
    }
    out
}

fn jianpu_cell_token(cell: Cell) -> String {
    match cell.note {
        CellNote::Empty => "·".into(),
        CellNote::Off => "0".into(),
        CellNote::Note(m) => jianpu_note_token(m),
    }
}

fn encode_cell(cell: Cell) -> String {
    let note = match cell.note {
        CellNote::Empty => 0x00,
        CellNote::Note(m) => m,
        CellNote::Off => 0xFF,
    };
    let inst = cell.inst.map(|i| i.saturating_add(1)).unwrap_or(0);
    let (fx, param) = cell.effect.to_mod();
    format!("{note:02X} {inst:02X} {fx:02X} {param:02X}")
}

fn gb_period_reg(freq: f32) -> u16 {
    (2048.0 - 4_194_304.0 / (32.0 * freq.max(20.0)))
        .round()
        .clamp(0.0, 2047.0) as u16
}

fn nes_timer_reg(freq: f32, div: f32) -> u16 {
    ((1_789_772.0 / (div * freq.max(20.0))).round() - 1.0)
        .clamp(0.0, 2047.0) as u16
}

fn sn_period_reg(freq: f32) -> u16 {
    (3_579_545.0 / (32.0 * freq.max(20.0)))
        .round()
        .clamp(0.0, 1023.0) as u16
}

fn duty_code(duty: f32) -> u8 {
    if duty < 0.1875 {
        0
    } else if duty < 0.375 {
        1
    } else if duty < 0.625 {
        2
    } else {
        3
    }
}

fn hardware_code(inst: &Instrument, note: Option<u8>, synth: SynthType) -> String {
    let freq = midi_to_freq(note.unwrap_or(60));
    let v = inst.volume.min(15);
    match synth {
        SynthType::GameBoyPulse => {
            let p = gb_period_reg(freq);
            format!(
                "GB NR11={:02X} NR12={:02X} NR13={:02X} NR14={:02X}",
                duty_code(inst.duty) << 6,
                v << 4,
                p & 0xff,
                0x80 | ((p >> 8) & 7) as u8
            )
        }
        SynthType::GameBoyTriangle => {
            let p = gb_period_reg(freq);
            format!(
                "GB NR30=80 NR32=20 NR33={:02X} NR34={:02X}",
                p & 0xff,
                0x80 | ((p >> 8) & 7) as u8
            )
        }
        SynthType::GameBoyNoise => {
            format!("GB NR42={:02X} NR43=? NR44=80", v << 4)
        }
        SynthType::NesPulse => {
            let p = nes_timer_reg(freq, 16.0);
            format!(
                "NES $4000={:02X} $4002={:02X} $4003={:02X}",
                (duty_code(inst.duty) << 6) | 0x30 | v,
                p & 0xff,
                0x08 | ((p >> 8) & 7) as u8
            )
        }
        SynthType::NesTriangle => {
            let p = nes_timer_reg(freq, 32.0);
            format!("NES $4008=FF $400A={:02X} $400B={:02X}", p & 0xff, 0x08 | ((p >> 8) & 7) as u8)
        }
        SynthType::NesNoise => format!("NES $400C={:02X} $400E=? $400F=08", 0x30 | v),
        SynthType::SidPulse => {
            let pw = ((inst.duty.clamp(0.05, 0.75) * 4095.0) as u16) & 0x0fff;
            format!("SID PW={pw:03X} CTRL=41 AD={:02X} SR={:02X}", 0x11, 0xA0 | v)
        }
        SynthType::SidSaw => format!("SID SAW CTRL=21 AD={:02X} SR={:02X}", 0x11, 0xA0 | v),
        SynthType::SidTriangle => format!("SID TRI CTRL=11 AD={:02X} SR={:02X}", 0x11, 0xA0 | v),
        SynthType::SidNoise => format!("SID LFSR23 CTRL=81 AD={:02X} SR={:02X}", 0x11, 0xA0 | v),
        SynthType::Fm | SynthType::Opl2 => format!(
            "OPL ratio={:.1} idx={:.1} fb={} wave={}",
            inst.fm_ratio,
            inst.fm_index,
            inst.fm_feedback & 7,
            inst.opl_wave & 3
        ),
        SynthType::Sample => format!(
            "PCM {} Hz · {} smp",
            inst.sample_rate.max(1),
            inst.sample.len()
        ),
        SynthType::Pulse => format!("PWM duty={:.0}% vol={}", inst.duty * 100.0, v),
        SynthType::Triangle => format!(
            "TRI vol={} ADSR={}/{}/{:.2}/{}",
            v, inst.attack_ms, inst.decay_ms, inst.sustain, inst.release_ms
        ),
        SynthType::Saw => format!(
            "SAW vol={} ADSR={}/{}/{:.2}/{}",
            v, inst.attack_ms, inst.decay_ms, inst.sustain, inst.release_ms
        ),
        SynthType::Noise => format!("LFSR15 vol={} decay={}ms", v, inst.decay_ms),
        SynthType::PcSpeaker => {
            let p = sn_period_reg(freq);
            format!("PIT div={p:04X} vol={v}")
        }
    }
}

fn song_without_samples(song: &Song) -> Song {
    Song {
        title: song.title.clone(),
        bpm: song.bpm,
        speed: song.speed,
        loop_song: song.loop_song,
        instruments: song
            .instruments
            .iter()
            .map(|i| i.clone_without_sample())
            .collect(),
        patterns: song.patterns.clone(),
        order: song.order.clone(),
        sections: song.sections.clone(),
        global_engine: song.global_engine,
        channel_engines: song.channel_engines,
        channel_muted: song.channel_muted,
    }
}

fn push_cell_spans(
    spans: &mut Vec<Span<'static>>,
    cell: Cell,
    cell_w: usize,
    compact: bool,
    selected: bool,
    theme: &Theme,
    row_bg: Option<Color>,
) {
    let content_w = if compact { 8 } else { 10 };
    let pad = cell_w.saturating_sub(content_w);
    let left = pad / 2;
    let right = pad - left;
    let base_space = theme.text_style();
    let plain_space = if let Some(bg) = row_bg { base_space.bg(bg) } else { base_space };
    let sel_style = theme.tab_selected_style();
    let note_style = match cell.note {
        CellNote::Empty => theme.border_style(),
        CellNote::Off => theme.warn_style(),
        CellNote::Note(_) => theme.text_style().add_modifier(Modifier::BOLD),
    };
    let inst_style = if cell.inst.is_some() { theme.muted_style() } else { theme.border_style() };
    let eff_style = if cell.effect == Effect::None { theme.border_style() } else { theme.info_style() };
    let (note_style, inst_style, eff_style) = if let Some(bg) = row_bg {
        (note_style.bg(bg), inst_style.bg(bg), eff_style.bg(bg))
    } else {
        (note_style, inst_style, eff_style)
    };
    for _ in 0..left {
        spans.push(Span::styled(" ", if selected { sel_style } else { plain_space }));
    }
    let note = cell.note_text();
    let inst = cell.inst_text();
    let eff = cell.effect_text();
    if selected {
        if compact {
            spans.push(Span::styled(note, sel_style));
            spans.push(Span::styled(inst, sel_style));
            spans.push(Span::styled(eff, sel_style));
        } else {
            spans.push(Span::styled(note, sel_style));
            spans.push(Span::styled(" ", sel_style));
            spans.push(Span::styled(inst, sel_style));
            spans.push(Span::styled(" ", sel_style));
            spans.push(Span::styled(eff, sel_style));
        }
    } else if compact {
        spans.push(Span::styled(note, note_style));
        spans.push(Span::styled(inst, inst_style));
        spans.push(Span::styled(eff, eff_style));
    } else {
        spans.push(Span::styled(note, note_style));
        spans.push(Span::styled(" ", plain_space));
        spans.push(Span::styled(inst, inst_style));
        spans.push(Span::styled(" ", plain_space));
        spans.push(Span::styled(eff, eff_style));
    }
    for _ in 0..right {
        spans.push(Span::styled(" ", if selected { sel_style } else { plain_space }));
    }
}

fn truncate_display(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if text_display_width(text) <= width {
        return text.to_string();
    }
    let mut out = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let cw = char_cell_width(ch);
        if used + cw + 1 > width {
            break;
        }
        out.push(ch);
        used += cw;
    }
    out.push('…');
    out
}

fn center_text(text: &str, width: usize) -> String {
    let fitted = truncate_display(text, width);
    let w = text_display_width(&fitted);
    let left = width.saturating_sub(w) / 2;
    let right = width.saturating_sub(w + left);
    format!("{}{}{}", " ".repeat(left), fitted, " ".repeat(right))
}

fn fit_text_padded(text: &str, width: usize) -> String {
    let fitted = truncate_display(text, width);
    let w = text_display_width(&fitted);
    format!("{}{}", fitted, " ".repeat(width.saturating_sub(w)))
}

fn engine_short_label(synth: SynthType, zh: bool) -> &'static str {
    match synth {
        SynthType::Pulse => if zh { "脉冲" } else { "Pulse" },
        SynthType::Triangle => if zh { "三角" } else { "Tri" },
        SynthType::Saw => if zh { "锯齿" } else { "Saw" },
        SynthType::Noise => if zh { "噪声" } else { "Noise" },
        SynthType::Fm => "FM",
        SynthType::Opl2 => "OPL2",
        SynthType::SidPulse => if zh { "SID方波" } else { "SID PW" },
        SynthType::SidSaw => if zh { "SID锯齿" } else { "SID Saw" },
        SynthType::SidTriangle => if zh { "SID三角" } else { "SID Tri" },
        SynthType::SidNoise => if zh { "SID噪声" } else { "SID Nse" },
        SynthType::GameBoyPulse => if zh { "GB方波" } else { "GB Pulse" },
        SynthType::GameBoyTriangle => if zh { "GB三角" } else { "GB Tri" },
        SynthType::GameBoyNoise => if zh { "GB噪声" } else { "GB Noise" },
        SynthType::NesPulse => if zh { "NES方波" } else { "NES PW" },
        SynthType::NesTriangle => if zh { "NES三角" } else { "NES Tri" },
        SynthType::NesNoise => if zh { "NES噪声" } else { "NES Nse" },
        SynthType::PcSpeaker => if zh { "PC喇叭" } else { "PC Spk" },
        SynthType::Sample => "Sample",
    }
}

fn char_cell_width(c: char) -> usize {
    if (c as u32) >= 0x2E80 { 2 } else { 1 }
}

fn wrap_text_chars(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0usize;
    for ch in text.chars() {
        let cw = char_cell_width(ch);
        if cur_w + cw > width && !cur.is_empty() {
            if let Some(pos) = cur.rfind(' ') {
                let tail = cur[pos + 1..].to_string();
                cur.truncate(pos);
                out.push(cur.trim_end().to_string());
                cur = tail;
                cur_w = cur.chars().map(char_cell_width).sum();
            } else {
                out.push(std::mem::take(&mut cur));
                cur_w = 0;
            }
        }
        if cur.is_empty() && ch == ' ' {
            continue;
        }
        cur.push(ch);
        cur_w += cw;
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur.trim_end().to_string());
    }
    out
}

fn wrap_tutorial_lines(page_lines: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out: Vec<String> = Vec::new();
    for raw in page_lines.lines() {
        if raw.is_empty() {
            out.push(String::new());
            continue;
        }
        let indent_len = raw.chars().take_while(|c| *c == ' ').count();
        let indent = " ".repeat(indent_len);
        let content: String = raw.chars().skip(indent_len).collect();
        let avail = width.saturating_sub(indent_len).max(4);
        for part in wrap_text_chars(&content, avail) {
            out.push(format!("{indent}{part}"));
        }
    }
    out
}

fn wrap_styled_spans(spans: Vec<Span<'static>>, width: usize) -> Vec<Line<'static>> {
    let width = width.max(1);
    let mut lines: Vec<Line<'static>> = Vec::new();
    let mut cur: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;
    for span in spans {
        let style = span.style;
        let content = span.content.into_owned();
        let mut buf = String::new();
        for ch in content.chars() {
            if ch == '\n' {
                if !buf.is_empty() {
                    cur.push(Span::styled(std::mem::take(&mut buf), style));
                }
                lines.push(Line::from(std::mem::take(&mut cur)));
                used = 0;
                continue;
            }
            let cw = char_cell_width(ch);
            if used > 0 && used + cw > width {
                if !buf.is_empty() {
                    cur.push(Span::styled(std::mem::take(&mut buf), style));
                }
                lines.push(Line::from(std::mem::take(&mut cur)));
                used = 0;
            }
            buf.push(ch);
            used += cw;
        }
        if !buf.is_empty() {
            cur.push(Span::styled(buf, style));
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(Line::from(cur));
    }
    lines
}

fn draw_scope_canvas(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    samples: &[f32],
    wave_color: Color,
    hint: Option<&str>,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let width = area.width as usize;
    let n = samples.len();
    let cols = width * 2;
    let mut points: Vec<(f64, f64)> = Vec::new();
    if n >= 2 && cols > 1 {
        for i in 0..cols {
            let idx = (i * (n - 1)) / (cols - 1);
            let x = i as f64 / (cols - 1) as f64;
            let y = (samples[idx] as f64 * 0.92).clamp(-1.0, 1.0);
            points.push((x, y));
        }
    }
    let center = theme.border;
    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([0.0, 1.0])
        .y_bounds([-1.05, 1.05])
        .paint(|ctx| {
            ctx.draw(&CanvasLine::new(0.0, 0.0, 1.0, 0.0, center));
            if points.len() >= 2 {
                for pair in points.windows(2) {
                    ctx.draw(&CanvasLine::new(pair[0].0, pair[0].1, pair[1].0, pair[1].1, wave_color));
                }
            }
        });
    frame.render_widget(canvas, area);
    if n < 2 && area.height > 0 {
        if let Some(text) = hint {
            let hint_area = Rect::new(area.x, area.y + area.height / 2, area.width, 1);
            frame.render_widget(
                Paragraph::new(text).style(theme.muted_style()).alignment(Alignment::Center),
                hint_area,
            );
        }
    }
}

fn draw_channel_cell(
    frame: &mut Frame,
    rect: Rect,
    theme: &Theme,
    ch: usize,
    samples: &[f32],
    active: bool,
    muted: bool,
    _playing: bool,
) {
    if rect.width == 0 || rect.height == 0 {
        return;
    }
    let mark = if muted {
        "×"
    } else if active {
        "●"
    } else {
        "○"
    };
    let label = format!(" CH{} {}", ch + 1, mark);
    let label_style = if muted {
        theme.red_highlight_style()
    } else if active {
        theme.selected_style()
    } else {
        theme.muted_style()
    };
    let label_rect = Rect::new(rect.x, rect.y, rect.width, 1);
    frame.render_widget(Paragraph::new(Span::styled(label, label_style)), label_rect);
    if rect.height > 1 {
        let wave_color = theme.accent;
        let plot = Rect::new(rect.x, rect.y + 1, rect.width, rect.height - 1);
        draw_scope_canvas(frame, plot, theme, samples, wave_color, None);
    }
}

fn jianpu_semitone(c: char) -> Option<u8> {
    match c {
        '1' => Some(0), // C
        '2' => Some(2), // D
        '3' => Some(4), // E
        '4' => Some(5), // F
        '5' => Some(7), // G
        '6' => Some(9), // A
        '7' => Some(11), // B
        _ => None,
    }
}

fn key_to_semitone(c: char) -> Option<u8> {
    let lower = c.to_ascii_lowercase();
    match lower {
        'z' => Some(0),
        's' => Some(1),
        'x' => Some(2),
        'd' => Some(3),
        'c' => Some(4),
        'v' => Some(5),
        'g' => Some(6),
        'b' => Some(7),
        'h' => Some(8),
        'n' => Some(9),
        'j' => Some(10),
        'm' => Some(11),
        _ => match c {
            'q' | 'Q' => Some(12),
            '2' => Some(13),
            'w' | 'W' => Some(14),
            '3' => Some(15),
            'e' | 'E' => Some(16),
            'r' | 'R' => Some(17),
            '5' => Some(18),
            't' | 'T' => Some(19),
            '6' => Some(20),
            'y' | 'Y' => Some(21),
            '7' => Some(22),
            'u' | 'U' => Some(23),
            _ => None,
        },
    }
}

pub fn run(song: Song, no_audio: bool, lang: Lang) -> Result<(), String> {
    let mut terminal = ratatui::try_init().map_err(|e| format!("terminal init failed: {e}"))?;
    let _ = crossterm::execute!(
        std::io::stdout(),
        PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
    );
    let mut app = App::new(song, no_audio, lang);
    let result = event_loop(&mut terminal, &mut app);
    let _ = crossterm::execute!(std::io::stdout(), PopKeyboardEnhancementFlags);
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<(), String> {
    loop {
        app.refresh_shared();
        terminal
            .draw(|frame| app.draw(frame))
            .map_err(|e| format!("draw failed: {e}"))?;
        if event::poll(Duration::from_millis(33)).map_err(|e| e.to_string())? {
            match event::read().map_err(|e| e.to_string())? {
                Event::Key(key)
                    if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
                {
                    if !app.handle_key(key) {
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn every_documented_note_key_inserts_in_both_input_modes() {
        let piano_lower = ['z', 's', 'x', 'd', 'c', 'v', 'g', 'b', 'h', 'n', 'j', 'm'];
        let piano_upper = ['q', '2', 'w', '3', 'e', 'r', '5', 't', '6', 'y', '7', 'u'];
        let jianpu = ['1', '2', '3', '4', '5', '6', '7'];
        for (mode, keys) in [
            (InputMode::Piano, piano_lower.iter().chain(piano_upper.iter()).copied().collect::<Vec<_>>()),
            (InputMode::Jianpu, jianpu.to_vec()),
        ] {
            let mut app = App::new(Song::new(), true, Lang::Zh);
            app.focus = Focus::Pattern;
            app.input_mode = mode;
            app.cursor_row = 0;
            for (i, c) in keys.iter().enumerate() {
                app.cursor_row = 0;
                app.cursor_ch = i % CHANNELS;
                let before = app.history.len();
                assert!(app.handle_key(key(KeyCode::Char(*c))), "key {c} not handled");
                assert!(app.history.len() > before, "key {c} did not record a note");
                let cell = app.song.patterns[0].rows[0][i % CHANNELS];
                assert!(matches!(cell.note, CellNote::Note(_)), "key {c} did not insert note in {mode:?}");
            }
        }
    }

    #[test]
    fn uppercase_note_keys_insert_too() {
        for c in ['Z', 'S', 'X', 'D', 'C', 'V', 'G', 'B', 'H', 'N', 'J', 'M', 'Q', 'W', 'E', 'R', 'T', 'Y', 'U'] {
            let mut app = App::new(Song::new(), true, Lang::Zh);
            app.focus = Focus::Pattern;
            app.input_mode = InputMode::Piano;
            let k = KeyEvent::new(KeyCode::Char(c), KeyModifiers::SHIFT);
            app.handle_key(k);
            assert!(
                matches!(app.song.patterns[0].rows[0][0].note, CellNote::Note(_)),
                "uppercase key {c} did not insert"
            );
        }
    }

    #[test]
    fn jianpu_sharp_flat_accidentals_insert_and_reset() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.input_mode = InputMode::Jianpu;
        app.cursor_row = 0;
        app.cursor_ch = 0;
        app.handle_key(key(KeyCode::Char('#')));
        app.handle_key(key(KeyCode::Char('1')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(61));
        app.handle_key(key(KeyCode::Char('b')));
        app.handle_key(key(KeyCode::Char('7')));
        assert_eq!(app.song.patterns[0].rows[1][0].note, CellNote::Note(70));
        app.handle_key(key(KeyCode::Char('1')));
        assert_eq!(app.song.patterns[0].rows[2][0].note, CellNote::Note(60));
        assert_eq!(app.jianpu_accidental, 0);
    }

    #[test]
    fn history_focus_note_key_switches_to_pattern_and_inserts() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::History;
        app.handle_key(key(KeyCode::Char('z')));
        assert_eq!(app.focus, Focus::Pattern);
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(60));
        assert!(app.history.len() > 1);
    }

    #[test]
    fn control_focus_note_key_previews_without_editing() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Control;
        app.key_audition = true;
        app.handle_key(key(KeyCode::Char('z')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Empty);
        assert_eq!(app.history.len(), 1);
    }

    #[test]
    fn pattern_note_entry_during_playback_stops_follow_without_losing_notes() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.last_info.playing = true;
        app.follow_playhead = true;
        app.cursor_row = 0;
        app.cursor_ch = 0;
        app.handle_key(key(KeyCode::Char('z')));
        assert!(!app.follow_playhead);
        app.handle_key(key(KeyCode::Char('x')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(60));
        assert_eq!(app.song.patterns[0].rows[1][0].note, CellNote::Note(62));
        assert_eq!(app.history.len(), 3);
    }

    #[test]
    fn backspace_deletes_note_but_preserves_effect() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.cursor_row = 0;
        app.cursor_ch = 0;
        let effect = Effect::default().next_preset();
        let cell = &mut app.song.patterns[0].rows[0][0];
        cell.note = CellNote::Note(60);
        cell.inst = Some(0);
        cell.effect = effect;
        app.handle_key(key(KeyCode::Backspace));
        let cell = app.song.patterns[0].rows[0][0];
        assert_eq!(cell.note, CellNote::Empty);
        assert_eq!(cell.inst, None);
        assert_eq!(cell.effect, effect);
        assert_eq!(app.history.len(), 2);
        let before = app.history.len();
        app.handle_key(key(KeyCode::Backspace));
        assert_eq!(app.history.len(), before, "deleting empty note must not add history");
    }

    #[test]
    fn footer_help_only_shows_active_module() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        let text = |app: &App| -> String {
            app.footer_hint_spans()
                .iter()
                .map(|s| s.content.as_ref().to_string())
                .collect()
        };
        app.focus = Focus::Pattern;
        let p = text(&app);
        assert!(p.contains("F1 帮助"), "{p}");
        assert!(p.contains("编曲"), "{p}");
        assert!(!p.contains("Alt+7"), "{p}");
        assert!(!p.contains("[Alt+1"), "{p}");
        assert!(!p.contains("Space 播放"), "{p}");
        app.focus = Focus::Control;
        let c = text(&app);
        assert!(c.contains("歌曲与乐器"), "{c}");
        assert!(!c.contains("编曲"), "{c}");
        app.focus = Focus::History;
        let h = text(&app);
        assert!(h.contains("历史记录"), "{h}");
        assert!(!h.contains("歌曲与乐器"), "{h}");
        app.show_sections = true;
        let sec = text(&app);
        assert!(sec.contains("章节"), "{sec}");
        app.show_sections = false;
        app.show_help = true;
        let help = text(&app);
        assert!(help.contains("帮助/教程"), "{help}");
    }

    #[test]
    fn f1_toggles_help_and_modal_priority_is_integrated() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        let f1 = KeyEvent::new(KeyCode::F(1), KeyModifiers::NONE);
        app.handle_key(f1);
        assert!(app.show_help);
        assert_eq!(app.active_modal(), 5);
        let alt7 = KeyEvent::new(KeyCode::Char('7'), KeyModifiers::ALT);
        let mut app2 = App::new(Song::new(), true, Lang::Zh);
        app2.handle_key(alt7);
        assert!(!app2.show_shortcuts, "Alt+7 help was removed in favor of F1");
        app.file_prompt = Some(FilePrompt {
            kind: PromptKind::Open,
            input: Vec::new(),
            cursor: 0,
            error: None,
        });
        assert_eq!(app.active_modal(), 1);
    }

    #[test]
    fn ctrl_e_creates_new_blank_project_and_resets_state() {
        let mut app = App::new(Song::demo(), true, Lang::Zh);
        app.cursor_row = 5;
        app.cursor_ch = 2;
        app.order_slot = 1;
        app.current_path = Some(PathBuf::from("/tmp/old.json"));
        app.file_size = 1234;
        app.focus = Focus::History;
        app.enter_note(60);
        assert_ne!(app.song.title, "Untitled");
        assert!(app.history.len() > 1);
        let k = KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL);
        app.handle_key(k);
        assert_eq!(app.song.title, "Untitled");
        assert_eq!(app.song.order, vec![0]);
        assert_eq!(app.song.patterns.len(), 1);
        assert!(app
            .song
            .patterns[0]
            .rows
            .iter()
            .all(|r| r.iter().all(|c| c.note == CellNote::Empty)));
        assert_eq!(app.current_path, None);
        assert_eq!(app.file_size, 0);
        assert!(!app.dirty);
        assert_eq!(app.history.len(), 1);
        assert_eq!(app.history_pos, 0);
        assert_eq!(app.cursor_row, 0);
        assert_eq!(app.cursor_ch, 0);
        assert_eq!(app.order_slot, 0);
        assert_eq!(app.focus, Focus::Pattern);
    }

    #[test]
    fn channel_label_helpers_and_column_geometry() {
        assert_eq!(engine_short_label(SynthType::GameBoyPulse, true), "GB方波");
        assert_eq!(engine_short_label(SynthType::NesTriangle, false), "NES Tri");
        assert_eq!(center_text("CH1", 11), "    CH1    ");
        assert_eq!(text_display_width(&truncate_display("中文测试字符串", 7)), 7);
        assert!(text_display_width(&truncate_display("中文测试字符串", 6)) <= 5);
        let mut app = App::new(Song::new(), true, Lang::Zh);
        let cols = app.channel_columns(103);
        assert_eq!(cols.prefix_w, 6);
        assert_eq!(cols.vis_ch, 8);
        assert_eq!(cols.cell_w, 11);
        assert!(cols.compact);
        let narrow = app.channel_columns(78);
        assert_eq!(narrow.prefix_w, 6);
        assert_eq!(narrow.vis_ch, 6);
        assert_eq!(narrow.cell_w, 11);
    }

    #[test]
    fn keymap_covers_lower_and_upper_rows() {
        assert_eq!(key_to_semitone('z'), Some(0));
        assert_eq!(key_to_semitone('m'), Some(11));
        assert_eq!(key_to_semitone('q'), Some(12));
        assert_eq!(key_to_semitone('u'), Some(23));
        assert_eq!(key_to_semitone('f'), None);
        assert_eq!(key_to_semitone('o'), None);
    }

    #[test]
    fn jianpu_maps_numbers_to_c_major() {
        assert_eq!(jianpu_semitone('1'), Some(0));
        assert_eq!(jianpu_semitone('2'), Some(2));
        assert_eq!(jianpu_semitone('3'), Some(4));
        assert_eq!(jianpu_semitone('4'), Some(5));
        assert_eq!(jianpu_semitone('5'), Some(7));
        assert_eq!(jianpu_semitone('6'), Some(9));
        assert_eq!(jianpu_semitone('7'), Some(11));
        assert_eq!(jianpu_semitone('0'), None);
        assert_eq!(jianpu_semitone('z'), None);
    }

    #[test]
    fn scope_mode_cycles() {
        assert_eq!(ScopeMode::Mix.next(), ScopeMode::All);
        assert_eq!(ScopeMode::All.next(), ScopeMode::Active);
        assert_eq!(ScopeMode::Active.next(), ScopeMode::Mix);
    }

    #[test]
    fn jianpu_tokens_cover_octaves_and_accidentals() {
        assert_eq!(jianpu_note_token(60), "1");
        assert_eq!(jianpu_note_token(62), "2");
        assert_eq!(jianpu_note_token(61), "#1");
        assert_eq!(jianpu_note_token(69), "6");
        assert_eq!(jianpu_note_token(72), "1'");
        assert_eq!(jianpu_note_token(48), "1,");
        assert_eq!(jianpu_note_token(59), "7,");
        assert_eq!(jianpu_note_token(84), "1''");
        assert_eq!(jianpu_cell_token(Cell::default()), "·");
        let off = Cell { note: CellNote::Off, ..Cell::default() };
        assert_eq!(jianpu_cell_token(off), "0");
    }

    #[test]
    fn tutorial_has_detailed_pages_in_both_languages() {
        for lang in [Lang::Zh, Lang::En] {
            let pages = tutorial::pages(lang);
            assert!(pages.len() >= 9);
            assert!(pages.iter().all(|(title, lines)| !title.is_empty() && lines.len() >= 8));
        }
        assert_eq!(tutorial::page_count(Lang::Zh), tutorial::page_count(Lang::En));
        assert_eq!(wrap_text_chars("中文abc", 6), vec!["中文ab", "c"]);
    }

    #[test]
    fn control_panel_rows_all_work_and_record_history() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        assert_eq!(app.control_rows().len(), CONTROL_COUNT);
        app.song.sections.push(Section {
            name: "S".into(),
            order: 0,
            speed: None,
            rows: 32,
        });
        for row in 0..CONTROL_COUNT {
            if row == 15 {
                continue;
            }
            app.control_row = row;
            let before = app.history.len();
            app.adjust_control(1);
            if matches!(row, 0 | 1 | 4..=14 | 16..=35) {
                assert!(app.history.len() > before, "row {row} did not record history");
            }
            app.adjust_control(-1);
        }
    }

    #[test]
    fn history_rollback_and_branching_keeps_future_records() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        assert_eq!(app.history.len(), 1);
        app.cursor_row = 0;
        app.cursor_ch = 0;
        app.enter_note(60);
        app.enter_note(62);
        assert_eq!(app.history.len(), 3);
        assert_eq!(app.history_pos, 2);
        app.undo();
        assert_eq!(app.history_pos, 1);
        app.history_selected = 0;
        app.apply_selected_history();
        assert_eq!(app.history_pos, 0);
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Empty);
        app.cursor_row = 0;
        app.cursor_ch = 0;
        app.enter_note(64);
        assert_eq!(app.history.len(), 4);
        assert_eq!(app.history_pos, 1);
        assert_eq!(app.history[2].label_zh, "输入音符 C-4 · CH1 第 1 行");
        assert_eq!(app.history[3].label_zh, "输入音符 D-4 · CH1 第 2 行");
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(64));
        app.history_selected = 2;
        app.apply_selected_history();
        assert_eq!(app.history_pos, 2);
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(60));
    }

    #[test]
    fn history_rolls_back_section_rows_above_64() {
        let mut song = Song::new();
        song.sections.push(Section {
            name: "A".into(),
            order: 0,
            speed: None,
            rows: ROWS as u16,
        });
        let mut app = App::new(song, true, Lang::Zh);
        app.order_slot = 0;
        for _ in 0..8 {
            assert!(app.adjust_current_section_rows(1));
        }
        assert_eq!(app.song.sections[0].rows, 72);
        assert_eq!(app.history_pos, 8);
        app.undo();
        assert_eq!(app.song.sections[0].rows, 71);
        app.undo();
        assert_eq!(app.song.sections[0].rows, 70);
        app.redo();
        assert_eq!(app.song.sections[0].rows, 71);
        for _ in 0..7 {
            app.undo();
        }
        assert_eq!(app.song.sections[0].rows, 64);
        assert_eq!(app.history_pos, 0);
    }

    #[test]
    fn section_rows_adjust_and_clamp_without_fake_history() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.song.sections.push(Section {
            name: "A".into(),
            order: 0,
            speed: None,
            rows: ROWS as u16,
        });
        app.order_slot = 0;
        assert_eq!(app.history.len(), 1);
        assert!(app.adjust_current_section_rows(-1));
        assert_eq!(app.song.sections[0].rows, (ROWS - 1) as u16);
        assert_eq!(app.history.len(), 2);
        assert!(app.adjust_current_section_rows(1));
        assert_eq!(app.song.sections[0].rows, ROWS as u16);
        assert_eq!(app.history.len(), 3);
        assert!(app.adjust_current_section_rows(1));
        assert_eq!(app.song.sections[0].rows, (ROWS + 1) as u16);
        assert_eq!(app.history.len(), 4);
        app.song.sections[0].rows = MAX_SECTION_ROWS as u16;
        let before = app.history.len();
        assert!(!app.adjust_current_section_rows(1));
        assert_eq!(app.song.sections[0].rows, MAX_SECTION_ROWS as u16);
        assert_eq!(app.history.len(), before, "clamped change must not add history");
    }

    #[test]
    fn history_snapshot_strips_samples_without_touching_song() {
        let mut song = Song::new();
        song.instruments[0].sample = vec![0.5; 256];
        let snap = song_without_samples(&song);
        assert!(snap.instruments[0].sample.is_empty());
        assert_eq!(snap.instruments[0].name, song.instruments[0].name);
        assert_eq!(song.instruments[0].sample.len(), 256);
    }
}
