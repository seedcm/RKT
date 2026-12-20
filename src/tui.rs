//! rtop-style monochrome terminal UI: tracker editor, per-channel scopes,
//! song/instrument panel, bilingual Chinese/English, export hotkeys.

use crate::audio::AudioHandle;
use crate::export::{save_project, write_it, write_mod, write_mp3, write_wav, write_xm};
use crate::i18n::Lang;
use crate::import::{import_file, supported_formats_hint, FileFormat};
use crate::song::{note_name, Cell, CellNote, Effect, Instrument, Section, Song, SynthType, CHANNELS, MAX_SECTION_ROWS, ROWS};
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
use serde::{Deserialize, Serialize};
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
#[allow(dead_code)]
enum PromptKind {
    Open,
    SaveAs,
    SaveRename,
    SaveAsRename,
    RenameProject,
}

struct FilePrompt {
    kind: PromptKind,
    input: Vec<char>,
    cursor: usize,
    error: Option<String>,
    cwd: PathBuf,
    output: Vec<String>,
    output_scroll: usize,
    history: Vec<String>,
    history_pos: Option<usize>,
    history_draft: Vec<char>,
    results: Vec<crate::filecmd::FileEntry>,
    selected_result: Option<usize>,
}

impl FilePrompt {
    fn apply_command_result(&mut self, res: crate::filecmd::CommandResult) {
        if let Some(cwd) = res.new_cwd {
            self.cwd = cwd;
        }
        self.output = res.output;
        self.output_scroll = 0;
        self.error = res.error;
        self.input.clear();
        self.cursor = 0;
        self.results = res.entries;
        self.selected_result = None;
        self.history_pos = None;
    }

    fn enter_directory(&mut self, dir: PathBuf, zh: bool) {
        self.cwd = dir;
        self.input.clear();
        self.cursor = 0;
        self.output.clear();
        self.output_scroll = 0;
        self.error = None;
        self.selected_result = None;
        self.results.clear();
        let res = crate::filecmd::run_file_command(&self.cwd, "ls", zh);
        self.apply_command_result(res);
    }

    fn select_result(&mut self, delta: i32) -> bool {
        if self.results.is_empty() {
            return false;
        }
        let len = self.results.len() as i32;
        let next = match self.selected_result {
            None => {
                if delta < 0 {
                    len - 1
                } else {
                    0
                }
            }
            Some(i) => (i as i32 + delta).clamp(0, len - 1),
        } as usize;
        self.selected_result = Some(next);
        self.input = self.results[next].path.chars().collect();
        self.cursor = self.input.len();
        self.error = None;
        true
    }

    fn results_navigation_active(&self) -> bool {
        !self.results.is_empty()
            && (self.input.is_empty() || self.selected_result.is_some())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
enum InputMode {
    Piano,
    Jianpu,
}

#[allow(dead_code)]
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

#[derive(Clone)]
struct ProjectSnapshot {
    song: Song,
    current_path: Option<PathBuf>,
    file_format: Option<FileFormat>,
    file_size: u64,
    dirty: bool,
}

struct NotePanel {
    input: Vec<char>,
    cursor: usize,
    error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteField {
    Note,
    Instrument,
    Effect,
}

fn note_panel_input_window(input: &[char], cursor: usize, input_w: usize) -> (String, String) {
    let cursor = cursor.min(input.len());
    let input_w = input_w.max(1);
    let start = if cursor > input_w { cursor - input_w } else { 0 };
    let end = (start + input_w).min(input.len());
    let before: String = input[start..cursor.min(end)].iter().collect();
    let after: String = input[cursor.min(end)..end].iter().collect();
    (before, after)
}

fn note_panel_field(input: &[char], cursor: usize) -> NoteField {
    let cursor = cursor.min(input.len());
    let expected = [3usize, 2usize, 3usize];
    let has_space = input.iter().any(|c| c.is_whitespace());
    if !has_space {
        return if cursor < 3 {
            NoteField::Note
        } else if cursor < 5 {
            NoteField::Instrument
        } else {
            NoteField::Effect
        };
    }
    let mut tokens: Vec<(usize, usize)> = Vec::new();
    let mut i = 0usize;
    while i < input.len() {
        while i < input.len() && input[i].is_whitespace() {
            i += 1;
        }
        let start = i;
        while i < input.len() && !input[i].is_whitespace() {
            i += 1;
        }
        if i > start {
            tokens.push((start, i));
        }
    }
    if tokens.is_empty() {
        return NoteField::Note;
    }
    let mut field_idx = 0usize;
    for (start, end) in tokens {
        if cursor <= end {
            if cursor == end
                && end.saturating_sub(start) >= expected[field_idx.min(2)]
                && field_idx < 2
            {
                field_idx += 1;
            } else if cursor == end
                && end.saturating_sub(start) >= expected[field_idx.min(2)]
                && field_idx >= 2
            {
                field_idx = 2;
            }
            return match field_idx {
                0 => NoteField::Note,
                1 => NoteField::Instrument,
                _ => NoteField::Effect,
            };
        }
        field_idx += 1;
    }
    match field_idx {
        0 => NoteField::Note,
        1 => NoteField::Instrument,
        _ => NoteField::Effect,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CloseStage {
    SavePrompt,
    ExitPrompt,
}

struct ClosePrompt {
    stage: CloseStage,
    selected: usize,
}

struct PatternSearchPanel {
    query: Vec<char>,
    cursor: usize,
    selected: usize,
    scroll_x: usize,
}

#[derive(Clone, Serialize, Deserialize)]
enum LayoutNode {
    Leaf(usize),
    Split {
        axis: u8, // 0 = horizontal split (left/right), 1 = vertical split (top/bottom)
        ratio: f32,
        first: Box<LayoutNode>,
        second: Box<LayoutNode>,
    },
}

#[derive(Clone, Serialize, Deserialize)]
struct LayoutConfig {
    root: LayoutNode,
}

impl LayoutNode {
    fn contains(&self, target: usize) -> bool {
        match self {
            LayoutNode::Leaf(id) => *id == target,
            LayoutNode::Split { first, second, .. } => {
                first.contains(target) || second.contains(target)
            }
        }
    }

    fn layout(&self, area: Rect, out: &mut [Rect; 6]) {
        match self {
            LayoutNode::Leaf(id) => {
                if *id < 6 {
                    out[*id] = area;
                }
            }
            LayoutNode::Split { axis, ratio, first, second } => {
                let (a, b) = split_layout_area(area, *axis, *ratio);
                first.layout(a, out);
                second.layout(b, out);
            }
        }
    }

    fn adjust(&mut self, target: usize, want_axis: u8, sign: i32, delta: f32) -> bool {
        match self {
            LayoutNode::Leaf(_) => false,
            LayoutNode::Split { axis, ratio, first, second } => {
                let in_first = first.contains(target);
                let in_second = second.contains(target);
                if !in_first && !in_second {
                    return false;
                }
                let child = if in_first { first.as_mut() } else { second.as_mut() };
                if child.adjust(target, want_axis, sign, delta) {
                    return true;
                }
                if *axis == want_axis {
                    let change = if in_first {
                        sign as f32 * delta
                    } else {
                        -sign as f32 * delta
                    };
                    *ratio = (*ratio + change).clamp(0.05, 0.95);
                    return true;
                }
                false
            }
        }
    }

    fn swap_leaves(&mut self, a: usize, b: usize) {
        match self {
            LayoutNode::Leaf(id) => {
                if *id == a {
                    *id = b;
                } else if *id == b {
                    *id = a;
                }
            }
            LayoutNode::Split { first, second, .. } => {
                first.swap_leaves(a, b);
                second.swap_leaves(a, b);
            }
        }
    }
}

fn split_layout_area(area: Rect, axis: u8, ratio: f32) -> (Rect, Rect) {
    let r = ratio.clamp(0.05, 0.95);
    if axis == 0 {
        let w = ((area.width as f32 * r).round() as u16).clamp(1, area.width.saturating_sub(1).max(1));
        let first = Rect::new(area.x, area.y, w, area.height);
        let second = Rect::new(area.x + w, area.y, area.width.saturating_sub(w), area.height);
        (first, second)
    } else {
        let h = ((area.height as f32 * r).round() as u16).clamp(1, area.height.saturating_sub(1).max(1));
        let first = Rect::new(area.x, area.y, area.width, h);
        let second = Rect::new(area.x, area.y + h, area.width, area.height.saturating_sub(h));
        (first, second)
    }
}

fn find_layout_neighbor(rects: &[Rect; 6], panel: usize, dx: i32, dy: i32) -> Option<usize> {
    let r = rects.get(panel).copied()?;
    if r.width == 0 || r.height == 0 {
        return None;
    }
    let mut best: Option<(usize, u32)> = None;
    for (i, o) in rects.iter().enumerate() {
        if i == panel || o.width == 0 || o.height == 0 {
            continue;
        }
        let overlap_x = (r.x + r.width).min(o.x + o.width).saturating_sub(r.x.max(o.x)) as u32;
        let overlap_y = (r.y + r.height).min(o.y + o.height).saturating_sub(r.y.max(o.y)) as u32;
        let (touching, overlap) = if dx < 0 {
            (o.x + o.width == r.x, overlap_y)
        } else if dx > 0 {
            (o.x == r.x + r.width, overlap_y)
        } else if dy < 0 {
            (o.y + o.height == r.y, overlap_x)
        } else {
            (o.y == r.y + r.height, overlap_x)
        };
        if touching && overlap > 0 {
            if best.map(|(_, s)| overlap > s).unwrap_or(true) {
                best = Some((i, overlap));
            }
        }
    }
    best.map(|(i, _)| i)
}

fn default_layout_tree() -> LayoutNode {
    let body = Rect::new(0, 0, 120, 40);
    let rects = [
        Rect::new(0, 0, 78, 8),
        Rect::new(0, 8, 78, 32),
        Rect::new(78, 0, 42, 8),
        Rect::new(78, 8, 42, 14),
        Rect::new(78, 22, 42, 10),
        Rect::new(78, 32, 42, 8),
    ];
    auto_layout_tree(true, body, &rects).root
}

fn chain_layout(ids: &[usize], heights: &[u16]) -> LayoutNode {
    if ids.len() == 1 {
        return LayoutNode::Leaf(ids[0]);
    }
    let total: u32 = heights.iter().map(|h| *h as u32).sum::<u32>().max(1);
    let ratio = (heights[0] as f32 / total as f32).clamp(0.05, 0.95);
    LayoutNode::Split {
        axis: 1,
        ratio,
        first: Box::new(LayoutNode::Leaf(ids[0])),
        second: Box::new(chain_layout(&ids[1..], &heights[1..])),
    }
}

fn auto_layout_tree(wide: bool, body: Rect, rects: &[Rect; 6]) -> LayoutConfig {
    let bw = body.width.max(1) as f32;
    let bh = body.height.max(1) as f32;
    if wide {
        let left_w = rects[1].width.max(1) as f32;
        let root_ratio = (left_w / bw).clamp(0.05, 0.95);
        let left_ratio = (rects[0].height as f32 / bh).clamp(0.05, 0.95);
        let right_heights = [
            rects[2].height.max(1),
            rects[3].height.max(1),
            rects[4].height.max(1),
            rects[5].height.max(1),
        ];
        let right = chain_layout(&[2, 3, 4, 5], &right_heights);
        let left = LayoutNode::Split {
            axis: 1,
            ratio: left_ratio,
            first: Box::new(LayoutNode::Leaf(0)),
            second: Box::new(LayoutNode::Leaf(1)),
        };
        LayoutConfig {
            root: LayoutNode::Split {
                axis: 0,
                ratio: root_ratio,
                first: Box::new(left),
                second: Box::new(right),
            },
        }
    } else {
        let heights = [
            rects[0].height.max(1),
            rects[1].height.max(1),
            rects[2].height.max(1),
            rects[3].height.max(1),
            rects[4].height.max(1),
            rects[5].height.max(1),
        ];
        LayoutConfig {
            root: chain_layout(&[0, 1, 2, 3, 4, 5], &heights),
        }
    }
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
    #[allow(dead_code)]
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
    shortcuts_query: Vec<char>,
    shortcuts_cursor: usize,
    shortcuts_selected: usize,
    clipboard: Option<Cell>,
    loop_start: Option<usize>,
    loop_end: Option<usize>,
    loop_record_active: bool,
    note_panel: Option<NotePanel>,
    pattern_search: Option<PatternSearchPanel>,
    search_view_width: usize,
    search_content_width: usize,
    show_export: bool,
    export_selected: usize,
    close_prompt: Option<ClosePrompt>,
    project_stack: Vec<ProjectSnapshot>,
    maximized: bool,
    theme_id: usize,
    layout_config: Option<LayoutConfig>,
    layout_edit: bool,
    layout_selected: usize,
    layout_before_edit: Option<LayoutConfig>,
    panel_rects: [Rect; 6],
    last_body_rect: Rect,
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
        let initial_theme_id = crate::i18n::load_theme_id() % Theme::preset_count();
        let initial_theme = if initial_theme_id == 0 {
            Theme::auto()
        } else {
            Theme::preset(initial_theme_id)
        };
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
            theme: initial_theme,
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
            shortcuts_query: Vec::new(),
            shortcuts_cursor: 0,
            shortcuts_selected: 0,
            clipboard: None,
            loop_start: None,
            loop_end: None,
            loop_record_active: false,
            note_panel: None,
            pattern_search: None,
            search_view_width: 0,
            search_content_width: 0,
            show_export: false,
            export_selected: 0,
            close_prompt: None,
            project_stack: Vec::new(),
            maximized: false,
            theme_id: initial_theme_id,
            layout_config: load_layout_config(),
            layout_edit: false,
            layout_selected: 0,
            layout_before_edit: None,
            panel_rects: [Rect::default(); 6],
            last_body_rect: Rect::default(),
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
        let full_prefix = 4usize;
        let compact_prefix = 3usize;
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
    fn toggle_input_mode(&mut self) {
        self.input_mode = self.input_mode.toggle();
        self.jianpu_accidental = 0;
        let name = self.input_mode.label(self.lang).to_string();
        self.set_msg_bi(
            format!("Note input: {name}"),
            format!("音符输入模式：{name}"),
        );
    }

    #[allow(dead_code)]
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
        self.show_help = false;
        self.show_shortcuts = true;
        self.shortcuts_group = None;
        self.shortcuts_query.clear();
        self.shortcuts_cursor = 0;
        self.shortcuts_selected = 0;
        self.shortcuts_scroll = 0;
    }

    fn shortcut_help_rows(&self) -> Vec<(String, String)> {
        let groups = shortcuts::groups(self.lang);
        let mut rows: Vec<(String, String)> = Vec::new();
        for (gi, group) in groups.iter().enumerate() {
            if self.focus != Focus::Pattern && gi > 0 {
                continue;
            }
            let _ = group.title;
            for (key, desc) in &group.rows {
                rows.push(((*key).to_string(), (*desc).to_string()));
            }
        }
        let query: String = self.shortcuts_query.iter().collect::<String>().to_lowercase();
        if query.trim().is_empty() {
            return rows;
        }
        let mut filtered: Vec<(String, String)> = rows
            .into_iter()
            .filter(|(key, desc)| {
                key.to_lowercase().contains(&query) || desc.to_lowercase().contains(&query)
            })
            .collect();
        for (key, desc) in shortcuts::canceled(self.lang) {
            let tag = format!("[{}] {key}", self.tr("CANCELLED", "已取消"));
            if tag.to_lowercase().contains(&query) || desc.to_lowercase().contains(&query) {
                filtered.push((tag, desc.to_string()));
            }
        }
        filtered
    }

    fn handle_shortcuts_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl
            && (key.code == KeyCode::F(12)
                || matches!(key.code, KeyCode::Char('?') | KeyCode::Char('/')))
        {
            self.show_shortcuts = false;
            self.set_msg_bi("Help panel closed".into(), "已关闭帮助面板".into());
            return true;
        }
        if key.code == KeyCode::Esc {
            self.show_shortcuts = false;
            self.set_msg_bi("Help panel closed".into(), "已关闭帮助面板".into());
            return true;
        }
        let rows = self.shortcut_help_rows();
        match key.code {
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                self.shortcuts_selected = self.shortcuts_selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                if !rows.is_empty() {
                    self.shortcuts_selected = (self.shortcuts_selected + 1).min(rows.len() - 1);
                }
            }
            KeyCode::Enter => {
                if let Some((key_text, _)) = rows.get(self.shortcuts_selected).cloned() {
                    self.show_shortcuts = false;
                    if let Some(ev) = shortcut_to_key_event(&key_text) {
                        return self.handle_key(ev);
                    }
                    self.set_msg_bi(
                        format!("Shortcut '{key_text}' cannot be executed automatically (needs context / multi-key)"),
                        format!("快捷键 '{key_text}' 无法自动执行（需要上下文或多键输入）"),
                    );
                }
            }
            KeyCode::Backspace => {
                if self.shortcuts_cursor > 0 {
                    self.shortcuts_cursor -= 1;
                    self.shortcuts_query.remove(self.shortcuts_cursor);
                    self.shortcuts_selected = 0;
                    self.shortcuts_scroll = 0;
                }
            }
            KeyCode::Delete => {
                if self.shortcuts_cursor < self.shortcuts_query.len() {
                    self.shortcuts_query.remove(self.shortcuts_cursor);
                    self.shortcuts_selected = 0;
                    self.shortcuts_scroll = 0;
                }
            }
            KeyCode::Left => self.shortcuts_cursor = self.shortcuts_cursor.saturating_sub(1),
            KeyCode::Right => {
                if self.shortcuts_cursor < self.shortcuts_query.len() {
                    self.shortcuts_cursor += 1;
                }
            }
            KeyCode::Home => self.shortcuts_cursor = 0,
            KeyCode::End => self.shortcuts_cursor = self.shortcuts_query.len(),
            KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
                self.shortcuts_query.clear();
                self.shortcuts_cursor = 0;
                self.shortcuts_selected = 0;
                self.shortcuts_scroll = 0;
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                self.shortcuts_query.insert(self.shortcuts_cursor, c);
                self.shortcuts_cursor += 1;
                self.shortcuts_selected = 0;
                self.shortcuts_scroll = 0;
            }
            _ => {}
        }
        true
    }

    fn draw_shortcuts(&mut self, frame: &mut Frame, area: Rect) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let theme = self.theme;
        let focus_name = match self.focus {
            Focus::Pattern => self.tr("Pattern", "编曲窗口"),
            Focus::Control => self.tr("Song & Instrument", "歌曲与乐器窗口"),
            Focus::History => self.tr("History", "历史记录窗口"),
        };
        let title = format!(" {} · {} · Ctrl+F12 ", self.tr("WINDOW HELP", "当前窗口帮助"), focus_name);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(title, theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 {
            return;
        }
        let rows = self.shortcut_help_rows();
        if self.shortcuts_selected >= rows.len() {
            self.shortcuts_selected = rows.len().saturating_sub(1);
        }
        let list_h = inner.height.saturating_sub(3) as usize;
        if self.shortcuts_selected < self.shortcuts_scroll {
            self.shortcuts_scroll = self.shortcuts_selected;
        } else if list_h > 0 && self.shortcuts_selected >= self.shortcuts_scroll + list_h {
            self.shortcuts_scroll = self.shortcuts_selected + 1 - list_h;
        }
        let max_scroll = rows.len().saturating_sub(list_h);
        self.shortcuts_scroll = self.shortcuts_scroll.min(max_scroll);
        let query: String = self.shortcuts_query.iter().collect();
        let width = inner.width as usize;
        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(vec![
            Span::styled(format!(" {}: ", self.tr("Search", "搜索")), theme.accent_style()),
            Span::styled(query, theme.text_style()),
            Span::styled("▌", theme.selected_bold_style()),
            Span::styled(
                format!("  ({} {})", rows.len(), self.tr("results", "条结果")),
                theme.muted_style(),
            ),
        ]));
        lines.push(Line::from(Span::styled(
            self.tr(
                "Type English/keyword to filter · ↑↓/j/k select · Enter execute command · Esc close",
                "输入英文/关键字筛选 · ↑↓/j/k 选择 · Enter 执行对应命令 · Esc 关闭",
            ),
            theme.muted_style(),
        )));
        let key_w = 22usize.min(width.saturating_sub(4).max(8));
        let desc_space = width.saturating_sub(key_w + 4);
        for (idx, (key, desc)) in rows
            .iter()
            .enumerate()
            .skip(self.shortcuts_scroll)
            .take(list_h)
        {
            let selected = idx == self.shortcuts_selected;
            let key_fit = truncate_display(key, key_w);
            let desc_fit = truncate_display(desc, desc_space.max(1));
            let mut spans = vec![
                Span::styled(
                    if selected { "▸ " } else { "  " },
                    if selected { theme.selected_style() } else { theme.muted_style() },
                ),
                Span::styled(
                    format!("{key_fit:<key_w$}"),
                    if selected { theme.selected_style() } else { theme.accent_style() },
                ),
            ];
            spans.push(Span::styled(
                format!(" {desc_fit}"),
                if selected { theme.selected_style() } else { theme.text_style() },
            ));
            lines.push(Line::from(spans));
        }
        frame.render_widget(Paragraph::new(lines), inner);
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
                "Channel is muted (s to enable)".into(),
                "通道已关闭（按 s 启用）".into(),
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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
                "Key audition: off (silent editing; f/g still audition)".into(),
                "按键发声：关（静默编辑；f/g 仍可显式试听）".into(),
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
            let row_loop = match (self.loop_start, self.loop_end) {
                (Some(s), Some(e)) if s <= e => Some((self.order_slot, s, e)),
                _ => None,
            };
            let start_row = row_loop.map(|(_, s, _)| s).unwrap_or(self.cursor_row);
            self.audio
                .play_with_loop(self.order_slot, start_row, row_loop);
            self.refresh_shared();
            let order = self.order_slot + 1;
            let total = self.song.order.len();
            let pat = self.pattern_index() + 1;
            let loop_on = self.song.loop_song;
            let loop_text = row_loop
                .map(|(_, s, e)| format!("rows {}-{}", s + 1, e + 1))
                .unwrap_or_else(|| format!("row {}", start_row + 1));
            self.set_msg_bi(
                format!("Playing order {order}/{total} · pattern {pat} · {loop_text} · loop={loop_on}"),
                format!("播放中 顺序 {order}/{total} · Pattern {pat} · {loop_text} · 循环={loop_on}"),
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
            PromptKind::RenameProject | PromptKind::Open => PathBuf::new(),
        }
    }

    fn open_prompt(&mut self, kind: PromptKind) {
        let text = if kind == PromptKind::Open {
            String::new()
        } else if kind == PromptKind::RenameProject {
            self.song.title.clone()
        } else {
            self.default_save_path(kind).display().to_string()
        };
        self.show_help = false;
        let cwd = if kind == PromptKind::Open {
            std::env::current_dir()
                .map(|p| fs::canonicalize(&p).unwrap_or(p))
                .unwrap_or_else(|_| PathBuf::from("."))
        } else {
            PathBuf::from(".")
        };
        self.file_prompt = Some(FilePrompt {
            kind,
            cursor: text.chars().count(),
            input: text.chars().collect(),
            error: None,
            cwd,
            output: Vec::new(),
            output_scroll: 0,
            history: Vec::new(),
            history_pos: None,
            history_draft: Vec::new(),
            results: Vec::new(),
            selected_result: None,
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
        self.loop_start = None;
        self.loop_end = None;
        self.loop_record_active = false;
        self.clipboard = None;
        self.focus = Focus::Pattern;
        self.reset_history();
        self.reset_view_after_load();
        self.audio.update_song(&self.song);
        self.refresh_shared();
    }

    fn new_project(&mut self) {
        self.push_project_snapshot();
        self.reset_to_blank_project();
        self.set_msg_bi("New blank project created".into(), "已新建空白工程".into());
    }

    #[allow(dead_code)]
    fn close_project(&mut self) {
        self.reset_to_blank_project();
        self.set_msg_bi("Project closed".into(), "已关闭项目".into());
    }

    #[allow(dead_code)]
    fn prompt_confirm(&mut self, kind: PromptKind, raw: &str) -> Result<(), String> {
        self.prompt_confirm_at(kind, raw, None)
    }

    fn prompt_confirm_at(
        &mut self,
        kind: PromptKind,
        raw: &str,
        base_dir: Option<&Path>,
    ) -> Result<(), String> {
        let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
        if kind == PromptKind::RenameProject {
            if trimmed.is_empty() {
                return Err(self.tr("Project name is empty", "项目名称不能为空").to_string());
            }
            self.song.title = trimmed.chars().take(80).collect();
            self.dirty = true;
            self.sync_song();
            self.record_history(
                format!("Rename project: {}", self.song.title),
                format!("重命名项目：{}", self.song.title),
            );
            let title = self.song.title.clone();
            self.set_msg_bi(format!("Project renamed: {title}"), format!("项目已重命名：{title}"));
            return Ok(());
        }
        if trimmed.is_empty() {
            return Err(self.tr("Path is empty", "路径不能为空").to_string());
        }
        let mut path = expand_path(trimmed);
        if kind == PromptKind::Open {
            let resolved = if path.is_absolute() {
                path.clone()
            } else if let Some(base) = base_dir {
                base.join(&path)
            } else {
                std::env::current_dir()
                    .map(|c| c.join(&path))
                    .unwrap_or_else(|_| path.clone())
            };
            let resolved = fs::canonicalize(&resolved).unwrap_or(resolved);
            let imp = import_file(&resolved)?;
            self.push_project_snapshot();
            self.audio.stop();
            self.song = imp.song;
            self.song.clamp();
            self.current_path = Some(resolved.clone());
            self.file_format = Some(imp.format);
            self.file_size = fs::metadata(&resolved).map(|m| m.len()).unwrap_or(0);
            let path = resolved;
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
            PromptKind::RenameProject | PromptKind::Open => {}
        }
        Ok(())
    }

    fn handle_prompt_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C')) {
            return false;
        }
        let Some(mut prompt) = self.file_prompt.take() else { return true; };
        let zh = self.lang.is_zh();
        let results_nav = prompt.kind == PromptKind::Open && prompt.results_navigation_active();
        match key.code {
            KeyCode::Esc => {
                self.set_msg_bi("Cancelled".into(), "已取消".into());
            }
            KeyCode::Enter => {
                let raw: String = prompt.input.iter().collect();
                if prompt.kind == PromptKind::Open {
                    let trimmed = raw.trim().to_string();
                    let selected_token = prompt
                        .selected_result
                        .and_then(|i| prompt.results.get(i))
                        .map(|e| e.path.clone());
                    let selected_matches_input =
                        selected_token.as_deref() == Some(trimmed.as_str());
                    if crate::filecmd::is_file_command(&raw) && !selected_matches_input {
                        if !trimmed.is_empty() {
                            prompt.history.push(trimmed);
                            prompt.history_pos = None;
                            prompt.history_draft.clear();
                        }
                        let res = crate::filecmd::run_file_command(
                            &prompt.cwd,
                            &raw,
                            zh,
                        );
                        prompt.apply_command_result(res);
                        self.file_prompt = Some(prompt);
                        return true;
                    }
                    let norm = trimmed.trim_matches('"').trim_matches('\'').to_string();
                    let target_raw = if norm.is_empty() {
                        selected_token.clone().unwrap_or_default()
                    } else {
                        norm
                    };
                    if target_raw.is_empty() {
                        prompt.error = Some(if zh {
                            "路径为空".into()
                        } else {
                            "Path is empty".into()
                        });
                        self.file_prompt = Some(prompt);
                        return true;
                    }
                    let mut chosen_raw = target_raw.clone();
                    let mut resolved = crate::filecmd::expand_user_path(&chosen_raw);
                    if !resolved.is_absolute() {
                        resolved = prompt.cwd.join(&resolved);
                    }
                    resolved = fs::canonicalize(&resolved).unwrap_or(resolved);
                    if !resolved.exists() {
                        // Typed name may match a path/name shown by the latest ls or Tab list.
                        let target_trim = target_raw.trim_end_matches('/');
                        let mut matches: Vec<usize> = prompt
                            .results
                            .iter()
                            .enumerate()
                            .filter(|(_, e)| {
                                e.path == target_raw
                                    || e.name == target_raw
                                    || e.path.trim_end_matches('/') == target_trim
                                    || e.name == target_trim
                            })
                            .map(|(i, _)| i)
                            .collect();
                        matches.sort_unstable();
                        matches.dedup();
                        if matches.len() == 1 {
                            let idx = matches[0];
                            chosen_raw = prompt.results[idx].path.clone();
                            prompt.selected_result = Some(idx);
                            let mut rp = crate::filecmd::expand_user_path(&chosen_raw);
                            if !rp.is_absolute() {
                                rp = prompt.cwd.join(&rp);
                            }
                            resolved = fs::canonicalize(&rp).unwrap_or(rp);
                        }
                    }
                    if resolved.is_dir() {
                        if let Ok(canon) = fs::canonicalize(&resolved) {
                            prompt.enter_directory(canon, zh);
                            self.file_prompt = Some(prompt);
                            return true;
                        }
                    }
                    let base = Some(prompt.cwd.clone());
                    match self.prompt_confirm_at(PromptKind::Open, &chosen_raw, base.as_deref()) {
                        Ok(()) => {}
                        Err(e) => {
                            prompt.error = Some(e);
                            self.file_prompt = Some(prompt);
                        }
                    }
                    return true;
                }
                let base = if prompt.kind == PromptKind::Open {
                    Some(prompt.cwd.clone())
                } else {
                    None
                };
                match self.prompt_confirm_at(prompt.kind, &raw, base.as_deref()) {
                    Ok(()) => {}
                    Err(e) => {
                        prompt.error = Some(e);
                        self.file_prompt = Some(prompt);
                    }
                }
            }
            KeyCode::Tab if prompt.kind == PromptKind::Open => {
                let res = crate::filecmd::complete_open_path(
                    &prompt.cwd,
                    &prompt.input,
                    prompt.cursor,
                    zh,
                );
                prompt.input = res.input;
                prompt.cursor = res.cursor;
                prompt.error = res.error;
                prompt.selected_result = None;
                if !res.output.is_empty() {
                    prompt.output = res.output;
                    prompt.output_scroll = 0;
                    prompt.results = res.entries;
                }
                self.file_prompt = Some(prompt);
            }
            KeyCode::Up if results_nav => {
                prompt.select_result(-1);
                self.file_prompt = Some(prompt);
            }
            KeyCode::Down if results_nav => {
                prompt.select_result(1);
                self.file_prompt = Some(prompt);
            }
            KeyCode::Up if prompt.kind == PromptKind::Open && !prompt.history.is_empty() => {
                let pos = match prompt.history_pos {
                    Some(p) => p,
                    None => {
                        prompt.history_draft = prompt.input.clone();
                        prompt.history.len() - 1
                    }
                };
                prompt.history_pos = Some(pos);
                prompt.input = prompt.history[pos].chars().collect();
                prompt.cursor = prompt.input.len();
                prompt.error = None;
                prompt.selected_result = None;
                self.file_prompt = Some(prompt);
            }
            KeyCode::Down if prompt.kind == PromptKind::Open && prompt.history_pos.is_some() => {
                let pos = prompt.history_pos.unwrap_or(0);
                if pos + 1 < prompt.history.len() {
                    prompt.history_pos = Some(pos + 1);
                    prompt.input = prompt.history[pos + 1].chars().collect();
                } else {
                    prompt.history_pos = None;
                    prompt.input = prompt.history_draft.clone();
                }
                prompt.cursor = prompt.input.len();
                prompt.error = None;
                prompt.selected_result = None;
                self.file_prompt = Some(prompt);
            }
            KeyCode::PageUp if prompt.kind == PromptKind::Open => {
                prompt.output_scroll = prompt.output_scroll.saturating_sub(5);
                self.file_prompt = Some(prompt);
            }
            KeyCode::PageDown if prompt.kind == PromptKind::Open => {
                prompt.output_scroll = (prompt.output_scroll + 5)
                    .min(prompt.output.len().saturating_sub(1));
                self.file_prompt = Some(prompt);
            }
            KeyCode::Backspace => {
                if prompt.cursor > 0 {
                    prompt.cursor -= 1;
                    prompt.input.remove(prompt.cursor);
                    prompt.error = None;
                    prompt.selected_result = None;
                }
                self.file_prompt = Some(prompt);
            }
            KeyCode::Delete => {
                if prompt.cursor < prompt.input.len() {
                    prompt.input.remove(prompt.cursor);
                    prompt.error = None;
                    prompt.selected_result = None;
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
                prompt.selected_result = None;
                self.file_prompt = Some(prompt);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                prompt.input.insert(prompt.cursor, c);
                prompt.cursor += 1;
                prompt.error = None;
                prompt.selected_result = None;
                self.file_prompt = Some(prompt);
            }
            _ => {
                self.file_prompt = Some(prompt);
            }
        }
        true
    }

    fn draw_prompt(&mut self, frame: &mut Frame, area: Rect) {
        let theme = self.theme;
        let zh = self.lang.is_zh();
        let supported = supported_formats_hint();
        let Some(prompt) = self.file_prompt.as_ref() else { return; };
        let kind = prompt.kind;
        let (title, desc, hint) = match kind {
            PromptKind::Open => {
                if zh {
                    (
                        "打开 / 导入文件".to_string(),
                        "输入文件路径打开/导入，或输入文件命令查找、切换目录和调整权限。".to_string(),
                        format!("当前目录：{} · 支持格式：{}", prompt.cwd.display(), supported),
                    )
                } else {
                    (
                        "Open / Import File".to_string(),
                        "Enter a file path to open/import, or run file commands to browse, change directory and adjust permissions.".to_string(),
                        format!("cwd: {} · Formats: {}", prompt.cwd.display(), supported),
                    )
                }
            }
            PromptKind::SaveAs => if zh {
                ("另存为".into(), "保存到新路径，并把当前编辑文件切换到新文件（原文件保留）。".into(), "输入 .json 路径；省略扩展名会自动追加 .json。".into())
            } else {
                ("Save As".into(), "Save to a new path and switch the current project to the new file (original kept).".into(), "Enter a .json path (extension added automatically if omitted).".into())
            },
            PromptKind::SaveRename => if zh {
                ("保存并重命名".into(), "保存到新路径，重命名当前文件（删除旧的 JSON 文件）并切换过去。".into(), "输入新的 .json 路径。".into())
            } else {
                ("Save + Rename".into(), "Save to a new path, rename the current JSON file (old removed) and switch to it.".into(), "Enter the new .json path.".into())
            },
            PromptKind::SaveAsRename => if zh {
                ("另存并重命名（副本）".into(), "另存一份新文件名副本（保留原文件与当前编辑路径）。".into(), "输入副本 .json 路径。".into())
            } else {
                ("Save As + Rename (copy)".into(), "Save a renamed copy while keeping the original file and current project path.".into(), "Enter the copy .json path.".into())
            },
            PromptKind::RenameProject => if zh {
                ("重命名项目".into(), "修改当前项目名称（显示在顶栏与导出文件名中）。".into(), "输入新的项目名称后回车。".into())
            } else {
                ("Rename Project".into(), "Change the current project title (shown in header and export filename).".into(), "Enter the new project name and press Enter.".into())
            },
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
        let width = inner.width.max(1) as usize;
        let mut lines: Vec<Line> = Vec::new();
        push_wrapped_styled(&mut lines, &desc, theme.text_style(), width);
        let input_w = width.saturating_sub(4).max(1);
        let (before, after) = note_panel_input_window(&prompt.input, prompt.cursor, input_w);
        lines.push(Line::from(vec![
            Span::styled(" > ", theme.accent_style()),
            Span::styled(before, theme.text_style()),
            Span::styled("▌", theme.selected_bold_style()),
            Span::styled(after, theme.text_style()),
        ]));
        push_wrapped_styled(&mut lines, &hint, theme.muted_style(), width);
        let keys_hint = if kind == PromptKind::Open {
            if zh {
                "Enter 打开选中项/输入路径 · Esc 取消 · Ctrl+U 清空 · Tab 补全路径 · ↑/↓ 选择结果/历史 · PgUp/PgDn 滚动输出 · 命令：ls / cd / pwd / chmod / help"
            } else {
                "Enter open selected/typed path · Esc cancel · Ctrl+U clear · Tab complete path · ↑/↓ select result/history · PgUp/PgDn scroll output · commands: ls / cd / pwd / chmod / help"
            }
        } else if zh {
            "Enter 确认 · Esc 取消 · Ctrl+U 清空 · ←/→ Home/End 光标 · Backspace/Delete 删除"
        } else {
            "Enter confirm · Esc cancel · Ctrl+U clear · ←/→ Home/End cursor · Backspace/Delete erase"
        };
        push_wrapped_styled(&mut lines, keys_hint, theme.muted_style(), width);
        if let Some(err) = &prompt.error {
            push_wrapped_styled(&mut lines, &format!(" ! {err}"), theme.error_style(), width);
        }
        let mut clamped_scroll: Option<usize> = None;
        if kind == PromptKind::Open && !prompt.output.is_empty() {
            let remain = (inner.height as usize).saturating_sub(lines.len());
            let visible = remain.saturating_sub(1);
            if visible > 0 {
                let total = prompt.output.len();
                let max_start = total.saturating_sub(visible);
                let selected_line = prompt
                    .selected_result
                    .and_then(|i| prompt.results.get(i))
                    .map(|e| e.line)
                    .filter(|line| *line < total);
                let mut start = prompt.output_scroll.min(max_start);
                if let Some(sel_line) = selected_line {
                    if sel_line < start {
                        start = sel_line;
                    } else if sel_line >= start + visible {
                        start = (sel_line + 1 - visible).min(max_start);
                    }
                }
                let end = (start + visible).min(total);
                lines.push(Line::from(Span::styled(
                    format!(
                        "── {} {}-{}/{} · PgUp/PgDn · {} ──",
                        if zh { "输出" } else { "Output" },
                        start + 1,
                        end,
                        total,
                        if zh { "↑/↓ 选择" } else { "↑/↓ select" }
                    ),
                    theme.muted_style(),
                )));
                for idx in start..end {
                    let style = if Some(idx) == selected_line {
                        theme.selected_bold_style()
                    } else {
                        theme.text_style()
                    };
                    lines.push(Line::from(Span::styled(
                        truncate_display(&prompt.output[idx], width),
                        style,
                    )));
                }
                clamped_scroll = Some(start);
            }
        }
        frame.render_widget(Paragraph::new(lines), inner);
        if let Some(scroll) = clamped_scroll {
            if let Some(p) = self.file_prompt.as_mut() {
                p.output_scroll = scroll;
            }
        }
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

    #[allow(dead_code)]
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
        if self.key_audition {
            self.preview_note(midi);
        }
    }

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    #[allow(dead_code)]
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

    fn enter_cell_note_stay(&mut self, midi: u8) {
        if self.last_info.playing && self.follow_playhead {
            self.follow_playhead = false;
        }
        let inst = self.current_inst.min(self.song.instruments.len().saturating_sub(1)) as u8;
        let row = self.cursor_row;
        let ch = self.cursor_ch;
        let pat = self.pattern_index();
        if let Some(cell) = self.song.patterns[pat].rows[row].get_mut(ch) {
            cell.note = CellNote::Note(midi);
            cell.inst = Some(inst);
        }
        let note_text = note_name(midi);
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
        if self.key_audition {
            self.preview_note(midi);
        }
    }

    fn note_off_stay(&mut self) {
        if self.last_info.playing && self.follow_playhead {
            self.follow_playhead = false;
        }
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
    }

    fn cell_octave_key(&mut self, delta: i32) {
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
        let CellNote::Note(m) = cell.note else {
            self.set_msg_bi(
                "Current cell has no note to transpose".into(),
                "当前格没有可调整八度的音符".into(),
            );
            return;
        };
        let next = (m as i32 + delta * 12).clamp(0, 127) as u8;
        cell.note = CellNote::Note(next);
        let note = note_name(next);
        self.sync_song();
        let (en, zh) = (
            format!("Cell octave changed: {note} · CH{} row {}", ch + 1, row + 1),
            format!("当前格八度已调整：{note} · CH{} 第 {} 行", ch + 1, row + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        if self.key_audition {
            self.preview_note(next);
        }
    }

    fn delete_current_row_key(&mut self) {
        let row = self.cursor_row.min(ROWS - 1);
        let pat_idx = self.pattern_index();
        let Some(pattern) = self.song.patterns.get_mut(pat_idx) else { return; };
        pattern.rows.remove(row);
        pattern.rows.push(vec![Cell::default(); CHANNELS]);
        if pattern.row_speeds.len() == ROWS {
            pattern.row_speeds.remove(row);
            pattern.row_speeds.push(None);
        }
        self.sync_song();
        let (en, zh) = (
            format!("Deleted row {} (rows shifted up)", row + 1),
            format!("删除第 {} 行（下方行上移）", row + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn insert_row_below_key(&mut self) {
        let row = self.cursor_row.min(ROWS - 1);
        let pat_idx = self.pattern_index();
        let Some(pattern) = self.song.patterns.get_mut(pat_idx) else { return; };
        if row + 1 >= ROWS {
            self.set_err_bi("Last row cannot insert below".into(), "最后一行下方无法再插入行".into());
            return;
        }
        pattern.rows.insert(row + 1, vec![Cell::default(); CHANNELS]);
        pattern.rows.truncate(ROWS);
        if pattern.row_speeds.len() == ROWS {
            pattern.row_speeds.insert(row + 1, None);
            pattern.row_speeds.truncate(ROWS);
        }
        self.cursor_row = row + 1;
        self.sync_song();
        let (en, zh) = (
            format!("Inserted blank row below row {} (cursor moved)", row + 1),
            format!("在第 {} 行下方插入空白行（光标已移动）", row + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn copy_cell_key(&mut self) {
        let pat = self.pattern_index();
        if let Some(cell) = self
            .song
            .patterns
            .get(pat)
            .and_then(|p| p.rows.get(self.cursor_row))
            .and_then(|r| r.get(self.cursor_ch))
            .copied()
        {
            self.clipboard = Some(cell);
            let code = format!("{}{}{}", cell.note_text(), cell.inst_text(), cell.effect_text());
            self.set_msg_bi(
                format!("Copied cell {} · CH{} row {}", code, self.cursor_ch + 1, self.cursor_row + 1),
                format!("已复制单元格 {} · CH{} 第 {} 行", code, self.cursor_ch + 1, self.cursor_row + 1),
            );
        }
    }

    fn paste_cell_key(&mut self) {
        if self.last_info.playing && self.follow_playhead {
            self.follow_playhead = false;
        }
        let Some(cell) = self.clipboard else {
            self.set_msg_bi("App clipboard is empty".into(), "应用剪贴板为空".into());
            return;
        };
        let row = self.cursor_row;
        let ch = self.cursor_ch;
        let pat = self.pattern_index();
        if let Some(target) = self.song.patterns[pat].rows[row].get_mut(ch) {
            *target = cell;
        }
        self.sync_song();
        let (en, zh) = (
            format!("Pasted cell · CH{} row {}", ch + 1, row + 1),
            format!("已粘贴单元格 · CH{} 第 {} 行", ch + 1, row + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn section_switch_key(&mut self, dir: i32) {
        let mut sections: Vec<(usize, usize)> = self
            .song
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| (s.order, i))
            .collect();
        sections.sort_by_key(|(order, _)| *order);
        if sections.is_empty() {
            self.set_msg_bi("No sections defined".into(), "尚未定义章节".into());
            return;
        }
        let current_pos = sections
            .iter()
            .position(|(order, _)| *order == self.order_slot);
        let next_pos = match current_pos {
            Some(pos) => {
                let n = sections.len() as i32;
                (pos as i32 + dir).clamp(0, n - 1) as usize
            }
            None => {
                if dir < 0 {
                    sections
                        .iter()
                        .rposition(|(order, _)| *order < self.order_slot)
                        .unwrap_or(0)
                } else {
                    sections
                        .iter()
                        .position(|(order, _)| *order > self.order_slot)
                        .unwrap_or(sections.len() - 1)
                }
            }
        };
        let (order, idx) = sections[next_pos];
        self.order_slot = order.min(self.song.order.len().saturating_sub(1));
        let name = self.song.sections[idx].name.clone();
        self.tutorial_page = 0;
        let (en, zh) = (
            format!("Section: {name} (order {})", self.order_slot + 1),
            format!("章节：{name}（顺序 {}）", self.order_slot + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn delete_current_section_key(&mut self) {
        if let Some(idx) = self.section_at_current_order() {
            let name = self.song.sections[idx].name.clone();
            self.delete_section(idx);
            self.set_msg_bi(
                format!("Deleted section: {name}"),
                format!("已删除章节：{name}"),
            );
        } else {
            self.set_err_bi(
                "No section at current order".into(),
                "当前顺序位置没有章节".into(),
            );
        }
    }

    fn insert_section_after_key(&mut self) {
        let max_order_len = self.song.order.len().max(1);
        let cur_idx = self.section_at_current_order();
        let base_order = cur_idx
            .map(|i| self.song.sections[i].order)
            .unwrap_or(self.order_slot);
        let mut new_order = (base_order + 1).min(max_order_len.saturating_sub(1));
        if cur_idx.is_some() && base_order + 1 >= max_order_len {
            if self.song.order.len() < 64 {
                let pat = self
                    .song
                    .order
                    .get(self.order_slot)
                    .copied()
                    .unwrap_or(0);
                self.song.order.push(pat);
                new_order = self.song.order.len() - 1;
            } else {
                self.set_err_bi(
                    "Cannot insert section after last order (limit 64)".into(),
                    "无法在最后一个顺序后新增章节（上限 64）".into(),
                );
                return;
            }
        }
        let insert_at = cur_idx.map(|i| i + 1).unwrap_or_else(|| {
            self.song
                .sections
                .iter()
                .position(|s| s.order > new_order)
                .unwrap_or(self.song.sections.len())
        });
        for sec in self.song.sections.iter_mut().skip(insert_at) {
            if sec.order >= new_order {
                sec.order = (sec.order + 1).min(self.song.order.len().saturating_sub(1));
            }
        }
        let next_num = self.song.sections.len() + 1;
        let new_sec = Section {
            name: format!("Section {next_num}"),
            order: new_order.min(self.song.order.len().saturating_sub(1)),
            speed: None,
            rows: crate::song::ROWS as u16,
        };
        let sec_order = new_sec.order;
        self.song.sections.insert(insert_at, new_sec);
        self.song.clamp();
        self.order_slot = sec_order;
        self.sync_song();
        let name = self.song.sections[insert_at].name.clone();
        let (en, zh) = (
            format!("Inserted & switched to section: {name} (order {})", self.order_slot + 1),
            format!("已新增并切换到章节：{name}（顺序 {}）", self.order_slot + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn adjust_section_speed_key(&mut self, delta: i32) {
        let Some(idx) = self.current_section_index() else {
            self.set_err_bi(
                "No section at current order (cannot adjust section speed)".into(),
                "当前顺序位置没有章节（无法调整章节速度）".into(),
            );
            return;
        };
        let global = self.song.speed;
        let current = self.song.sections[idx].speed.unwrap_or(global) as i32;
        let next_val = (current + delta).clamp(1, 32) as u16;
        let next = if next_val == global { None } else { Some(next_val) };
        self.song.sections[idx].speed = next;
        let name = self.song.sections[idx].name.clone();
        self.sync_song();
        let (en, zh) = self.section_speed_msg(&name, next, global);
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn toggle_loop_key(&mut self) {
        self.song.loop_song = !self.song.loop_song;
        self.sync_song();
        let on = self.song.loop_song;
        let (en, zh) = if on {
            ("Song loop: on".to_string(), "歌曲循环：开".to_string())
        } else {
            ("Song loop: off".to_string(), "歌曲循环：关".to_string())
        };
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn loop_record_start(&mut self) -> bool {
        self.loop_start = Some(self.cursor_row.min(ROWS - 1));
        self.loop_end = None;
        self.loop_record_active = true;
        let row = self.cursor_row + 1;
        self.set_msg_bi(
            format!("Loop start recorded at row {row}; move to end row and press 9 (Esc cancels)"),
            format!("已记录循环起点第 {row} 行；移动到结束行按 9（Esc 取消）"),
        );
        true
    }

    fn loop_record_end(&mut self) -> bool {
        let Some(start) = self.loop_start else {
            self.set_err_bi(
                "Press 8 first to record loop start".into(),
                "请先按 8 记录循环起点".into(),
            );
            return true;
        };
        let row = self.cursor_row.min(ROWS - 1);
        let (s, e) = if row < start { (row, start) } else { (start, row) };
        self.loop_start = Some(s);
        self.loop_end = Some(e);
        self.loop_record_active = false;
        let (en, zh) = (
            format!("Loop range recorded: rows {}-{}", s + 1, e + 1),
            format!("已记录循环段落：第 {}-{} 行", s + 1, e + 1),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
        true
    }

    fn cancel_current_operations(&mut self) -> bool {
        let mut cancelled = false;
        if self.loop_record_active || self.loop_start.is_some() || self.loop_end.is_some() {
            self.loop_start = None;
            self.loop_end = None;
            self.loop_record_active = false;
            cancelled = true;
        }
        if self.audio.is_playing() || self.last_info.playing {
            self.audio.stop();
            self.refresh_shared();
            cancelled = true;
        }
        if self.scope_fullscreen {
            self.scope_fullscreen = false;
            cancelled = true;
        }
        if cancelled {
            self.set_msg_bi("Cancelled current operation".into(), "已取消当前操作".into());
        } else {
            self.set_msg_bi("Nothing to cancel".into(), "没有可取消的操作".into());
        }
        true
    }

    fn parse_note_code(&self, raw: &str) -> Result<Cell, String> {
        let input = raw.trim();
        if input.is_empty() {
            return Err(self.tr("Code is empty", "音符代码不能为空").to_string());
        }
        let upper = input.to_ascii_uppercase();
        if upper == "OFF" {
            return Ok(Cell { note: CellNote::Off, inst: None, effect: Effect::None });
        }
        if matches!(upper.as_str(), "..." | "---" | "CLEAR") {
            return Ok(Cell::default());
        }
        let (note_tok, inst_tok, eff_tok): (String, String, String) = if input.contains(char::is_whitespace) {
            let parts: Vec<&str> = input.split_whitespace().collect();
            if parts.is_empty() || parts.len() > 3 {
                return Err(self.tr(
                    "Use NOTE INST EFFECT, e.g. C-4 04 445",
                    "格式：音符 乐器 效果，例如 C-4 04 445",
                ).to_string());
            }
            (
                parts[0].to_string(),
                parts.get(1).unwrap_or(&"--").to_string(),
                parts.get(2).unwrap_or(&"---").to_string(),
            )
        } else {
            if input.chars().count() < 5 {
                return Err(self.tr(
                    "Compact code needs 8 chars like C-404445 (or OFF)",
                    "紧凑代码需 8 字符，如 C-404445（或 OFF）",
                ).to_string());
            }
            let chars: Vec<char> = upper.chars().collect();
            let note_end = if chars.len() > 2 && matches!(chars[1], '-' | '#') { 3 } else { 1 };
            if chars.len() < note_end + 2 {
                return Err(self.tr("Incomplete note code", "音符代码不完整").to_string());
            }
            let note: String = chars[..note_end].iter().collect();
            let inst: String = chars[note_end..note_end + 2].iter().collect();
            let eff: String = chars[note_end + 2..].iter().collect();
            (note, inst, eff)
        };
        let note = match note_tok.to_ascii_uppercase().as_str() {
            "OFF" => CellNote::Off,
            "..." | "---" => CellNote::Empty,
            _ => match crate::song::parse_note(&note_tok) {
                Some(m) => CellNote::Note(m),
                None => {
                    return Err(format!(
                        "{}: {note_tok}",
                        self.tr("Invalid note (examples: C-4, G-4, C#4, OFF)", "无效音符（示例：C-4、G-4、C#4、OFF）")
                    ));
                }
            },
        };
        let inst = if matches!(inst_tok.as_str(), "--" | ".." | "00") {
            None
        } else {
            let n: u8 = inst_tok.parse().map_err(|_| {
                format!("{}: {inst_tok}", self.tr("Invalid instrument number", "无效乐器编号"))
            })?;
            if n == 0 || n as usize > self.song.instruments.len() {
                return Err(format!(
                    "{}: {n} (1..={})",
                    self.tr("Instrument out of range", "乐器编号超出范围"),
                    self.song.instruments.len()
                ));
            }
            if matches!(note, CellNote::Note(_)) { Some(n - 1) } else { None }
        };
        let effect = self.parse_effect_code(&eff_tok).ok_or_else(|| {
            format!(
                "{}: {eff_tok} (examples: ---, 047, 445, 108, A03)",
                self.tr("Invalid effect code", "无效效果代码")
            )
        })?;
        Ok(Cell { note, inst, effect })
    }

    fn parse_effect_code(&self, code: &str) -> Option<Effect> {
        let c: Vec<char> = code.trim().to_ascii_uppercase().chars().collect();
        if c.len() != 3 {
            return None;
        }
        if c.iter().all(|x| *x == '-' || *x == '.') {
            return Some(Effect::None);
        }
        let param_s: String = c[1..].iter().collect();
        let param = u8::from_str_radix(&param_s, 16).ok()?;
        match c[0] {
            '0' => Some(Effect::Arpeggio(param)),
            '4' => Some(Effect::Vibrato(param)),
            '1' => Some(Effect::SlideUp(param)),
            '2' => Some(Effect::SlideDown(param)),
            'A' => Some(Effect::VolumeSlide(param)),
            _ => None,
        }
    }

    fn supported_note_tokens(&self) -> Vec<String> {
        let mut out = Vec::new();
        let solfege = [
            ("C", "do"),
            ("C#", "#do"),
            ("D", "re"),
            ("D#", "#re"),
            ("E", "mi"),
            ("F", "fa"),
            ("F#", "#fa"),
            ("G", "sol"),
            ("G#", "#sol"),
            ("A", "la"),
            ("A#", "#la"),
            ("B", "si"),
        ];
        for octave in 0..=9u8 {
            for (base, desc) in solfege {
                let token = if base.len() == 1 {
                    format!("{base}-{octave}")
                } else {
                    format!("{base}{octave}")
                };
                if crate::song::parse_note(&token).is_some() {
                    out.push(format!("{token}：{desc}"));
                }
            }
        }
        let zh = self.lang.is_zh();
        out.push(format!("OFF：{}", if zh { "休止" } else { "rest" }));
        out.push(format!("...：{}", if zh { "清空音符" } else { "clear note" }));
        out.push(format!("---：{}", if zh { "清空音符" } else { "clear note" }));
        out
    }

    fn note_support_hint(&self, field: NoteField) -> (String, String) {
        let zh = self.lang.is_zh();
        match field {
            NoteField::Note => (
                if zh { "音符".to_string() } else { "Note".to_string() },
                self.supported_note_tokens().join(" || "),
            ),
            NoteField::Instrument => {
                let mut items: Vec<String> = Vec::new();
                let none = if zh { "无乐器" } else { "no instrument" };
                items.push(format!("--：{none}"));
                items.push(format!("..：{none}"));
                items.push(format!("00：{none}"));
                for (i, inst) in self.song.instruments.iter().enumerate() {
                    items.push(format!("{:02}：{}", i + 1, inst.name));
                }
                (
                    if zh { "乐器".to_string() } else { "Instrument".to_string() },
                    items.join(" || "),
                )
            }
            NoteField::Effect => {
                let items = if zh {
                    vec![
                        "---：无效果",
                        "0xx：琶音 000-0FF 如047",
                        "1xx：滑音加 100-1FF 如108",
                        "2xx：滑音减 200-2FF 如208",
                        "4xx：颤音 400-4FF 如445",
                        "Axx：音量滑 A00-AFF 如A03",
                    ]
                } else {
                    vec![
                        "---：None",
                        "0xx：Arpeggio 000-0FF e.g.047",
                        "1xx：SlideUp 100-1FF e.g.108",
                        "2xx：SlideDown 200-2FF e.g.208",
                        "4xx：Vibrato 400-4FF e.g.445",
                        "Axx：VolumeSlide A00-AFF e.g.A03",
                    ]
                };
                (
                    if zh { "效果".to_string() } else { "Effect".to_string() },
                    items.join(" || "),
                )
            }
        }
    }


    fn open_note_panel(&mut self) {
        let pat = self.pattern_index();
        let cell = self
            .song
            .patterns
            .get(pat)
            .and_then(|p| p.rows.get(self.cursor_row))
            .and_then(|r| r.get(self.cursor_ch))
            .copied()
            .unwrap_or_default();
        let note = match cell.note {
            CellNote::Empty => "...".to_string(),
            CellNote::Off => "OFF".to_string(),
            CellNote::Note(_) => cell.note_text(),
        };
        let inst = cell.inst_text();
        let eff = cell.effect_text();
        let text = format!("{note} {inst} {eff}");
        self.note_panel = Some(NotePanel {
            input: text.chars().collect(),
            cursor: text.chars().count(),
            error: None,
        });
    }

    fn handle_note_panel_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let Some(mut panel) = self.note_panel.take() else { return true; };
        match key.code {
            KeyCode::Esc => {
                self.set_msg_bi("Note panel closed".into(), "已关闭音符面板".into());
            }
            KeyCode::Enter => {
                let raw: String = panel.input.iter().collect();
                match self.parse_note_code(&raw) {
                    Ok(cell) => {
                        let row = self.cursor_row;
                        let ch = self.cursor_ch;
                        let pat = self.pattern_index();
                        if let Some(target) = self.song.patterns[pat].rows[row].get_mut(ch) {
                            *target = cell;
                        }
                        self.sync_song();
                        let code = format!("{}{}{}", cell.note_text(), cell.inst_text(), cell.effect_text());
                        let (en, zh) = (
                            format!("Wrote cell {code} · CH{} row {}", ch + 1, row + 1),
                            format!("已写入单元格 {code} · CH{} 第 {} 行", ch + 1, row + 1),
                        );
                        self.record_history(en.clone(), zh.clone());
                        self.set_msg_bi(en, zh);
                        if let CellNote::Note(m) = cell.note {
                            if self.key_audition {
                                self.preview_note(m);
                            }
                        }
                    }
                    Err(e) => {
                        panel.error = Some(e);
                        self.note_panel = Some(panel);
                    }
                }
            }
            KeyCode::Backspace => {
                if panel.cursor > 0 {
                    panel.cursor -= 1;
                    panel.input.remove(panel.cursor);
                    panel.error = None;
                }
                self.note_panel = Some(panel);
            }
            KeyCode::Delete => {
                if panel.cursor < panel.input.len() {
                    panel.input.remove(panel.cursor);
                    panel.error = None;
                }
                self.note_panel = Some(panel);
            }
            KeyCode::Left => {
                panel.cursor = panel.cursor.saturating_sub(1);
                self.note_panel = Some(panel);
            }
            KeyCode::Right => {
                if panel.cursor < panel.input.len() { panel.cursor += 1; }
                self.note_panel = Some(panel);
            }
            KeyCode::Home => {
                panel.cursor = 0;
                self.note_panel = Some(panel);
            }
            KeyCode::End => {
                panel.cursor = panel.input.len();
                self.note_panel = Some(panel);
            }
            KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
                panel.input.clear();
                panel.cursor = 0;
                panel.error = None;
                self.note_panel = Some(panel);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                if panel.cursor < panel.input.len() && !panel.input[panel.cursor].is_whitespace() {
                    panel.input[panel.cursor] = c;
                } else {
                    panel.input.insert(panel.cursor, c);
                }
                panel.cursor += 1;
                panel.error = None;
                self.note_panel = Some(panel);
            }
            _ => self.note_panel = Some(panel),
        }
        true
    }

    fn draw_note_panel(&self, frame: &mut Frame, area: Rect) {
        let Some(panel) = &self.note_panel else { return; };
        let theme = self.theme;
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(
                format!(" {} ", self.tr("NOTE / EFFECT CODE PANEL", "音符 / 效果代码面板")),
                theme.title_style(),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 { return; }
        let input_w = inner.width.saturating_sub(4).max(1) as usize;
        let (before, after) = note_panel_input_window(&panel.input, panel.cursor, input_w);
        let field = note_panel_field(&panel.input, panel.cursor);
        let (field_title, hint_body) = self.note_support_hint(field);
        let mut lines: Vec<Line> = Vec::new();
        lines.push(Line::from(Span::styled(
            self.tr(
                "Format: NOTE 3 + INST 2 + EFFECT 3, e.g. C-404445, G-403047, OFF, ..., spaces optional",
                "格式：音符3位 + 乐器2位 + 效果3位，例如 C-404445、G-403047、OFF、...，可带空格",
            ),
            theme.text_style(),
        )));
        lines.push(Line::from(vec![
            Span::styled(" > ", theme.accent_style()),
            Span::styled(before, theme.text_style()),
            Span::styled("▌", theme.selected_bold_style()),
            Span::styled(after, theme.text_style()),
        ]));
        if let Some(err) = &panel.error {
            lines.push(Line::from(Span::styled(format!(" ! {err}"), theme.error_style())));
        }
        lines.push(Line::from(Span::styled(
            format!(
                " {}: {}",
                self.tr("Current position supports", "当前位置支持"),
                field_title
            ),
            theme.accent_style(),
        )));
        let body_width = inner.width.saturating_sub(2).max(1) as usize;
        for chunk in wrap_pipe_items(&hint_body, body_width) {
            lines.push(Line::from(Span::styled(
                format!("  {chunk}"),
                theme.text_style(),
            )));
        }
        lines.push(Line::from(Span::styled(
            self.tr(
                "Enter: write to current cell · Esc: close · Backspace/Delete/←/→/Home/End edit",
                "Enter 写入当前格 · Esc 关闭 · Backspace/Delete/←/→/Home/End 编辑",
            ),
            theme.muted_style(),
        )));
        frame.render_widget(
            Paragraph::new(lines).wrap(Wrap { trim: false }),
            inner,
        );
    }



    fn search_cell_fields(&self, row: usize, ch: usize, include_position: bool) -> Vec<(String, String)> {
        let pat = self.pattern_index();
        let cell = self
            .song
            .patterns
            .get(pat)
            .and_then(|p| p.rows.get(row))
            .and_then(|r| r.get(ch))
            .copied()
            .unwrap_or_default();
        let code = format!("{}{}{}", cell.note_text(), cell.inst_text(), cell.effect_text());
        let jianpu = jianpu_cell_token(cell);
        let inst = self.cell_preview_instrument(&cell, ch);
        let engine = self.song.effective_engine(ch, inst.synth);
        let zh = self.lang.is_zh();
        let engine_label = engine.label_in(zh);
        let note_opt = match cell.note {
            CellNote::Note(m) => Some(m),
            _ => None,
        };
        let hw = hardware_code(&inst, note_opt, engine);
        if include_position {
            vec![
                (
                    self.tr("Current", "当前格").to_string(),
                    format!("CH{} · {} {}", ch + 1, self.tr("row", "行"), row),
                ),
                (self.tr("Code", "代码").to_string(), code),
                (self.tr("Jianpu", "简谱").to_string(), jianpu),
                (self.tr("Engine", "引擎").to_string(), engine_label.to_string()),
                (self.tr("HW Code", "硬件编码").to_string(), hw),
            ]
        } else {
            vec![
                (self.tr("Channel", "通道").to_string(), format!("CH{}", ch + 1)),
                (self.tr("Row", "行").to_string(), format!("{:02}", row)),
                (self.tr("Code", "代码").to_string(), code),
                (self.tr("Jianpu", "简谱").to_string(), jianpu),
                (self.tr("Engine", "引擎").to_string(), engine_label.to_string()),
                (self.tr("HW Code", "硬件编码").to_string(), hw),
            ]
        }
    }


    fn pattern_search_matches(&self, query: &str) -> Vec<(usize, usize)> {
        let q = query.trim().to_lowercase();
        let mut out = Vec::new();
        let pat = self.pattern_index();
        let Some(pattern) = self.song.patterns.get(pat) else { return out; };
        for (row, cells) in pattern.rows.iter().enumerate() {
            for (ch, cell) in cells.iter().enumerate() {
                let note = cell.note_text().to_ascii_lowercase();
                let inst = cell.inst_text().to_ascii_lowercase();
                let eff = cell.effect_text().to_ascii_lowercase();
                let full = format!("{note}{inst}{eff}");
                let hay = format!("{note} {inst} {eff} {full}");
                let note_empty = cell.note == CellNote::Empty;
                if q.is_empty() {
                    if !note_empty {
                        out.push((row, ch));
                    }
                } else if hay.contains(&q) {
                    out.push((row, ch));
                }
                if out.len() >= 256 { return out; }
            }
        }
        out
    }

    fn open_pattern_search(&mut self) {
        self.pattern_search = Some(PatternSearchPanel {
            query: Vec::new(),
            cursor: 0,
            selected: 0,
            scroll_x: 0,
        });
    }


    fn audition_search_result(&mut self, row: usize, ch: usize) {
        let pat = self.pattern_index();
        let cell = self
            .song
            .patterns
            .get(pat)
            .and_then(|p| p.rows.get(row))
            .and_then(|r| r.get(ch))
            .copied()
            .unwrap_or_default();
        let CellNote::Note(midi) = cell.note else {
            self.set_msg_bi(
                "Selected result has no note to audition".into(),
                "选中的结果没有可试听的音符".into(),
            );
            return;
        };
        let inst = self.cell_preview_instrument(&cell, ch);
        let engine = self.song.effective_engine(ch, inst.synth);
        let label = engine.label_in(self.lang.is_zh());
        self.audio
            .preview_notes(vec![(ch, midi, inst, cell.effect)]);
        let code = format!("{}{}{}", cell.note_text(), cell.inst_text(), cell.effect_text());
        let jp = jianpu_cell_token(cell);
        self.set_msg_bi(
            format!(
                "Audition CH{} row {}: {} · JP {} · {}",
                ch + 1,
                row,
                code,
                jp,
                label
            ),
            format!(
                "试听 CH{} 第 {} 行：{} · 简谱 {} · {}",
                ch + 1,
                row,
                code,
                jp,
                label
            ),
        );
    }

    fn handle_pattern_search_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let Some(mut panel) = self.pattern_search.take() else { return true; };
        let query: String = panel.query.iter().collect();
        let matches = self.pattern_search_matches(&query);
        match key.code {
            KeyCode::Esc => {
                self.set_msg_bi("Search panel closed".into(), "已关闭搜索面板".into());
            }
            KeyCode::Tab => {
                if let Some((row, ch)) = matches.get(panel.selected).copied() {
                    self.audition_search_result(row, ch);
                } else {
                    self.set_msg_bi(
                        "No search result selected to audition".into(),
                        "没有选中的搜索结果可试听".into(),
                    );
                }
                self.pattern_search = Some(panel);
            }
            KeyCode::Enter => {
                if let Some((row, ch)) = matches.get(panel.selected).copied() {
                    self.cursor_row = row;
                    self.cursor_ch = ch;
                    self.focus = Focus::Pattern;
                    self.set_msg_bi(
                        format!("Jumped to CH{} row {}", ch + 1, row),
                        format!("已跳转到 CH{} 第 {} 行", ch + 1, row),
                    );
                }
            }
            KeyCode::Up => {
                panel.selected = panel.selected.saturating_sub(1);
                self.pattern_search = Some(panel);
            }
            KeyCode::Down => {
                if !matches.is_empty() {
                    panel.selected = (panel.selected + 1).min(matches.len() - 1);
                }
                self.pattern_search = Some(panel);
            }
            KeyCode::Backspace => {
                if panel.cursor > 0 {
                    panel.cursor -= 1;
                    panel.query.remove(panel.cursor);
                }
                panel.selected = 0;
                panel.scroll_x = 0;
                self.pattern_search = Some(panel);
            }
            KeyCode::Delete => {
                if panel.cursor < panel.query.len() {
                    panel.query.remove(panel.cursor);
                }
                panel.selected = 0;
                panel.scroll_x = 0;
                self.pattern_search = Some(panel);
            }
            KeyCode::Left => {
                let max_scroll = self
                    .search_content_width
                    .saturating_sub(self.search_view_width);
                if max_scroll > 0 {
                    panel.scroll_x = panel.scroll_x.saturating_sub(4).min(max_scroll);
                } else {
                    panel.cursor = panel.cursor.saturating_sub(1);
                }
                self.pattern_search = Some(panel);
            }
            KeyCode::Right => {
                let max_scroll = self
                    .search_content_width
                    .saturating_sub(self.search_view_width);
                if max_scroll > 0 {
                    panel.scroll_x = (panel.scroll_x + 4).min(max_scroll);
                } else if panel.cursor < panel.query.len() {
                    panel.cursor += 1;
                }
                self.pattern_search = Some(panel);
            }
            KeyCode::Home => {
                panel.cursor = 0;
                self.pattern_search = Some(panel);
            }
            KeyCode::End => {
                panel.cursor = panel.query.len();
                self.pattern_search = Some(panel);
            }
            KeyCode::Char('u') | KeyCode::Char('U') if ctrl => {
                panel.query.clear();
                panel.cursor = 0;
                panel.selected = 0;
                panel.scroll_x = 0;
                self.pattern_search = Some(panel);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                panel.query.insert(panel.cursor, c);
                panel.cursor += 1;
                panel.selected = 0;
                panel.scroll_x = 0;
                self.pattern_search = Some(panel);
            }
            _ => self.pattern_search = Some(panel),
        }
        true
    }


    fn draw_pattern_search(&mut self, frame: &mut Frame, area: Rect) {
        let Some(panel) = self.pattern_search.as_ref() else { return; };
        let query: String = panel.query.iter().collect();
        let selected_panel = panel.selected;
        let scroll_req = panel.scroll_x;
        let theme = self.theme;
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(
                format!(" {} ", self.tr("PATTERN SEARCH · NOTE KEYWORDS", "编曲搜索 · 音符关键字")),
                theme.title_style(),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 { return; }
        let width = inner.width as usize;
        let matches = self.pattern_search_matches(&query);
        let selected = selected_panel.min(matches.len().saturating_sub(1));
        let accent = theme.accent_style();
        let text_style = theme.text_style();
        let muted = theme.muted_style();
        let selected_style = theme.selected_style();
        let current_style = theme.tab_selected_style();

        let current_fields = self.search_cell_fields(self.cursor_row, self.cursor_ch, false);
        let labels: Vec<String> = current_fields.iter().map(|(l, _)| l.clone()).collect();
        let current_values: Vec<String> = current_fields.iter().map(|(_, v)| v.clone()).collect();
        let mut all_rows: Vec<Vec<String>> = vec![current_values.clone()];
        let result_fields: Vec<Vec<(String, String)>> = matches
            .iter()
            .map(|(row, ch)| self.search_cell_fields(*row, *ch, false))
            .collect();
        for fields in &result_fields {
            all_rows.push(fields.iter().map(|(_, v)| v.clone()).collect());
        }
        let (col_w, gap) = layout_search_columns(&labels, &all_rows);
        let content_width = 2 + col_w.iter().sum::<usize>() + gap * labels.len().saturating_sub(1);
        self.search_view_width = width;
        self.search_content_width = content_width;
        let max_scroll = content_width.saturating_sub(width);
        let scroll = scroll_req.min(max_scroll);

        let mut header_lines: Vec<Line> = Vec::new();
        let mut query_value = format!(
            "{query}▌  ({} {})",
            matches.len(),
            self.tr("results", "条结果")
        );
        if max_scroll > 0 {
            query_value.push_str(&format!("  ↔ {}/{}", scroll, max_scroll));
        }
        for line in wrap_labeled_line(self.tr("Search", "搜索"), &query_value, width) {
            header_lines.push(Line::from(Span::styled(line, accent)));
        }

        let full_current = format_search_row(&current_values, &col_w, gap, "● ");
        let full_labels = format_search_labels(&labels, &col_w, gap);
        let view_table_line = |text: &str| -> String {
            if content_width > width {
                slice_display_columns(text, scroll, width)
            } else {
                text.to_string()
            }
        };
        header_lines.push(Line::from(Span::styled(
            view_table_line(&full_current),
            current_style,
        )));
        header_lines.push(Line::from(Span::styled(
            view_table_line(&full_labels),
            accent,
        )));

        let hint_text = self.tr(
            "● current · ▸ selected · ↑↓ select (single result auto-selected) · ←→ horizontal scroll when overflow · Tab audition selected · Enter jump to channel/cell · Esc close · case-insensitive search",
            "● 当前格 · ▸ 选中 · ↑↓ 方向键选择（仅一个结果默认选中）· 内容超出时 ←→ 横向滚动 · Tab 仅试听当前选中结果 · Enter 跳转到对应通道和格子 · Esc 关闭 · 关键字不区分大小写",
        );
        let hint_chunks = wrap_words_display(hint_text, width.saturating_sub(2).max(1));
        let hint_lines: Vec<Line> = hint_chunks
            .into_iter()
            .map(|chunk| Line::from(Span::styled(format!("  {chunk}"), muted)))
            .collect();

        let list_h = (inner.height as usize)
            .saturating_sub(header_lines.len() + hint_lines.len());
        let start = centered_list_start(selected, matches.len(), list_h);
        let mut result_lines: Vec<Line> = Vec::new();
        if matches.is_empty() {
            result_lines.push(Line::from(Span::styled(
                format!("  {}", self.tr("(no matches)", "（无匹配结果）")),
                muted,
            )));
        } else {
            for (idx, fields) in result_fields.iter().enumerate().skip(start).take(list_h) {
                let values: Vec<String> = fields.iter().map(|(_, v)| v.clone()).collect();
                let marker = if idx == selected { "▸ " } else { "  " };
                let full = format_search_row(&values, &col_w, gap, marker);
                let line = view_table_line(&full);
                let style = if idx == selected {
                    selected_style
                } else {
                    text_style
                };
                result_lines.push(Line::from(Span::styled(line, style)));
            }
        }
        let mut lines = header_lines;
        lines.extend(result_lines);
        if (inner.height as usize) > lines.len() {
            lines.extend(hint_lines);
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }






    fn open_export_panel(&mut self) {
        self.show_export = true;
        self.export_selected = 0;
    }

    fn export_formats(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("JSON", "project .json"),
            ("WAV", "audio .wav"),
            ("MOD", "8CHN .mod"),
            ("XM", "FastTracker .xm"),
            ("IT", "Impulse Tracker .it"),
            ("VGM", "chip .vgm"),
            ("MP3", "audio .mp3"),
            ("ALL", "all formats"),
        ]
    }

    fn handle_export_key(&mut self, key: KeyEvent) -> bool {
        let count = self.export_formats().len();
        match key.code {
            KeyCode::Esc => {
                self.show_export = false;
                self.set_msg_bi("Export cancelled".into(), "已取消导出".into());
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                self.export_selected = self.export_selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                self.export_selected = (self.export_selected + 1).min(count - 1);
            }
            KeyCode::Enter => {
                let idx = self.export_selected.min(count - 1);
                self.show_export = false;
                match idx {
                    0 => {
                        let path = self.export_dir().join(format!("{}.json", self.slug()));
                        if let Some(parent) = path.parent() { let _ = fs::create_dir_all(parent); }
                        match save_project(&path, &self.song) {
                            Ok(()) => {
                                let p = path.display().to_string();
                                self.set_msg_bi(format!("Exported JSON → {p}"), format!("已导出 JSON → {p}"));
                            }
                            Err(e) => self.set_err_bi(format!("JSON export failed: {e}"), format!("JSON 导出失败：{e}")),
                        }
                    }
                    1 => self.export_wav(),
                    2 => self.export_mod(),
                    3 => self.export_xm(),
                    4 => self.export_it(),
                    5 => self.export_vgm(),
                    6 => self.export_mp3(),
                    _ => self.export_all(),
                }
            }
            _ => {}
        }
        true
    }

    fn draw_export_panel(&self, frame: &mut Frame, area: Rect) {
        if !self.show_export { return; }
        let theme = self.theme;
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(
                format!(" {} · F7 / Ctrl+D ", self.tr("EXPORT PROJECT", "导出工程")),
                theme.title_style(),
            ));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 { return; }
        let mut lines = vec![Line::from(Span::styled(
            format!(
                " {} · {}",
                self.tr("Output directory:", "输出目录："),
                self.export_dir().display()
            ),
            theme.muted_style(),
        ))];
        for (idx, (name, desc)) in self.export_formats().iter().enumerate() {
            let style = if idx == self.export_selected {
                theme.selected_style()
            } else {
                theme.text_style()
            };
            let marker = if idx == self.export_selected { "▸" } else { " " };
            lines.push(Line::from(Span::styled(
                format!(" {marker} {:<5}  {desc}", name),
                style,
            )));
        }
        lines.push(Line::from(Span::styled(
            self.tr(
                "↑↓/j/k select · Enter export · Esc cancel",
                "↑↓/j/k 选择 · Enter 导出 · Esc 取消",
            ),
            theme.muted_style(),
        )));
        frame.render_widget(Paragraph::new(lines), inner);
    }

    fn push_project_snapshot(&mut self) {
        let meaningful = self.current_path.is_some()
            || self.dirty
            || (self.song.title != "Untitled" && !self.song.title.is_empty());
        if meaningful {
            self.project_stack.push(ProjectSnapshot {
                song: self.song.clone(),
                current_path: self.current_path.clone(),
                file_format: self.file_format,
                file_size: self.file_size,
                dirty: self.dirty,
            });
            if self.project_stack.len() > 32 {
                self.project_stack.remove(0);
            }
        }
    }

    fn restore_snapshot(&mut self, snap: ProjectSnapshot) {
        self.audio.stop();
        self.song = snap.song;
        self.song.clamp();
        self.current_path = snap.current_path;
        self.file_format = snap.file_format;
        self.file_size = snap.file_size;
        self.dirty = snap.dirty;
        self.baseline = song_without_samples(&self.song);
        self.reset_history();
        self.reset_view_after_load();
        self.audio.update_song(&self.song);
        self.refresh_shared();
    }

    fn finalize_close_project(&mut self) {
        if let Some(snap) = self.project_stack.pop() {
            self.restore_snapshot(snap);
            self.set_msg_bi(
                "Closed current project; returned to previous project".into(),
                "已关闭当前项目，返回之前的项目".into(),
            );
            return;
        }
        if self.current_path.is_none() {
            self.close_prompt = Some(ClosePrompt {
                stage: CloseStage::ExitPrompt,
                selected: 1,
            });
            return;
        }
        self.reset_to_blank_project();
        self.set_msg_bi(
            "Closed project and created a new blank project".into(),
            "已关闭项目并创建新的空白项目".into(),
        );
    }

    fn request_close_project(&mut self) {
        if self.dirty {
            self.close_prompt = Some(ClosePrompt {
                stage: CloseStage::SavePrompt,
                selected: 0,
            });
        } else {
            self.finalize_close_project();
        }
    }

    fn handle_close_prompt_key(&mut self, key: KeyEvent) -> bool {
        let Some(mut prompt) = self.close_prompt.take() else { return true; };
        match prompt.stage {
            CloseStage::SavePrompt => match key.code {
                KeyCode::Esc => {
                    self.set_msg_bi("Close cancelled".into(), "已取消关闭".into());
                }
                KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('H') => {
                    prompt.selected = if prompt.selected == 0 { 2 } else { prompt.selected - 1 };
                    self.close_prompt = Some(prompt);
                }
                KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('L') => {
                    prompt.selected = (prompt.selected + 1) % 3;
                    self.close_prompt = Some(prompt);
                }
                KeyCode::Enter => match prompt.selected {
                    0 => {
                        if let (Some(path), Some(FileFormat::Json)) = (self.current_path.clone(), self.file_format) {
                            match save_project(&path, &self.song) {
                                Ok(()) => {
                                    self.dirty = false;
                                    self.baseline = song_without_samples(&self.song);
                                    self.mark_saved_history();
                                    self.file_size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                                    self.finalize_close_project();
                                }
                                Err(e) => {
                                    self.set_err_bi(format!("Save failed: {e}"), format!("保存失败：{e}"));
                                    self.close_prompt = Some(prompt);
                                }
                            }
                        } else {
                            self.open_prompt(PromptKind::SaveAs);
                            self.set_msg_bi(
                                "Save the project first; press F4/Ctrl+Q again to close".into(),
                                "请先保存工程；保存后再按 F4/Ctrl+Q 关闭".into(),
                            );
                        }
                    }
                    1 => self.finalize_close_project(),
                    _ => {
                        self.set_msg_bi("Close cancelled".into(), "已取消关闭".into());
                    }
                },
                _ => self.close_prompt = Some(prompt),
            },
            CloseStage::ExitPrompt => match key.code {
                KeyCode::Esc => {
                    self.set_msg_bi("Exit cancelled".into(), "已取消退出".into());
                }
                KeyCode::Left | KeyCode::Right | KeyCode::Char('h') | KeyCode::Char('H')
                | KeyCode::Char('l') | KeyCode::Char('L') | KeyCode::Up | KeyCode::Down
                | KeyCode::Char('j') | KeyCode::Char('J') | KeyCode::Char('k') | KeyCode::Char('K') => {
                    prompt.selected = 1 - prompt.selected.min(1);
                    self.close_prompt = Some(prompt);
                }
                KeyCode::Enter => {
                    if prompt.selected == 0 {
                        return false;
                    }
                    self.set_msg_bi("Exit cancelled".into(), "已取消退出".into());
                }
                _ => self.close_prompt = Some(prompt),
            },
        }
        true
    }

    fn draw_close_prompt(&self, frame: &mut Frame, area: Rect) {
        let Some(prompt) = &self.close_prompt else { return; };
        let theme = self.theme;
        let (title, desc, options): (String, String, Vec<(&str, &str)>) = match prompt.stage {
            CloseStage::SavePrompt => {
                if self.lang.is_zh() {
                    (
                        "关闭当前项目".into(),
                        format!("项目「{}」有未保存修改，是否保存？", self.song.title),
                        vec![("保存并关闭", "Save & Close"), ("不保存并关闭", "Discard & Close"), ("取消", "Cancel")],
                    )
                } else {
                    (
                        "Close Current Project".into(),
                        format!("Project '{}' has unsaved changes. Save before closing?", self.song.title),
                        vec![("Save & Close", "Save & Close"), ("Discard & Close", "Discard & Close"), ("Cancel", "Cancel")],
                    )
                }
            }
            CloseStage::ExitPrompt => {
                if self.lang.is_zh() {
                    (
                        "退出应用".into(),
                        "当前为新建项目且没有历史项目，是否退出应用进程？".into(),
                        vec![("是，退出", "Yes"), ("否，返回", "No")],
                    )
                } else {
                    (
                        "Exit Application".into(),
                        "Current is a new project with no project history. Exit the application?".into(),
                        vec![("Yes, exit", "Yes"), ("No, stay", "No")],
                    )
                }
            }
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border_style())
            .title(Span::styled(format!(" {title} "), theme.title_style()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        if inner.height == 0 || inner.width == 0 { return; }
        let mut lines = vec![Line::from(Span::styled(desc, theme.text_style()))];
        let mut opt_spans: Vec<Span> = Vec::new();
        for (idx, (zh, en)) in options.iter().enumerate() {
            let label = if self.lang.is_zh() { *zh } else { *en };
            let style = if idx == prompt.selected {
                theme.selected_style()
            } else {
                theme.text_style()
            };
            opt_spans.push(Span::styled(format!(" [ {label} ] "), style));
        }
        lines.push(Line::from(opt_spans));
        lines.push(Line::from(Span::styled(
            self.tr(
                "←/→ or h/l select · Enter confirm · Esc cancel",
                "←/→ 或 h/l 选择 · Enter 确认 · Esc 取消",
            ),
            theme.muted_style(),
        )));
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    }

    fn reset_all_to_defaults(&mut self) {
        self.push_project_snapshot();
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
        self.cursor_row = 0;
        self.cursor_ch = 0;
        self.order_slot = 0;
        self.current_inst = 0;
        self.octave = 4;
        self.key_audition = true;
        crate::i18n::save_preferences(self.lang, self.key_audition);
        self.theme_id = 0;
        self.theme = Theme::auto();
        crate::i18n::save_theme_id(0);
        self.layout_config = None;
        self.layout_edit = false;
        self.layout_before_edit = None;
        if let Some(path) = layout_config_path() {
            let _ = fs::remove_file(path);
        }
        self.maximized = false;
        self.scope_fullscreen = false;
        self.clipboard = None;
        self.loop_start = None;
        self.loop_end = None;
        self.loop_record_active = false;
        self.note_panel = None;
        self.pattern_search = None;
        self.show_export = false;
        self.show_shortcuts = false;
        self.show_help = false;
        self.audio.update_song(&self.song);
        self.refresh_shared();
        self.set_msg_bi(
            "Project and app settings reset to defaults (theme/layout included)".into(),
            "已重置当前项目及所有设置为默认设置（含主题与布局）".into(),
        );
    }

    fn cycle_theme_key(&mut self) {
        self.theme_id = (self.theme_id + 1) % Theme::preset_count();
        self.theme = if self.theme_id == 0 {
            Theme::auto()
        } else {
            Theme::preset(self.theme_id)
        };
        crate::i18n::save_theme_id(self.theme_id);
        let name = Theme::preset_name(self.theme_id, self.lang.is_zh());
        let (en, zh) = (
            format!("Theme {}: {}", self.theme_id + 1, name),
            format!("主题 {}：{}", self.theme_id + 1, name),
        );
        self.set_msg_bi(en, zh);
    }

    fn toggle_maximize_key(&mut self) {
        self.maximized = !self.maximized;
        let label = if self.maximized {
            self.tr("Maximized focused window", "已最大化当前焦点窗口")
        } else {
            self.tr("Restored window layout", "已恢复窗口布局")
        };
        self.set_msg_bi(label.to_string(), label.to_string());
    }

    fn focused_layout_panel(&self) -> usize {
        match self.focus {
            Focus::Pattern => 1,
            Focus::Control => 4,
            Focus::History => 5,
        }
    }

    fn layout_panel_label(&self, panel: usize) -> String {
        let zh = self.lang.is_zh();
        let labels = if zh {
            ["示波器", "编曲", "简谱", "硬件", "歌曲与乐器", "历史记录"]
        } else {
            ["Scope", "Pattern", "Jianpu", "Hardware", "Song & Instrument", "History"]
        };
        labels[panel.min(5)].to_string()
    }

    fn layout_focus_message(&mut self) {
        let panel = self.focused_layout_panel();
        self.layout_selected = panel;
        let name = self.layout_panel_label(panel);
        self.set_msg_bi(
            format!("Layout focus: {name} · arrows resize · Alt+arrows swap"),
            format!("布局焦点：{name} · 方向键调整大小 · Alt+方向与周围窗口对调"),
        );
    }

    fn layout_resize_focused(&mut self, axis: u8, sign: i32) -> bool {
        let body = self.last_body_rect;
        if body.width == 0 || body.height == 0 {
            return false;
        }
        let panel = self.focused_layout_panel();
        let delta = if axis == 0 {
            (2.0 / body.width as f32).max(0.005)
        } else {
            (1.0 / body.height as f32).max(0.005)
        };
        let mut rects = [Rect::default(); 6];
        let changed = if let Some(cfg) = self.layout_config.as_mut() {
            let ok = cfg.root.adjust(panel, axis, sign, delta);
            if ok {
                cfg.root.layout(body, &mut rects);
            }
            ok
        } else {
            false
        };
        if !changed {
            return false;
        }
        self.panel_rects = rects;
        let name = self.layout_panel_label(panel);
        let (dw, dh) = (rects[panel].width, rects[panel].height);
        let action_zh = match (axis, sign) {
            (0, s) if s < 0 => "宽度减少",
            (0, _) => "宽度增加",
            (_, s) if s < 0 => "高度减少",
            _ => "高度增加",
        };
        let action_en = match (axis, sign) {
            (0, s) if s < 0 => "width decreased",
            (0, _) => "width increased",
            (_, s) if s < 0 => "height decreased",
            _ => "height increased",
        };
        self.set_msg_bi(
            format!("{action_en}: {name} {dw}x{dh}"),
            format!("{action_zh}：{name} {dw}x{dh}"),
        );
        true
    }

    fn layout_swap_neighbor(&mut self, dx: i32, dy: i32) -> bool {
        let body = self.last_body_rect;
        if body.width == 0 || body.height == 0 {
            return false;
        }
        let panel = self.focused_layout_panel();
        let neighbor = {
            let Some(cfg) = self.layout_config.as_ref() else {
                return false;
            };
            let mut rects = [Rect::default(); 6];
            cfg.root.layout(body, &mut rects);
            find_layout_neighbor(&rects, panel, dx, dy)
        };
        let Some(nb) = neighbor else {
            let name = self.layout_panel_label(panel);
            self.set_msg_bi(
                format!("No adjacent window to swap with from {name}"),
                format!("{name} 窗口该方向没有可对调的相邻窗口"),
            );
            return false;
        };
        let mut rects = [Rect::default(); 6];
        if let Some(cfg) = self.layout_config.as_mut() {
            cfg.root.swap_leaves(panel, nb);
            cfg.root.layout(body, &mut rects);
        }
        self.panel_rects = rects;
        let a_name = self.layout_panel_label(panel);
        let b_name = self.layout_panel_label(nb);
        self.set_msg_bi(
            format!("Swapped {a_name} with {b_name}"),
            format!("已与 {b_name} 窗口对调：{a_name} ↔ {b_name}"),
        );
        true
    }

    fn start_or_stop_layout_edit(&mut self) {
        if self.layout_edit {
            if let Some(cfg) = self.layout_config.clone() {
                if save_layout_config(&cfg) {
                    self.set_msg_bi(
                        "Layout saved; Ctrl+0 to edit again".into(),
                        "布局已保存；再次按 Ctrl+0 可继续调整".into(),
                    );
                } else {
                    self.set_msg_bi(
                        "Layout editing finished (save file failed)".into(),
                        "布局调整结束（布局文件保存失败）".into(),
                    );
                }
            }
            self.layout_edit = false;
            self.layout_before_edit = None;
            return;
        }
        if self.layout_config.is_none() {
            let body = self.last_body_rect;
            if body.width > 0 && body.height > 0 {
                let wide = body.width >= 76;
                self.layout_config = Some(auto_layout_tree(wide, body, &self.panel_rects));
            } else {
                self.layout_config = Some(LayoutConfig { root: default_layout_tree() });
            }
        }
        self.layout_before_edit = self.layout_config.clone();
        self.layout_edit = true;
        self.maximized = false;
        self.layout_selected = self.focused_layout_panel();
        self.set_msg_bi(
            "Layout edit: arrows resize (←/→ width, ↑/↓ height) · Alt+arrows swap neighbors · Ctrl+1/2/3 focus · Ctrl+0 save · Esc cancel".into(),
            "布局调整：方向键调整大小（←/→ 宽度，↑/↓ 高度）· Alt+方向与周围窗口对调 · Ctrl+1/2/3 切换焦点窗口 · Ctrl+0 保存 · Esc 取消".into(),
        );
    }

    fn handle_layout_edit_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if (ctrl || alt) && key.code == KeyCode::Char('0') {
            self.start_or_stop_layout_edit();
            return true;
        }
        if key.code == KeyCode::Esc {
            self.layout_config = self.layout_before_edit.take();
            self.layout_edit = false;
            self.set_msg_bi("Layout edit cancelled".into(), "已取消布局调整".into());
            return true;
        }
        if ctrl && !alt {
            match key.code {
                KeyCode::Char('1') => {
                    self.focus = Focus::Pattern;
                    self.layout_focus_message();
                    return true;
                }
                KeyCode::Char('2') => {
                    self.focus = Focus::Control;
                    self.layout_focus_message();
                    return true;
                }
                KeyCode::Char('3') => {
                    self.focus = Focus::History;
                    self.layout_focus_message();
                    return true;
                }
                _ => {}
            }
        }
        let dir = match key.code {
            KeyCode::Left => Some((-1, 0)),
            KeyCode::Right => Some((1, 0)),
            KeyCode::Up => Some((0, -1)),
            KeyCode::Down => Some((0, 1)),
            _ => None,
        };
        if let Some((dx, dy)) = dir {
            if alt {
                self.layout_swap_neighbor(dx, dy);
            } else if dx != 0 {
                self.layout_resize_focused(0, dx);
            } else {
                self.layout_resize_focused(1, dy);
            }
            return true;
        }
        // Other layout-editing shortcuts (old panel selection/move/width/height keys)
        // are intentionally removed; only the keys above remain active.
        true
    }

    fn cycle_scope_mode_key(&mut self) {
        self.scope_mode = self.scope_mode.next();
        let label = self.scope_mode.label(self.lang).to_string();
        self.set_msg_bi(
            format!("Scope mode: {label}"),
            format!("示波器模式：{label}"),
        );
    }

    fn toggle_scope_fullscreen_key(&mut self) {
        self.scope_fullscreen = !self.scope_fullscreen;
        if self.scope_fullscreen {
            self.set_msg_bi("Fullscreen scopes: on".into(), "全屏示波器：开".into());
        } else {
            self.set_msg_bi("Fullscreen scopes: off".into(), "全屏示波器：关".into());
        }
    }

    fn cycle_language_key(&mut self) {
        self.lang = match self.lang {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        };
        self.lang.save_preference();
        let label = if self.lang.is_zh() { "中文" } else { "English" };
        self.set_msg_bi(format!("Language: {label}"), format!("语言：{label}"));
    }

    fn open_tutorial_key(&mut self) {
        self.show_help = !self.show_help;
        self.show_shortcuts = false;
        self.tutorial_page = 0;
        self.tutorial_scroll = 0;
    }

    fn handle_tutorial_key(&mut self, key: KeyEvent) -> bool {
        let count = tutorial::page_count(self.lang).max(1);
        match key.code {
            KeyCode::Esc | KeyCode::F(12) => self.show_help = false,
            KeyCode::Char('?') => self.show_help = false,
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('H') => {
                self.tutorial_page = if self.tutorial_page == 0 { count - 1 } else { self.tutorial_page - 1 };
                self.tutorial_scroll = 0;
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('L') => {
                self.tutorial_page = (self.tutorial_page + 1) % count;
                self.tutorial_scroll = 0;
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                self.tutorial_scroll = self.tutorial_scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                self.tutorial_scroll = self.tutorial_scroll.saturating_add(1);
            }
            KeyCode::PageUp => self.tutorial_scroll = self.tutorial_scroll.saturating_sub(10),
            KeyCode::PageDown => self.tutorial_scroll = self.tutorial_scroll.saturating_add(10),
            KeyCode::Home => self.tutorial_scroll = 0,
            KeyCode::End => self.tutorial_scroll = self.tutorial_scroll.saturating_add(99),
            KeyCode::Char(c @ '1'..='9') => {
                let n = c.to_digit(10).unwrap_or(1) as usize;
                if n <= count {
                    self.tutorial_page = n - 1;
                    self.tutorial_scroll = 0;
                }
            }
            _ => {}
        }
        true
    }

    fn adjust_bpm_key(&mut self, delta: i32) {
        let next = (self.song.bpm as i32 + delta).clamp(40, 300) as u16;
        if next == self.song.bpm {
            return;
        }
        self.song.bpm = next;
        self.sync_song();
        let (en, zh) = (
            format!("BPM: {}", self.song.bpm),
            format!("BPM：{}", self.song.bpm),
        );
        self.record_history(en.clone(), zh.clone());
        self.set_msg_bi(en, zh);
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        if self.layout_edit {
            return self.handle_layout_edit_key(key);
        }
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
        if self.note_panel.is_some() {
            return self.handle_note_panel_key(key);
        }
        if self.pattern_search.is_some() {
            return self.handle_pattern_search_key(key);
        }
        if self.show_export {
            return self.handle_export_key(key);
        }
        if self.close_prompt.is_some() {
            return self.handle_close_prompt_key(key);
        }
        if self.show_help {
            return self.handle_tutorial_key(key);
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        // Terminals without extended keyboard support may not deliver Ctrl+0;
        // Alt+0 is provided as a reliable fallback for layout edit mode.
        if alt && !ctrl && key.code == KeyCode::Char('0') {
            self.start_or_stop_layout_edit();
            return true;
        }
        // All other unlisted Alt shortcuts were cancelled (listed in HELP.md).
        if alt {
            return true;
        }
        // Current-window searchable help: Ctrl+F12 or Ctrl+?
        if ctrl
            && (key.code == KeyCode::F(12)
                || matches!(key.code, KeyCode::Char('?') | KeyCode::Char('/')))
        {
            self.open_shortcuts();
            return true;
        }
        if ctrl && shift && key.code == KeyCode::Char('0') {
            self.start_or_stop_layout_edit();
            return true;
        }
        if ctrl {
            if !shift {
                match key.code {
                    KeyCode::Char(c) => match c.to_ascii_lowercase() {
                        'c' => return false,
                        'n' => self.new_project(),
                        'o' => self.open_prompt(PromptKind::Open),
                        's' => self.save_current(),
                        'q' => self.request_close_project(),
                        'r' => self.reset_all_to_defaults(),
                        'e' => self.open_prompt(PromptKind::RenameProject),
                        'd' => self.open_export_panel(),
                        'l' => self.toggle_loop_key(),
                        'k' => self.cycle_scope_mode_key(),
                        'p' => self.toggle_scope_fullscreen_key(),
                        'u' => self.cycle_language_key(),
                        '1' => self.focus = Focus::Pattern,
                        '2' => self.focus = Focus::Control,
                        '3' => self.focus = Focus::History,
                        '8' => self.toggle_maximize_key(),
                        '9' => self.cycle_theme_key(),
                        '0' => self.start_or_stop_layout_edit(),
                        _ => {}
                    },
                    _ => {}
                }
            }
            return true;
        }
        // Function keys per spec
        match key.code {
            KeyCode::F(1) => { self.new_project(); return true; }
            KeyCode::F(2) => { self.open_prompt(PromptKind::Open); return true; }
            KeyCode::F(3) => { self.save_current(); return true; }
            KeyCode::F(4) => { self.request_close_project(); return true; }
            KeyCode::F(5) => { self.reset_all_to_defaults(); return true; }
            KeyCode::F(6) => { self.open_prompt(PromptKind::RenameProject); return true; }
            KeyCode::F(7) => { self.open_export_panel(); return true; }
            KeyCode::F(8) => { self.toggle_loop_key(); return true; }
            KeyCode::F(9) => { self.cycle_scope_mode_key(); return true; }
            KeyCode::F(10) => { self.toggle_scope_fullscreen_key(); return true; }
            KeyCode::F(11) => { self.cycle_language_key(); return true; }
            KeyCode::F(12) => { self.open_tutorial_key(); return true; }
            KeyCode::Char('?') => { self.open_tutorial_key(); return true; }
            KeyCode::Esc => return self.cancel_current_operations(),
            _ => {}
        }
        let lower = match key.code {
            KeyCode::Char(c) => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        // Global movement: arrows or h/j/k/l (case-insensitive).
        let move_h: Option<i32> = match key.code {
            KeyCode::Left => Some(-1),
            KeyCode::Right => Some(1),
            _ => match lower {
                Some('h') => Some(-1),
                Some('l') => Some(1),
                _ => None,
            },
        };
        let move_v: Option<i32> = match key.code {
            KeyCode::Up => Some(-1),
            KeyCode::Down => Some(1),
            _ => match lower {
                Some('j') => Some(1),
                Some('k') => Some(-1),
                _ => None,
            },
        };
        if move_h.is_some() || move_v.is_some() {
            match self.focus {
                Focus::Pattern => {
                    if move_h.is_some() || move_v.is_some() {
                        if self.last_info.playing && self.follow_playhead {
                            self.follow_playhead = false;
                        }
                    }
                    if let Some(dx) = move_h {
                        if dx < 0 {
                            self.cursor_ch = self.cursor_ch.saturating_sub(1);
                        } else {
                            self.cursor_ch = (self.cursor_ch + 1).min(CHANNELS - 1);
                        }
                    }
                    if let Some(dy) = move_v {
                        if dy < 0 {
                            self.cursor_row = self.cursor_row.saturating_sub(1);
                        } else {
                            self.cursor_row = (self.cursor_row + 1).min(ROWS - 1);
                        }
                    }
                }
                Focus::Control => {
                    if let Some(dx) = move_h {
                        self.adjust_control(dx);
                    }
                    if let Some(dy) = move_v {
                        let count = self.control_rows().len().max(1);
                        if dy < 0 {
                            self.control_row = self.control_row.saturating_sub(1);
                        } else {
                            self.control_row = (self.control_row + 1).min(count - 1);
                        }
                    }
                }
                Focus::History => {
                    if let Some(dy) = move_v {
                        let last = self.history.len().saturating_sub(1);
                        if dy < 0 {
                            self.history_selected = self.history_selected.saturating_sub(1);
                        } else {
                            self.history_selected = (self.history_selected + 1).min(last);
                        }
                    }
                }
            }
            return true;
        }
        // Pattern window dedicated shortcuts
        if self.focus == Focus::Pattern {
            match key.code {
                KeyCode::Char(c @ '1'..='7') => {
                    if let Some(semi) = jianpu_semitone(c) {
                        let midi = (12 * (self.octave as i32 + 1) + semi as i32).clamp(0, 127) as u8;
                        self.enter_cell_note_stay(midi);
                    }
                }
                KeyCode::Char('8') => {
                    self.loop_record_start();
                }
                KeyCode::Char('9') => {
                    self.loop_record_end();
                }
                KeyCode::Char('0') => {
                    self.note_off_stay();
                }
                KeyCode::Enter => {
                    self.open_note_panel();
                }
                KeyCode::Char('\\') => {
                    self.toggle_key_audition();
                }
                KeyCode::Tab => {
                    self.open_pattern_search();
                }
                KeyCode::Char('=') => self.adjust_bpm_key(1),
                KeyCode::Char('-') => self.adjust_bpm_key(-1),
                KeyCode::Char('u') | KeyCode::Char('U') => self.cell_octave_key(1),
                KeyCode::Char('d') | KeyCode::Char('D') => self.cell_octave_key(-1),
                KeyCode::Backspace => self.delete_note(),
                KeyCode::Delete => self.clear_cell(),
                KeyCode::Char('x') | KeyCode::Char('X') => self.delete_current_row_key(),
                KeyCode::Char('o') | KeyCode::Char('O') => self.insert_row_below_key(),
                KeyCode::Char('q') | KeyCode::Char('Q') => self.section_switch_key(-1),
                KeyCode::Char('e') | KeyCode::Char('E') => self.section_switch_key(1),
                KeyCode::Char('[') => self.delete_current_section_key(),
                KeyCode::Char(']') => self.insert_section_after_key(),
                KeyCode::Char(' ') => self.toggle_play(),
                KeyCode::Char('f') | KeyCode::Char('F') => self.preview_current_cell(),
                KeyCode::Char('g') | KeyCode::Char('G') => self.preview_current_row(),
                KeyCode::Char('s') | KeyCode::Char('S') => self.toggle_channel_mute_key(),
                KeyCode::Char('z') | KeyCode::Char('Z') => self.undo(),
                KeyCode::Char('t') | KeyCode::Char('T') => self.redo(),
                KeyCode::Char('c') | KeyCode::Char('C') => self.copy_cell_key(),
                KeyCode::Char('v') | KeyCode::Char('V') => self.paste_cell_key(),
                KeyCode::Char(',') => self.adjust_section_speed_key(1),
                KeyCode::Char('.') => self.adjust_section_speed_key(-1),
                KeyCode::Char('b') | KeyCode::Char('B') => self.cycle_channel_engine_key(),
                _ => {}
            }
            return true;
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
        } else if self.note_panel.is_some() {
            4
        } else if self.pattern_search.is_some() {
            5
        } else if self.show_export {
            6
        } else if self.close_prompt.is_some() {
            7
        } else if self.show_shortcuts {
            8
        } else if self.show_help {
            9
        } else {
            0
        }
    }

    fn draw_modal_panel(&mut self, frame: &mut Frame, area: Rect) {
        match self.active_modal() {
            1 => self.draw_prompt(frame, area),
            2 => self.draw_section_prompt(frame, area),
            3 => self.draw_sections(frame, area),
            4 => self.draw_note_panel(frame, area),
            5 => self.draw_pattern_search(frame, area),
            6 => self.draw_export_panel(frame, area),
            7 => self.draw_close_prompt(frame, area),
            8 => self.draw_shortcuts(frame, area),
            9 => self.draw_tutorial(frame, area),
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        frame.buffer_mut().set_style(area, self.theme.bg_style());
        let modal = self.active_modal();
        if self.scope_fullscreen && modal == 0 {
            self.draw_scopes(frame, area);
            return;
        }
        let width = area.width.max(1) as usize;
        let header_all = self.header_lines(width);
        let footer_all = self.footer_lines(width);
        let max_header = area.height.saturating_sub(7).max(1) as usize;
        let header_h = header_all.len().clamp(1, max_header) as u16;
        let header_lines: Vec<Line> = header_all.into_iter().take(header_h as usize).collect();
        let max_footer = area.height.saturating_sub(header_h + 4).max(1) as usize;
        let footer_h = footer_all.len().clamp(1, max_footer) as u16;
        let footer_lines: Vec<Line> = footer_all.into_iter().take(footer_h as usize).collect();
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(header_h), Constraint::Min(4), Constraint::Length(footer_h)])
            .split(area);
        frame.render_widget(Paragraph::new(header_lines), chunks[0]);
        let body = chunks[1];
        self.last_body_rect = body;
        if self.layout_edit || self.layout_config.is_some() {
            if let Some(cfg) = self.layout_config.clone() {
                let mut rects = [Rect::default(); 6];
                cfg.root.layout(body, &mut rects);
                self.panel_rects = rects;
                let pattern_rect = rects[1];
                let channel_cols = self.channel_columns(pattern_rect.width.saturating_sub(2) as usize);
                self.draw_main_scopes(frame, rects[0], channel_cols);
                if modal != 0 {
                    self.draw_modal_panel(frame, pattern_rect);
                } else {
                    self.draw_pattern(frame, pattern_rect, channel_cols);
                }
                self.draw_jianpu(frame, rects[2]);
                self.draw_hardware(frame, rects[3]);
                self.draw_controls(frame, rects[4]);
                self.draw_history(frame, rects[5]);
            }
        } else if self.maximized {
            if modal != 0 {
                self.draw_modal_panel(frame, body);
            } else {
                match self.focus {
                    Focus::Pattern => {
                        let cols = self.channel_columns(body.width.saturating_sub(2) as usize);
                        self.draw_pattern(frame, body, cols);
                    }
                    Focus::Control => self.draw_controls(frame, body),
                    Focus::History => self.draw_history(frame, body),
                }
            }
        } else if body.width >= 76 {
            let ctrl_w = ((body.width as u32 * 33 + 50) / 100).clamp(36, 64) as u16;
            let pat_w = body.width.saturating_sub(ctrl_w);
            let outer = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Length(pat_w), Constraint::Length(ctrl_w)])
                .split(body);
            let left = outer[0];
            let scope_h = 8u16.min(body.height.saturating_sub(10).max(4));
            let pattern_h = body.height.saturating_sub(scope_h).max(4);
            let left_rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(scope_h), Constraint::Length(pattern_h)])
                .split(left);
            let channel_cols = self.channel_columns(left.width.saturating_sub(2) as usize);
            self.draw_main_scopes(frame, left_rows[0], channel_cols);
            if modal != 0 {
                self.draw_modal_panel(frame, left_rows[1]);
            } else {
                self.draw_pattern(frame, left_rows[1], channel_cols);
            }
            let jianpu_h = 10u16.min(body.height.saturating_sub(18).max(6));
            let history_h = 10u16.min(body.height.saturating_sub(jianpu_h + 8).max(5));
            let rem = body.height.saturating_sub(jianpu_h + history_h);
            let desired_controls = ((rem as u32 * 48 + 50) / 100) as u16;
            let max_controls = rem.saturating_sub(10).max(3);
            let controls_h = desired_controls
                .clamp(4, 14)
                .min(max_controls)
                .min(rem.saturating_sub(1).max(1));
            let hardware_h = rem.saturating_sub(controls_h);
            let right = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(jianpu_h),
                    Constraint::Length(hardware_h),
                    Constraint::Length(controls_h),
                    Constraint::Length(history_h),
                ])
                .split(outer[1]);
            self.draw_jianpu(frame, right[0]);
            self.draw_hardware(frame, right[1]);
            self.draw_controls(frame, right[2]);
            self.draw_history(frame, right[3]);
            self.panel_rects = [left_rows[0], left_rows[1], right[0], right[1], right[2], right[3]];
        } else {
            let scope_h = (((body.height as u32 * 12 + 50) / 100) as u16)
                .clamp(4, 8)
                .min(body.height);
            let jianpu_h = (((body.height as u32 * 20 + 50) / 100) as u16)
                .clamp(5, 10)
                .min(body.height.saturating_sub(scope_h + 2).max(1));
            let history_h = (((body.height as u32 * 20 + 50) / 100) as u16)
                .clamp(5, 10)
                .min(body.height.saturating_sub(scope_h + jianpu_h + 2).max(1));
            let hardware_h = (((body.height as u32 * 20 + 50) / 100) as u16)
                .clamp(5, 10)
                .min(body.height.saturating_sub(scope_h + jianpu_h + history_h + 2).max(1));
            let used = scope_h + jianpu_h + history_h + hardware_h;
            let remaining = body.height.saturating_sub(used);
            let pattern_h = ((remaining as u32 * 70 + 50) / 100) as u16;
            let pattern_h = pattern_h.max(1).min(remaining.saturating_sub(2).max(1));
            let controls_h = remaining.saturating_sub(pattern_h);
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
            let channel_cols = self.channel_columns(body.width.saturating_sub(2) as usize);
            self.draw_main_scopes(frame, rows[0], channel_cols);
            if modal != 0 {
                self.draw_modal_panel(frame, rows[1]);
            } else {
                self.draw_pattern(frame, rows[1], channel_cols);
            }
            self.draw_jianpu(frame, rows[2]);
            self.draw_hardware(frame, rows[3]);
            self.draw_controls(frame, rows[4]);
            self.draw_history(frame, rows[5]);
            self.panel_rects = [rows[0], rows[1], rows[2], rows[3], rows[4], rows[5]];
        }
        frame.render_widget(Paragraph::new(footer_lines), chunks[2]);
    }

    fn header_lines(&self, width: usize) -> Vec<Line<'static>> {
        let w = width.max(1);
        let line1 = clip_spans_to_width(self.header_line1_spans(), w);
        let line2 = clip_spans_to_width(self.header_line2_spans(), w);
        vec![Line::from(line1), Line::from(line2)]
    }

    #[cfg(test)]
    fn header_spans(&self) -> Vec<Span<'static>> {
        let muted = self.theme.muted_style();
        let mut out = self.header_line1_spans();
        out.push(Span::styled(" · ", muted));
        out.extend(self.header_line2_spans());
        out
    }

    fn header_line1_spans(&self) -> Vec<Span<'static>> {
        let theme = self.theme;
        let muted = theme.muted_style();
        let zh = self.lang.is_zh();
        let sep = || Span::styled(" · ", muted);
        let mut spans: Vec<Span<'static>> = Vec::new();
        spans.push(Span::styled(" RKT ", theme.accent_style()));
        spans.push(Span::styled("0.5.0", muted));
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
        spans.push(Span::styled(
            format!("BPM {} {}", self.song.bpm, spd_text),
            if spd_active { theme.tab_selected_style() } else { muted },
        ));
        spans.push(sep());
        let loop_hdr = match (self.loop_start, self.loop_end) {
            (Some(s), Some(e)) => format!("  {} {}-{}", self.tr("LOOP ROWS", "循环行"), s + 1, e + 1),
            _ => String::new(),
        };
        let has_loop_hdr = !loop_hdr.is_empty();
        spans.push(Span::styled(
            format!(
                "INST {:02}/{:02} OCT {}{}",
                self.current_inst + 1,
                self.song.instruments.len().max(1),
                self.octave,
                loop_hdr
            ),
            if has_loop_hdr { theme.tab_selected_style() } else { muted },
        ));
        spans.push(sep());
        spans.push(Span::styled(
            self.tr("JIANPU 1-7", "简谱1-7").to_string(),
            theme.accent_style(),
        ));
        spans.push(sep());
        let global_label = self
            .song
            .global_engine
            .map(|s| s.label_in(zh))
            .unwrap_or(self.tr("follow instruments", "跟随乐器"));
        spans.push(Span::styled(
            format!("{} {}", self.tr("ENGINE", "引擎"), global_label),
            if self.song.global_engine.is_some() {
                theme.tab_selected_style()
            } else {
                muted
            },
        ));
        spans.push(sep());
        spans.push(Span::styled(
            format!(
                "{} {:02}/{:02} P{:02}/{:02}",
                self.tr("ORDER", "顺序"),
                self.order_slot + 1,
                self.song.order.len(),
                self.pattern_index() + 1,
                self.song.patterns.len()
            ),
            muted,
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
        let format_label = self
            .file_format
            .map(|f| f.label())
            .unwrap_or(self.tr("NEW", "新建"));
        spans.push(Span::styled(format_label.to_string(), theme.accent_style()));
        spans.push(sep());
        spans.push(Span::styled(format_size(self.file_size), theme.ok_style()));
        if self.dirty {
            let modified_chs: Vec<String> = (0..CHANNELS)
                .filter(|ch| self.channel_modified(*ch))
                .map(|ch| format!("CH{}", ch + 1))
                .collect();
            let text = if modified_chs.is_empty() {
                self.tr("modified *", "已修改 *").to_string()
            } else {
                format!("{} {} *", self.tr("modified", "已修改"), modified_chs.join(","))
            };
            spans.push(sep());
            spans.push(Span::styled(text, theme.yellow_highlight_style()));
        }
        spans.push(sep());
        spans.push(Span::styled(format!("{} ", self.tr("FILE", "文件")), muted));
        let path_text = self
            .current_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| self.tr("(unsaved)", "(未保存)").to_string());
        spans.push(Span::styled(path_text, theme.text_style()));
        spans
    }

    fn header_line2_spans(&self) -> Vec<Span<'static>> {
        let theme = self.theme;
        let muted = theme.muted_style();
        let zh = self.lang.is_zh();
        let playing = self.last_info.playing;
        let sep = || Span::styled(" · ", muted);
        let mut spans: Vec<Span<'static>> = Vec::new();
        let mut first = true;
        let add_tag = |spans: &mut Vec<Span<'static>>,
                          first: &mut bool,
                          label: String,
                          key: &str,
                          style: ratatui::style::Style| {
            if !*first {
                spans.push(sep());
            }
            *first = false;
            spans.push(Span::styled(label, style));
            spans.push(Span::styled(format!(" [{}]", key), muted));
        };
        let play_label = if playing {
            format!("▶ {}", self.tr("PLAY", "播放"))
        } else {
            format!("■ {}", self.tr("STOP", "停止"))
        };
        add_tag(
            &mut spans,
            &mut first,
            play_label,
            "Space",
            if playing { theme.tab_selected_style() } else { muted },
        );
        let key_sound_label = format!(
            "{} {}",
            self.tr("KEY SOUND", "按键发声"),
            if self.key_audition { self.tr("on", "开") } else { self.tr("off", "关") }
        );
        add_tag(
            &mut spans,
            &mut first,
            key_sound_label,
            "\\",
            if self.key_audition { theme.tab_selected_style() } else { muted },
        );
        let loop_label = format!(
            "{} {}",
            self.tr("LOOP", "循环"),
            if self.song.loop_song { self.tr("on", "开") } else { self.tr("off", "关") }
        );
        add_tag(
            &mut spans,
            &mut first,
            loop_label,
            "F8",
            if self.song.loop_song { theme.tab_selected_style() } else { muted },
        );
        let scope_short = match (self.scope_mode, zh) {
            (ScopeMode::Mix, true) => "混合",
            (ScopeMode::Mix, false) => "MIX",
            (ScopeMode::All, true) => "全部",
            (ScopeMode::All, false) => "ALL",
            (ScopeMode::Active, true) => "活动",
            (ScopeMode::Active, false) => "ACTIVE",
        };
        let scope_label = format!("{} {}", self.tr("SCOPE", "示波器"), scope_short);
        add_tag(
            &mut spans,
            &mut first,
            scope_label,
            "F9",
            if self.scope_mode != ScopeMode::All {
                theme.tab_selected_style()
            } else {
                muted
            },
        );
        add_tag(
            &mut spans,
            &mut first,
            self.lang.display().to_string(),
            "F11",
            if self.lang != self.initial_lang {
                theme.tab_selected_style()
            } else {
                muted
            },
        );
        let overridden: Vec<String> = self
            .song
            .channel_engines
            .iter()
            .enumerate()
            .filter_map(|(i, eng)| eng.map(|_| format!("CH{}", i + 1)))
            .collect();
        if !overridden.is_empty() {
            add_tag(
                &mut spans,
                &mut first,
                format!("{} {}", self.tr("CH ENG", "通道引擎"), overridden.join(",")),
                "b",
                theme.tab_selected_style(),
            );
        }
        let muted_list: Vec<String> = self
            .song
            .channel_muted
            .iter()
            .enumerate()
            .filter_map(|(i, muted)| muted.then(|| format!("CH{}", i + 1)))
            .collect();
        if !muted_list.is_empty() {
            add_tag(
                &mut spans,
                &mut first,
                format!("{} {}", self.tr("MUTED", "关闭通道"), muted_list.join(",")),
                "s",
                theme.red_highlight_style(),
            );
        }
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
        let visible_rows = inner.height.saturating_sub(1) as usize;
        let max_scroll = ROWS.saturating_sub(visible_rows.max(1));
        let playing_here = self.last_info.playing && self.last_info.order_pos == self.order_slot;
        if visible_rows > 0 {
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
        let pattern = &self.song.patterns[pat_idx];
        let row_used = cols.prefix_w
            + cols.vis_ch * cols.cell_w
            + cols.vis_ch.saturating_sub(1) * cols.sep_w;
        let mut out_lines: Vec<Line> = Vec::with_capacity(1 + visible_rows);
        let mut hdr: Vec<Span> = Vec::new();
        hdr.push(Span::styled(
            if cols.compact { self.tr("RW ", "行 ") } else { self.tr(" RW ", " 行 ") },
            theme.muted_style(),
        ));
        for slot in 0..cols.vis_ch {
            let ch = self.channel_scroll + slot;
            if ch >= CHANNELS {
                break;
            }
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
            hdr.push(Span::styled(
                center_text(&format!("CH{}", ch + 1), cols.cell_w),
                style,
            ));
            if slot + 1 < cols.vis_ch {
                hdr.push(Span::styled(cols.sep_text, theme.border_style()));
            }
        }
        out_lines.push(Line::from(hdr));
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
            let prefix = if cols.compact {
                format!("{}{:02}", marker, row)
            } else {
                format!("{}{:02} ", marker, row)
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
                let sep_lines: Vec<Line> = (0..inner.height)
                    .map(|_| Line::from(Span::styled("│", theme.border_style())))
                    .collect();
                frame.render_widget(
                    Paragraph::new(sep_lines),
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
                    " {} · {} · [Ctrl+2] {} ",
                    self.tr("SONG & INSTRUMENT", "歌曲与乐器"),
                    if focused { self.tr("EDIT", "编辑") } else { self.tr("VIEW", "查看") },
                    self.tr("focus", "聚焦")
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


    fn footer_f_items(&self) -> Vec<(&'static str, &'static str)> {
        if self.lang.is_zh() {
            vec![
                ("F1", "新建"),
                ("F2", "打开"),
                ("F3", "保存"),
                ("F4", "关闭"),
                ("F5", "重置"),
                ("F6", "改名"),
                ("F7", "导出"),
                ("F8", "循环"),
                ("F9", "示波器"),
                ("F10", "全屏"),
                ("F11", "语言"),
                ("F12", "帮助"),
            ]
        } else {
            vec![
                ("F1", "New"),
                ("F2", "Open"),
                ("F3", "Save"),
                ("F4", "Close"),
                ("F5", "Reset"),
                ("F6", "Rename"),
                ("F7", "Export"),
                ("F8", "Loop"),
                ("F9", "Scope"),
                ("F10", "Full"),
                ("F11", "Lang"),
                ("F12", "Help"),
            ]
        }
    }

    fn footer_lines(&self, width: usize) -> Vec<Line<'static>> {
        let w = width.max(1);
        let theme = self.theme;
        let muted = theme.muted_style();
        let msg_style = if self.message_is_error {
            theme.error_style().add_modifier(Modifier::BOLD)
        } else {
            theme.ok_style()
        };
        // Row 1: global F1-F12 shortcuts on the left, current behavior/status on the far right.
        let f_items = self.footer_f_items();
        let sep = " · ";
        let sep_w = text_display_width(sep);
        let item_text = |k: &str, l: &str| format!("{k} {l}");
        let all_width: usize = f_items
            .iter()
            .map(|(k, l)| text_display_width(&item_text(k, l)))
            .sum::<usize>()
            + sep_w * f_items.len().saturating_sub(1);
        let msg_raw = self.message.clone();
        let msg_full_w = text_display_width(&msg_raw);
        let mut shown_count = f_items.len();
        let mut left_w = all_width;
        let mut msg_text = msg_raw.clone();
        if all_width + 1 + msg_full_w > w {
            let min_msg = 8usize.min((w / 3).max(1)).max(1);
            if all_width + 1 + min_msg <= w {
                let avail = w.saturating_sub(all_width + 1);
                msg_text = truncate_display(&msg_raw, avail);
            } else {
                let max_msg = msg_full_w.min((w / 3).max(4));
                msg_text = truncate_display(&msg_raw, max_msg);
                let msg_show_w = text_display_width(&msg_text);
                let left_budget = w.saturating_sub(msg_show_w + 1);
                let mut acc = 0usize;
                let mut count = 0usize;
                for (k, l) in &f_items {
                    let iw = text_display_width(&item_text(k, l));
                    let need = if count == 0 { iw } else { sep_w + iw };
                    if acc + need <= left_budget {
                        acc += need;
                        count += 1;
                    } else {
                        break;
                    }
                }
                shown_count = count;
                left_w = acc;
            }
        }
        let msg_w = text_display_width(&msg_text);
        let pad = w.saturating_sub(left_w + msg_w);
        let mut spans: Vec<Span<'static>> = Vec::new();
        for (idx, (k, l)) in f_items[..shown_count].iter().enumerate() {
            if idx > 0 {
                spans.push(Span::styled(sep, muted));
            }
            spans.push(Span::styled((*k).to_string(), theme.accent_style()));
            spans.push(Span::styled(format!(" {l}"), muted));
        }
        if pad > 0 {
            spans.push(Span::styled(" ".repeat(pad), muted));
        }
        if !msg_text.is_empty() {
            spans.push(Span::styled(msg_text, msg_style));
        }
        let line1 = Line::from(spans);
        let items = self.footer_hint_items();
        let packed = pack_footer_hint_lines(&items, w);
        let line2 = Line::from(Span::styled(packed[0].clone(), muted));
        let line3 = Line::from(Span::styled(packed[1].clone(), muted));
        vec![line1, line2, line3]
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

    fn draw_jianpu(&self, frame: &mut Frame, area: Rect) {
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
        let visible_rows = inner_h.min(ROWS).min(8);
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
        let prefix_w = 3usize;
        let sep_w = 1usize;
        let avail = width.saturating_sub(prefix_w);
        let mut vis_ch = CHANNELS;
        let mut cell_w = 3usize;
        if avail >= CHANNELS * 3 + (CHANNELS - 1) * sep_w {
            cell_w = (avail.saturating_sub((CHANNELS - 1) * sep_w) / CHANNELS).clamp(3, 9);
        } else {
            vis_ch = ((avail + sep_w) / (3 + sep_w)).clamp(1, CHANNELS);
        }
        let start_ch = if vis_ch >= CHANNELS {
            0
        } else {
            self.cursor_ch
                .saturating_sub(vis_ch / 2)
                .min(CHANNELS - vis_ch)
        };
        let pat_idx = self.pattern_index();
        let pattern = self.song.patterns.get(pat_idx);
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
            let pad_default = if let Some(bg) = row_bg {
                theme.text_style().bg(bg)
            } else {
                theme.text_style()
            };
            let mut spans = vec![
                Span::styled(format!("{:02}", row), prefix_style),
                Span::styled(" ", if row_bg.is_some() { prefix_style } else { pad_default }),
            ];
            for slot in 0..vis_ch {
                let ch = start_ch + slot;
                let cell = pattern
                    .and_then(|p| p.rows.get(row))
                    .and_then(|r| r.get(ch))
                    .copied()
                    .unwrap_or_default();
                let token = jianpu_cell_token(cell);
                let cursor_cell = play_row.is_none() && row == self.cursor_row && ch == self.cursor_ch;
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
                let mut token: String = token.chars().collect();
                while token.chars().map(char_cell_width).sum::<usize>() > cell_w {
                    token.pop();
                }
                let tw = token.chars().map(char_cell_width).sum::<usize>();
                let left = cell_w.saturating_sub(tw) / 2;
                let right = cell_w.saturating_sub(tw + left);
                spans.push(Span::styled(" ".repeat(left), style));
                spans.push(Span::styled(token, style));
                spans.push(Span::styled(" ".repeat(right), style));
                if slot + 1 < vis_ch {
                    spans.push(Span::styled("│", sep_style));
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
            if focused { self.tr("SELECT", "选择") } else { self.tr("[Ctrl+3]", "[Ctrl+3]") }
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
        let visible = (inner.height as usize).min(8);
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

    fn footer_hint_items(&self) -> Vec<String> {
        let zh = self.lang.is_zh();
        if self.layout_edit {
            return if zh {
                vec![
                    "←→ 减少/增加宽度",
                    "↑↓ 减少/增加高度",
                    "Alt+←→↑↓ 与周围窗口对调",
                    "Ctrl+1/2/3 切换焦点窗口",
                    "Ctrl+0 保存",
                    "Alt+0 或 Ctrl+Shift+0 保存",
                    "Esc 取消",
                ]
                .into_iter()
                .map(String::from)
                .collect()
            } else {
                vec![
                    "←→ decrease/increase width",
                    "↑↓ decrease/increase height",
                    "Alt+arrows swap with neighbor",
                    "Ctrl+1/2/3 switch focused window",
                    "Ctrl+0 save",
                    "Alt+0 or Ctrl+Shift+0 save",
                    "Esc cancel",
                ]
                .into_iter()
                .map(String::from)
                .collect()
            };
        }
        if let Some(fp) = &self.file_prompt {
            if fp.kind == PromptKind::Open {
                return if zh {
                    vec![
                        "Enter 打开选中项/输入路径",
                        "↑/↓ 选择结果/命令历史",
                        "Tab 路径补全",
                        "ls / cd / pwd / chmod / help 命令",
                        "PgUp/PgDn 滚动输出",
                        "Ctrl+U 清空",
                        "Esc 取消",
                    ]
                } else {
                    vec![
                        "Enter open selected/typed path",
                        "↑/↓ select result/command history",
                        "Tab path completion",
                        "ls / cd / pwd / chmod / help commands",
                        "PgUp/PgDn scroll output",
                        "Ctrl+U clear",
                        "Esc cancel",
                    ]
                }
                .into_iter()
                .map(String::from)
                .collect();
            }
        }
        if self.file_prompt.is_some() || self.section_prompt.is_some() {
            return if zh {
                vec![
                    "Enter 确认",
                    "Esc 取消",
                    "Ctrl+U 清空",
                    "←/→ Home/End 移动光标",
                    "Backspace/Delete 删除",
                ]
                .into_iter()
                .map(String::from)
                .collect()
            } else {
                vec![
                    "Enter confirm",
                    "Esc cancel",
                    "Ctrl+U clear",
                    "←/→ Home/End move cursor",
                    "Backspace/Delete erase",
                ]
                .into_iter()
                .map(String::from)
                .collect()
            };
        }
        if self.show_sections {
            return if zh {
                vec![
                    "↑↓ 选择", "Enter 跳转", "←/→ 速度", "Alt+8/9 行数",
                    "n 新增", "r 重命名", "d 删除", "Esc 关闭",
                ]
            } else {
                vec![
                    "↑↓ select", "Enter jump", "←/→ speed", "Alt+8/9 rows",
                    "n add", "r rename", "d delete", "Esc close",
                ]
            }
            .into_iter()
            .map(String::from)
            .collect();
        }
        if self.note_panel.is_some() {
            return if zh {
                vec![
                    "Enter 写入当前格",
                    "Esc 关闭",
                    "←/→ 移动光标",
                    "Home/End 行首/行尾",
                    "输入 覆盖当前字符",
                    "Backspace 删除左侧",
                    "Delete 删除光标处",
                    "Ctrl+U 清空",
                    "↑↓ 自动切换当前字段提示",
                ]
            } else {
                vec![
                    "Enter write cell",
                    "Esc close",
                    "←/→ move cursor",
                    "Home/End line start/end",
                    "type overwrites current char",
                    "Backspace delete left",
                    "Delete delete at cursor",
                    "Ctrl+U clear",
                    "hints switch automatically with cursor field",
                ]
            }
            .into_iter()
            .map(String::from)
            .collect();
        }
        if self.pattern_search.is_some() {
            return if zh {
                vec![
                    "输入关键字搜索",
                    "↑↓ 选择结果",
                    "Tab 试听选中结果",
                    "Enter 跳转到选中格",
                    "←→ 超出时横向滚动",
                    "Esc 关闭",
                ]
            } else {
                vec![
                    "type keyword to search",
                    "↑↓ select result",
                    "Tab audition selected result",
                    "Enter jump to selected cell",
                    "←→ horizontal scroll when overflow",
                    "Esc close",
                ]
            }
            .into_iter()
            .map(String::from)
            .collect();
        }
        if self.show_export {
            return if zh {
                vec!["↑↓/j/k 选择格式", "Enter 导出", "Esc 取消"]
            } else {
                vec!["↑↓/j/k select format", "Enter export", "Esc cancel"]
            }
            .into_iter()
            .map(String::from)
            .collect();
        }
        if self.close_prompt.is_some() {
            return if zh {
                vec!["←/→ 或 h/l 选择", "Enter 确认", "Esc 取消"]
            } else {
                vec!["←/→ or h/l select", "Enter confirm", "Esc cancel"]
            }
            .into_iter()
            .map(String::from)
            .collect();
        }
        if self.show_shortcuts {
            return if zh {
                vec!["输入英文/关键字搜索", "↑↓ 选择", "Enter 执行", "Esc/Ctrl+F12 关闭"]
            } else {
                vec!["type English/keyword to search", "↑↓ select", "Enter execute", "Esc/Ctrl+F12 close"]
            }
            .into_iter()
            .map(String::from)
            .collect();
        }
        if self.show_help {
            return if zh {
                vec!["←/→ 翻页", "↑↓ 滚动", "1-9 跳页", "Home/End 首尾", "F12/Esc 关闭"]
            } else {
                vec!["←/→ page", "↑↓ scroll", "1-9 jump", "Home/End first/last", "F12/Esc close"]
            }
            .into_iter()
            .map(String::from)
            .collect();
        }
        match self.focus {
            Focus::Pattern => if zh {
                vec![
                    "Space 播放/停止",
                    "Enter 代码面板",
                    "Tab 搜索",
                    "1-7 简谱",
                    "f 试听格",
                    "g 试听行",
                    "s 静音",
                    "z 撤回",
                    "t 重做",
                    "8/9 循环起点/终点",
                    "q/e 上/下一章节",
                    "[/] 删除/新增章节",
                    "c/v 复制/粘贴",
                    "x/o 删除/插入行",
                    "=/- BPM 加减",
                    "u/d 八度加减",
                    "b 切换通道引擎",
                    ",/. 章节速度",
                ]
            } else {
                vec![
                    "Space play/stop",
                    "Enter code panel",
                    "Tab search",
                    "1-7 jianpu",
                    "f cell",
                    "g row",
                    "s mute",
                    "z undo",
                    "t redo",
                    "8/9 loop start/end",
                    "q/e prev/next section",
                    "[/] delete/add section",
                    "c/v copy/paste",
                    "x/o delete/insert row",
                    "=/- BPM +/-",
                    "u/d octave +/-",
                    "b channel engine",
                    ",/. section speed",
                ]
            }
            .into_iter()
            .map(String::from)
            .collect(),
            Focus::Control => if zh {
                vec![
                    "↑↓ 或 j/k 选择",
                    "←→ 或 h/l 调整",
                    "Ctrl+1 聚焦编曲",
                    "Ctrl+3 聚焦历史",
                ]
            } else {
                vec![
                    "↑↓ or j/k select",
                    "←→ or h/l adjust",
                    "Ctrl+1 focus Pattern",
                    "Ctrl+3 focus History",
                ]
            }
            .into_iter()
            .map(String::from)
            .collect(),
            Focus::History => if zh {
                vec![
                    "↑↓ 或 j/k 选择",
                    "Ctrl+1 聚焦编曲",
                    "Ctrl+2 聚焦歌曲与乐器",
                    "z/t 编曲窗口撤回/重做",
                ]
            } else {
                vec![
                    "↑↓ or j/k select",
                    "Ctrl+1 focus Pattern",
                    "Ctrl+2 focus Song & Instrument",
                    "z/t undo/redo in Pattern",
                ]
            }
            .into_iter()
            .map(String::from)
            .collect(),
        }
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
        let wrapped_lines = wrap_tutorial_lines(page_lines, inner_w);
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
                " ←/→ 翻页 ({}/{}) · ↑/↓ PgUp/PgDn 滚动 ({}) · 1-9 跳页 · Home/End 顶部 · F12/Esc 关闭 ",
                page_idx + 1,
                pages.len(),
                scroll
            )
        } else {
            format!(
                " ←/→ page ({}/{}) · ↑/↓ PgUp/PgDn scroll ({}) · 1-9 jump · Home top · F12/Esc close ",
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

fn shortcut_to_key_event(label: &str) -> Option<KeyEvent> {
    let first = label.split(" / ").next().unwrap_or(label).trim();
    let mut mods = KeyModifiers::NONE;
    let mut rest = first;
    if let Some(r) = rest.strip_prefix("Ctrl+") {
        mods |= KeyModifiers::CONTROL;
        rest = r;
    }
    if let Some(r) = rest.strip_prefix("Alt+") {
        mods |= KeyModifiers::ALT;
        rest = r;
    }
    let code = match rest {
        "Esc" => KeyCode::Esc,
        "Enter" => KeyCode::Enter,
        "Tab" => KeyCode::Tab,
        "Space" => KeyCode::Char(' '),
        "Backspace" => KeyCode::Backspace,
        "Del" | "Delete" => KeyCode::Delete,
        "←" => KeyCode::Left,
        "→" => KeyCode::Right,
        "↑" => KeyCode::Up,
        "↓" => KeyCode::Down,
        "PgUp" => KeyCode::PageUp,
        "PgDn" => KeyCode::PageDown,
        "Home" => KeyCode::Home,
        "End" => KeyCode::End,
        "?" => KeyCode::Char('?'),
        "\\" => KeyCode::Char('\\'),
        s if s.len() == 1 => KeyCode::Char(s.chars().next()?),
        s if s.starts_with('F') => {
            let n: u8 = s[1..].parse().ok()?;
            KeyCode::F(n)
        }
        _ => return None,
    };
    Some(KeyEvent::new(code, mods))
}

fn wrap_words_display(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0usize;
    for word in text.split_whitespace() {
        let ww = text_display_width(word);
        if ww > width {
            if !cur.is_empty() {
                lines.push(cur);
                cur = String::new();
                cur_w = 0;
            }
            let mut chunk = String::new();
            let mut cw = 0usize;
            for ch in word.chars() {
                let w = char_cell_width(ch);
                if cw + w > width && !chunk.is_empty() {
                    lines.push(chunk);
                    chunk = String::new();
                    cw = 0;
                }
                chunk.push(ch);
                cw += w;
            }
            if !chunk.is_empty() {
                cur = chunk;
                cur_w = cw;
            }
        } else if cur.is_empty() {
            cur = word.to_string();
            cur_w = ww;
        } else if cur_w + 1 + ww <= width {
            cur.push(' ');
            cur.push_str(word);
            cur_w += 1 + ww;
        } else {
            lines.push(cur);
            cur = word.to_string();
            cur_w = ww;
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

fn pad_right_display(text: &str, width: usize) -> String {
    let w = text_display_width(text);
    format!("{text}{}", " ".repeat(width.saturating_sub(w)))
}

fn layout_search_columns(labels: &[String], rows: &[Vec<String>]) -> (Vec<usize>, usize) {
    let n = labels.len();
    if n == 0 {
        return (Vec::new(), 2);
    }
    let widths: Vec<usize> = (0..n)
        .map(|i| {
            rows.iter()
                .map(|r| text_display_width(r.get(i).map(|s| s.as_str()).unwrap_or("")))
                .max()
                .unwrap_or(0)
                .max(text_display_width(&labels[i]))
        })
        .collect();
    (widths, 2)
}

fn slice_display_columns(text: &str, start_col: usize, max_width: usize) -> String {
    if max_width == 0 {
        return String::new();
    }
    let mut col = 0usize;
    let mut out = String::new();
    let mut out_w = 0usize;
    for ch in text.chars() {
        let w = char_cell_width(ch);
        let next = col + w;
        if next <= start_col {
            col = next;
            continue;
        }
        if col < start_col {
            // A wide char straddles the left edge: show spaces for visible cells.
            let visible = next.saturating_sub(start_col);
            if out_w + visible > max_width {
                break;
            }
            out.push_str(&" ".repeat(visible));
            out_w += visible;
            col = next;
            continue;
        }
        if out_w + w > max_width {
            break;
        }
        out.push(ch);
        out_w += w;
        col = next;
    }
    if out_w < max_width {
        out.push_str(&" ".repeat(max_width - out_w));
    }
    out
}


fn format_search_labels(labels: &[String], widths: &[usize], gap: usize) -> String {
    let mut row = String::from("  ");
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            row.push_str(&" ".repeat(gap));
        }
        let fitted = truncate_display(label, widths[i]);
        row.push_str(&center_text(&fitted, widths[i]));
    }
    row
}

fn format_search_row(values: &[String], widths: &[usize], gap: usize, marker: &str) -> String {
    let mut row = pad_right_display(marker, 2);
    for (i, width) in widths.iter().enumerate() {
        if i > 0 {
            row.push_str(&" ".repeat(gap));
        }
        let value = values.get(i).map(|s| s.as_str()).unwrap_or("");
        let fitted = truncate_display(value, *width);
        row.push_str(&center_text(&fitted, *width));
    }
    row
}


fn wrap_pipe_items(body: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let sep = " || ";
    let sep_w = text_display_width(sep);
    let items: Vec<&str> = body.split(sep).collect();
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_w = 0usize;
    let push_item_chunks = |lines: &mut Vec<String>, cur: &mut String, cur_w: &mut usize, item: &str| {
        let iw = text_display_width(item);
        if iw <= width {
            *cur = item.to_string();
            *cur_w = iw;
        } else {
            let chunks = wrap_words_display(item, width);
            for (ci, chunk) in chunks.iter().enumerate() {
                if ci + 1 < chunks.len() {
                    lines.push(chunk.clone());
                } else {
                    *cur = chunk.clone();
                    *cur_w = text_display_width(cur);
                }
            }
        }
    };
    for item in items {
        let iw = text_display_width(item);
        if cur.is_empty() {
            push_item_chunks(&mut lines, &mut cur, &mut cur_w, item);
        } else if cur_w + sep_w + iw <= width {
            cur.push_str(sep);
            cur.push_str(item);
            cur_w += sep_w + iw;
        } else if cur_w + sep_w <= width {
            cur.push_str(sep);
            lines.push(cur);
            cur = String::new();
            cur_w = 0;
            push_item_chunks(&mut lines, &mut cur, &mut cur_w, item);
        } else {
            lines.push(cur);
            cur = String::new();
            cur_w = 0;
            if sep_w + iw <= width {
                cur.push_str(sep);
                cur.push_str(item);
                cur_w = sep_w + iw;
            } else {
                push_item_chunks(&mut lines, &mut cur, &mut cur_w, item);
            }
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}


fn wrap_labeled_line(label: &str, value: &str, width: usize) -> Vec<String> {
    let prefix = format!("{label}: ");
    let prefix_w = text_display_width(&prefix);
    let value_w = width.saturating_sub(prefix_w).max(1);
    let chunks = wrap_words_display(value, value_w);
    let mut out = Vec::new();
    for (idx, chunk) in chunks.into_iter().enumerate() {
        if idx == 0 {
            out.push(format!("{prefix}{chunk}"));
        } else {
            out.push(format!("{}{chunk}", " ".repeat(prefix_w)));
        }
    }
    out
}


fn centered_list_start(selected: usize, len: usize, height: usize) -> usize {
    if len == 0 || height == 0 || len <= height {
        return 0;
    }
    let half = height.saturating_sub(1) / 2;
    selected
        .saturating_sub(half)
        .min(len.saturating_sub(height))
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|p| p.join("rkt"))
}

fn layout_config_path() -> Option<PathBuf> {
    Some(config_dir()?.join("layout.json"))
}

fn load_layout_config() -> Option<LayoutConfig> {
    let path = layout_config_path()?;
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_layout_config(layout: &LayoutConfig) -> bool {
    let Some(path) = layout_config_path() else { return false; };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    serde_json::to_string_pretty(layout)
        .ok()
        .map(|body| fs::write(path, body).is_ok())
        .unwrap_or(false)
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

fn char_cell_width(c: char) -> usize {
    if (c as u32) >= 0x2E80 { 2 } else { 1 }
}

fn push_wrapped_styled(
    lines: &mut Vec<Line<'static>>,
    text: &str,
    style: ratatui::style::Style,
    width: usize,
) {
    for part in wrap_text_chars(text, width) {
        lines.push(Line::from(Span::styled(part, style)));
    }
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

fn pack_footer_hint_lines(items: &[String], width: usize) -> [String; 2] {
    let width = width.max(1);
    let sep = " · ";
    let sep_w = text_display_width(sep);
    let mut lines: [String; 2] = [String::new(), String::new()];
    let mut line_idx = 0usize;
    let mut cur_w = 0usize;
    for item in items {
        let iw = text_display_width(item);
        loop {
            if line_idx >= 2 {
                return lines;
            }
            let need = if lines[line_idx].is_empty() {
                iw
            } else {
                sep_w + iw
            };
            if cur_w + need <= width {
                if !lines[line_idx].is_empty() {
                    lines[line_idx].push_str(sep);
                }
                lines[line_idx].push_str(item);
                cur_w += need;
                break;
            }
            line_idx += 1;
            cur_w = 0;
        }
    }
    lines
}

fn clip_spans_to_width(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    if width == 0 {
        return Vec::new();
    }
    let total: usize = spans
        .iter()
        .map(|s| text_display_width(&s.content))
        .sum();
    let truncated = total > width;
    let limit = if truncated { width.saturating_sub(1) } else { width };
    let mut out: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;
    let mut last_style = None;
    for span in spans {
        last_style = Some(span.style);
        if used >= limit {
            break;
        }
        let mut text = String::new();
        for ch in span.content.chars() {
            let w = char_cell_width(ch);
            if used + w > limit {
                break;
            }
            text.push(ch);
            used += w;
        }
        if !text.is_empty() {
            out.push(Span::styled(text, span.style));
        }
    }
    if truncated && width > 0 {
        if let Some(style) = last_style {
            out.push(Span::styled("…", style));
        }
    }
    out
}

#[allow(dead_code)]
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

#[allow(dead_code)]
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
        PushKeyboardEnhancementFlags(
            KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
                | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
        )
    );
    let mut app = App::new(song, no_audio, lang);
    let result = event_loop(&mut terminal, &mut app);
    let _ = crossterm::execute!(std::io::stdout(), PopKeyboardEnhancementFlags);
    ratatui::restore();
    result
}

fn normalize_key_event(mut key: KeyEvent) -> KeyEvent {
    if !key.modifiers.contains(KeyModifiers::CONTROL)
        && !key.modifiers.contains(KeyModifiers::ALT)
        && key.modifiers.contains(KeyModifiers::SHIFT)
    {
        if let KeyCode::Char(c) = key.code {
            let mapped = match c {
                'a'..='z' => c.to_ascii_uppercase(),
                '/' => '?',
                '1' => '!',
                '2' => '@',
                '3' => '#',
                '4' => '$',
                '5' => '%',
                '6' => '^',
                '7' => '&',
                '8' => '*',
                '9' => '(',
                '0' => ')',
                '-' => '_',
                '=' => '+',
                '[' => '{',
                ']' => '}',
                '\\' => '|',
                ';' => ':',
                '\'' => '"',
                ',' => '<',
                '.' => '>',
                '`' => '~',
                other => other,
            };
            if mapped != c {
                key.code = KeyCode::Char(mapped);
                key.modifiers.remove(KeyModifiers::SHIFT);
            }
        }
    }
    key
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
                    if !app.handle_key(normalize_key_event(key)) {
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

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    fn fkey(n: u8) -> KeyEvent {
        KeyEvent::new(KeyCode::F(n), KeyModifiers::NONE)
    }

    #[test]
    fn note_panel_cursor_field_detection_compact_and_spaced() {
        let chars = |s: &str| s.chars().collect::<Vec<char>>();
        let compact = chars("C-404445");
        assert_eq!(note_panel_field(&compact, 0), NoteField::Note);
        assert_eq!(note_panel_field(&compact, 2), NoteField::Note);
        assert_eq!(note_panel_field(&compact, 3), NoteField::Instrument);
        assert_eq!(note_panel_field(&compact, 4), NoteField::Instrument);
        assert_eq!(note_panel_field(&compact, 5), NoteField::Effect);
        assert_eq!(note_panel_field(&compact, 8), NoteField::Effect);
        let spaced = chars("C-4 04 445");
        assert_eq!(note_panel_field(&spaced, 2), NoteField::Note);
        assert_eq!(note_panel_field(&spaced, 3), NoteField::Instrument);
        assert_eq!(note_panel_field(&spaced, 4), NoteField::Instrument);
        assert_eq!(note_panel_field(&spaced, 5), NoteField::Instrument);
        assert_eq!(note_panel_field(&spaced, 6), NoteField::Effect);
        assert_eq!(note_panel_field(&spaced, 10), NoteField::Effect);
        assert_eq!(note_panel_field(&[], 0), NoteField::Note);
    }

    #[test]
    fn note_panel_support_hints_contain_all_values_for_current_field() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        let (note_title, note_body) = app.note_support_hint(NoteField::Note);
        assert!(note_title.contains("音符"));
        for token in ["C-4：do", "C#4：#do", "B-8：si", "OFF：休止", "...：清空音符", "---：清空音符"] {
            assert!(note_body.contains(token), "missing note hint {token}");
        }
        assert!(note_body.contains(" || "), "items must be separated by ' || '");
        assert!(!note_body.contains('(') && !note_body.contains('（'), "no parentheses");
        let (inst_title, inst_body) = app.note_support_hint(NoteField::Instrument);
        assert!(inst_title.contains("乐器"));
        assert!(inst_body.contains("--：无乐器"));
        for (i, inst) in app.song.instruments.iter().enumerate() {
            assert!(
                inst_body.contains(&format!("{:02}：{}", i + 1, inst.name)),
                "missing instrument {}",
                inst.name
            );
        }
        assert!(!inst_body.contains('(') && !inst_body.contains('（'));
        let (eff_title, eff_body) = app.note_support_hint(NoteField::Effect);
        assert!(eff_title.contains("效果"));
        for token in ["---：无效果", "0xx：琶音", "1xx：滑音加", "2xx：滑音减", "4xx：颤音", "Axx：音量滑"] {
            assert!(eff_body.contains(token), "missing effect hint {token}");
        }
        assert!(eff_body.contains(" || "));
        assert!(!eff_body.contains('(') && !eff_body.contains('（'), "no parentheses");
        // Space-pipe-separated wrapping preserves separators and widths.
        let wrapped = wrap_pipe_items("A-1：do || B-2：re || C-3：mi", 14);
        assert!(wrapped.len() > 1);
        for line in &wrapped {
            assert!(text_display_width(line) <= 14, "line too wide: {line}");
        }
        let joined: String = wrapped.join("");
        assert_eq!(joined.matches(" || ").count(), 2, "all separators preserved: {wrapped:?}");
        assert_eq!(joined, "A-1：do || B-2：re || C-3：mi");
        // Realtime switching: clear -> Note, type complete note -> Instrument,
        // type complete instrument -> Effect.
        app.open_note_panel();
        app.handle_note_panel_key(ctrl('u'));
        let panel = app.note_panel.as_ref().unwrap();
        assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Note);
        for ch in "C-4".chars() {
            app.handle_note_panel_key(key(KeyCode::Char(ch)));
        }
        let panel = app.note_panel.as_ref().unwrap();
        assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Instrument);
        for ch in "04".chars() {
            app.handle_note_panel_key(key(KeyCode::Char(ch)));
        }
        let panel = app.note_panel.as_ref().unwrap();
        assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Effect);
        // Moving cursor back to note position switches hint back to notes.
        app.note_panel.as_mut().unwrap().cursor = 2;
        let panel = app.note_panel.as_ref().unwrap();
        assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Note);
    }

    #[test]
    fn note_panel_moves_cursor_and_overwrites_single_position_with_live_hints() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.open_note_panel();
        app.handle_note_panel_key(ctrl('u'));
        for ch in "C-404445".chars() {
            app.handle_note_panel_key(key(KeyCode::Char(ch)));
        }
        {
            let panel = app.note_panel.as_ref().unwrap();
            assert_eq!(panel.input.iter().collect::<String>(), "C-404445");
            assert_eq!(panel.cursor, 8);
            assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Effect);
        }
        for _ in 0..5 {
            app.handle_note_panel_key(key(KeyCode::Left));
        }
        {
            let panel = app.note_panel.as_ref().unwrap();
            assert_eq!(panel.cursor, 3);
            assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Instrument);
        }
        app.handle_note_panel_key(key(KeyCode::Char('1')));
        {
            let panel = app.note_panel.as_ref().unwrap();
            assert_eq!(panel.input.iter().collect::<String>(), "C-414445");
            assert_eq!(panel.input.len(), 8, "overwrite must not shift/insert");
            assert_eq!(panel.cursor, 4);
            assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Instrument);
        }
        app.handle_note_panel_key(key(KeyCode::Left));
        app.handle_note_panel_key(key(KeyCode::Left));
        {
            let panel = app.note_panel.as_ref().unwrap();
            assert_eq!(panel.cursor, 2);
            assert_eq!(note_panel_field(&panel.input, panel.cursor), NoteField::Note);
        }
        app.handle_note_panel_key(key(KeyCode::Char('5')));
        {
            let panel = app.note_panel.as_ref().unwrap();
            assert_eq!(panel.input.iter().collect::<String>(), "C-514445");
            assert_eq!(panel.input.len(), 8);
        }
        let chars: Vec<char> = "C-404445".chars().collect();
        let (before, after) = note_panel_input_window(&chars, 3, 10);
        assert_eq!(before, "C-4");
        assert_eq!(after, "04445");
        let (before, after) = note_panel_input_window(&chars, 2, 10);
        assert_eq!(before, "C-");
        assert_eq!(after, "404445");
        let (before, after) = note_panel_input_window(&chars, 8, 3);
        assert_eq!(before, "445");
        assert_eq!(after, "");
    }

    #[test]
    fn ctrl0_and_terminal_fallback_keys_toggle_layout_edit() {
        // Ctrl+0 via enhanced keyboard protocol
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.handle_key(ctrl('0'));
        assert!(app.layout_edit);
        app.handle_key(ctrl('0'));
        assert!(!app.layout_edit);
        // Terminals like foot consume Ctrl+0 for font reset; fallbacks work.
        let alt0 = KeyEvent::new(KeyCode::Char('0'), KeyModifiers::ALT);
        app.handle_key(alt0);
        assert!(app.layout_edit);
        app.handle_key(alt0);
        assert!(!app.layout_edit);
        let ctrl_shift0 = KeyEvent::new(
            KeyCode::Char('0'),
            KeyModifiers::CONTROL | KeyModifiers::SHIFT,
        );
        app.handle_key(ctrl_shift0);
        assert!(app.layout_edit);
        app.handle_key(ctrl_shift0);
        assert!(!app.layout_edit);
        // Layout edit finish via fallback while active.
        app.handle_key(alt0);
        assert!(app.layout_edit);
        app.handle_key(KeyCode::Esc.into());
        assert!(!app.layout_edit);
    }

    #[test]
    fn normalize_shifted_keys_from_all_escape_keyboard_protocol() {
        let upper = normalize_key_event(KeyEvent::new(
            KeyCode::Char('a'),
            KeyModifiers::SHIFT,
        ));
        assert_eq!(upper.code, KeyCode::Char('A'));
        assert!(!upper.modifiers.contains(KeyModifiers::SHIFT));
        let qmark = normalize_key_event(KeyEvent::new(
            KeyCode::Char('/'),
            KeyModifiers::SHIFT,
        ));
        assert_eq!(qmark.code, KeyCode::Char('?'));
        let bang = normalize_key_event(KeyEvent::new(
            KeyCode::Char('1'),
            KeyModifiers::SHIFT,
        ));
        assert_eq!(bang.code, KeyCode::Char('!'));
        // Already shifted symbol with SHIFT preserved by crossterm stays valid.
        let qmark2 = normalize_key_event(KeyEvent::new(
            KeyCode::Char('?'),
            KeyModifiers::SHIFT,
        ));
        assert_eq!(qmark2.code, KeyCode::Char('?'));
        // Ctrl/Alt combos are not normalized here.
        let ctrl_a = normalize_key_event(KeyEvent::new(
            KeyCode::Char('a'),
            KeyModifiers::CONTROL,
        ));
        assert_eq!(ctrl_a.code, KeyCode::Char('a'));
    }

    #[test]
    fn jianpu_digits_insert_notes_without_auto_advance_and_zero_off_stays() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.cursor_row = 0;
        app.cursor_ch = 0;
        app.handle_key(key(KeyCode::Char('1')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(60));
        assert_eq!(app.cursor_row, 0, "note entry must not auto-advance");
        assert_eq!(app.song.patterns[0].rows[0][0].inst, Some(0));
        app.handle_key(key(KeyCode::Char('7')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(71));
        app.handle_key(key(KeyCode::Char('0')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Off);
        app.cursor_ch = 1;
        app.handle_key(key(KeyCode::Char('5')));
        assert_eq!(app.song.patterns[0].rows[0][1].note, CellNote::Note(67));
        assert_eq!(app.history.len(), 5);
    }

    #[test]
    fn legacy_piano_keys_no_longer_insert_notes() {
        let letters = ['z', 's', 'x', 'd', 'c', 'v', 'g', 'b', 'h', 'n', 'j', 'm', 'q', 'w', 'e', 'r', 't', 'y', 'u'];
        for c in letters {
            let mut app = App::new(Song::new(), true, Lang::Zh);
            app.focus = Focus::Pattern;
            app.handle_key(key(KeyCode::Char(c)));
            assert!(
                app.song.patterns[0].rows.iter().all(|r| r.iter().all(|cell| cell.note == CellNote::Empty)),
                "legacy piano letter {c} must not insert notes"
            );
        }
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.handle_key(key(KeyCode::Char('#')));
        app.handle_key(key(KeyCode::Char('1')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(60));
    }

    #[test]
    fn enter_note_panel_writes_compact_and_spaced_codes_and_rejects_invalid() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.cursor_row = 0;
        app.cursor_ch = 0;
        app.handle_key(key(KeyCode::Enter));
        assert!(app.note_panel.is_some());
        assert_eq!(app.active_modal(), 4);
        app.handle_key(ctrl('u'));
        for ch in "G-403047".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert!(app.note_panel.is_none());
        let cell = app.song.patterns[0].rows[0][0];
        assert_eq!(cell.note, CellNote::Note(67));
        assert_eq!(cell.inst, Some(2));
        assert_eq!(cell.effect, Effect::Arpeggio(0x47));

        app.cursor_ch = 1;
        app.handle_key(key(KeyCode::Enter));
        app.handle_key(ctrl('u'));
        for ch in "C-4 04 445".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        app.handle_key(key(KeyCode::Enter));
        let cell = app.song.patterns[0].rows[0][1];
        assert_eq!(cell.note, CellNote::Note(60));
        assert_eq!(cell.inst, Some(3));
        assert_eq!(cell.effect, Effect::Vibrato(0x45));

        app.cursor_ch = 2;
        app.handle_key(key(KeyCode::Enter));
        app.handle_key(ctrl('u'));
        for ch in "BAD-CODE".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert!(app.note_panel.is_some(), "invalid code keeps panel open");
        assert!(app.note_panel.as_ref().unwrap().error.is_some());
        app.handle_key(key(KeyCode::Esc));
        assert!(app.note_panel.is_none());
    }

    #[test]
    fn backspace_preserves_effect_and_delete_clears_everything() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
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
        let before = app.history.len();
        app.handle_key(key(KeyCode::Backspace));
        assert_eq!(app.history.len(), before);
        app.handle_key(key(KeyCode::Delete));
        let cell = app.song.patterns[0].rows[0][0];
        assert_eq!(cell.effect, Effect::None);
    }

    #[test]
    fn row_delete_insert_and_cell_octave_clipboard() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.song.patterns[0].rows[0][0].note = CellNote::Note(60);
        app.song.patterns[0].rows[1][0].note = CellNote::Note(62);
        app.cursor_row = 0;
        app.handle_key(key(KeyCode::Char('x')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(62));
        assert_eq!(app.song.patterns[0].rows[1][0].note, CellNote::Empty);
        assert_eq!(app.cursor_row, 0);
        app.handle_key(key(KeyCode::Char('o')));
        assert_eq!(app.cursor_row, 1);
        assert_eq!(app.song.patterns[0].rows[1][0].note, CellNote::Empty);
        assert_eq!(app.song.patterns[0].rows[2][0].note, CellNote::Empty);

        app.cursor_row = 0;
        app.handle_key(key(KeyCode::Char('u')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(74));
        app.handle_key(key(KeyCode::Char('D')));
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Note(62));

        app.handle_key(key(KeyCode::Char('c')));
        app.cursor_row = 1;
        app.handle_key(key(KeyCode::Char('v')));
        assert_eq!(app.song.patterns[0].rows[1][0].note, CellNote::Note(62));
    }

    #[test]
    fn bpm_and_section_shortcuts_work() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        let start_bpm = app.song.bpm;
        app.handle_key(key(KeyCode::Char('=')));
        assert_eq!(app.song.bpm, start_bpm + 1);
        app.handle_key(key(KeyCode::Char('-')));
        assert_eq!(app.song.bpm, start_bpm);

        let mut song = Song::new();
        song.order = vec![0, 0, 0];
        song.sections = vec![
            Section { name: "A".into(), order: 0, speed: None, rows: 64 },
            Section { name: "B".into(), order: 2, speed: None, rows: 64 },
        ];
        let mut app = App::new(song, true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.order_slot = 0;
        let global = app.song.speed;
        app.handle_key(key(KeyCode::Char(',')));
        assert_eq!(app.song.sections[0].speed, Some(global + 1));
        app.handle_key(key(KeyCode::Char('.')));
        assert_eq!(app.song.sections[0].speed, None);
        app.handle_key(key(KeyCode::Char('e')));
        assert_eq!(app.order_slot, 2);
        app.handle_key(key(KeyCode::Char('q')));
        assert_eq!(app.order_slot, 0);
        app.handle_key(key(KeyCode::Char('[')));
        assert_eq!(app.song.sections.len(), 1);
        app.handle_key(key(KeyCode::Char(']')));
        assert_eq!(app.song.sections.len(), 2);
        assert_eq!(app.order_slot, 1);
    }

    #[test]
    fn loop_recording_f8_and_escape_cancel() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.cursor_row = 2;
        app.handle_key(key(KeyCode::Char('8')));
        assert_eq!(app.loop_start, Some(2));
        assert!(app.loop_record_active);
        app.cursor_row = 6;
        app.handle_key(key(KeyCode::Char('9')));
        assert_eq!(app.loop_start, Some(2));
        assert_eq!(app.loop_end, Some(6));
        assert!(!app.loop_record_active);
        let header: String = app.header_spans().iter().map(|s| s.content.to_string()).collect();
        assert!(header.contains("循环行 3-7"), "{header}");
        let before = app.song.loop_song;
        app.handle_key(key(KeyCode::F(8)));
        assert_eq!(app.song.loop_song, !before);
        app.handle_key(key(KeyCode::Esc));
        assert_eq!(app.loop_start, None);
        assert_eq!(app.loop_end, None);
        assert_eq!(app.loop_record_active, false);
    }

    #[test]
    fn f2_open_prompt_file_commands_and_relative_open() {
        use std::os::unix::fs::PermissionsExt;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rkt-f2-test-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let proj = Song::new();
        save_project(&dir.join("proj.json"), &proj).unwrap();
        save_project(&dir.join("sub").join("inner.json"), &proj).unwrap();
        std::fs::set_permissions(dir.join("proj.json"), std::fs::Permissions::from_mode(0o600)).unwrap();
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.open_prompt(PromptKind::Open);
        assert!(app.file_prompt.is_some());
        app.file_prompt.as_mut().unwrap().cwd = dir.clone();
        let run_cmd = |app: &mut App, cmd: &str| {
            let p = app.file_prompt.as_mut().unwrap();
            p.input = cmd.chars().collect();
            p.cursor = p.input.len();
            app.handle_key(key(KeyCode::Enter));
        };
        run_cmd(&mut app, "ls");
        {
            let p = app.file_prompt.as_ref().unwrap();
            assert!(p.input.is_empty());
            assert!(p.error.is_none(), "{:?}", p.error);
            let out = p.output.join("\n");
            assert!(out.contains("proj.json"), "{out}");
            assert!(out.contains("sub/"), "{out}");
        }
        // Up/Down select result entries; input follows selected token
        assert_eq!(app.file_prompt.as_ref().unwrap().results.len(), 2);
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.file_prompt.as_ref().unwrap().selected_result, Some(0));
        assert_eq!(app.file_prompt.as_ref().unwrap().input.iter().collect::<String>(), "proj.json");
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.file_prompt.as_ref().unwrap().selected_result, Some(1));
        assert_eq!(app.file_prompt.as_ref().unwrap().input.iter().collect::<String>(), "sub/");
        app.handle_key(key(KeyCode::Up));
        assert_eq!(app.file_prompt.as_ref().unwrap().selected_result, Some(0));
        app.handle_key(ctrl('u'));
        assert!(app.file_prompt.as_ref().unwrap().input.is_empty());
        assert_eq!(app.file_prompt.as_ref().unwrap().selected_result, None);
        // cd changes prompt-local cwd, not process cwd
        let old_proc_cwd = std::env::current_dir().unwrap();
        run_cmd(&mut app, "cd sub");
        assert_eq!(app.file_prompt.as_ref().unwrap().cwd, std::fs::canonicalize(dir.join("sub")).unwrap());
        assert_eq!(std::env::current_dir().unwrap(), old_proc_cwd);
        run_cmd(&mut app, "ls");
        assert!(app.file_prompt.as_ref().unwrap().output.join("\n").contains("inner.json"));
        run_cmd(&mut app, "pwd");
        assert!(app.file_prompt.as_ref().unwrap().output.join("\n").contains("sub"));
        run_cmd(&mut app, "cd ..");
        assert_eq!(app.file_prompt.as_ref().unwrap().cwd, std::fs::canonicalize(&dir).unwrap());
        // chmod updates permissions
        run_cmd(&mut app, "chmod 644 proj.json");
        assert!(app.file_prompt.as_ref().unwrap().error.is_none());
        assert_eq!(
            std::fs::metadata(dir.join("proj.json")).unwrap().permissions().mode() & 0o777,
            0o644
        );
        // Tab completion
        {
            let p = app.file_prompt.as_mut().unwrap();
            p.input = "proj".chars().collect();
            p.cursor = 4;
            p.output.clear();
        }
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(
            app.file_prompt.as_ref().unwrap().input.iter().collect::<String>(),
            "proj.json"
        );
        // Open relative path: resolves against prompt cwd and closes prompt
        run_cmd(&mut app, "proj.json");
        assert!(app.file_prompt.is_none());
        assert_eq!(app.file_format, Some(FileFormat::Json));
        assert_eq!(app.current_path, Some(std::fs::canonicalize(dir.join("proj.json")).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn f2_result_selection_directory_enter_and_typed_result_name() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("rkt-f2-sel-{}-{stamp}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let proj = Song::new();
        save_project(&dir.join("proj.json"), &proj).unwrap();
        save_project(&dir.join("sub").join("inner.json"), &proj).unwrap();
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.open_prompt(PromptKind::Open);
        app.file_prompt.as_mut().unwrap().cwd = dir.clone();
        let run_cmd = |app: &mut App, cmd: &str| {
            let p = app.file_prompt.as_mut().unwrap();
            p.input = cmd.chars().collect();
            p.cursor = p.input.len();
            app.handle_key(key(KeyCode::Enter));
        };
        // ls -> select directory result and Enter enters it + auto lists contents
        run_cmd(&mut app, "ls");
        app.handle_key(key(KeyCode::Down)); // proj.json
        app.handle_key(key(KeyCode::Down)); // sub/
        assert_eq!(app.file_prompt.as_ref().unwrap().input.iter().collect::<String>(), "sub/");
        app.handle_key(key(KeyCode::Enter));
        {
            let p = app.file_prompt.as_ref().unwrap();
            assert_eq!(p.cwd, std::fs::canonicalize(dir.join("sub")).unwrap());
            assert!(p.output.join("\n").contains("inner.json"), "{:?}", p.output);
            assert_eq!(p.results.len(), 1);
            assert!(p.input.is_empty());
        }
        // Directly type an appeared result name + Enter opens it
        run_cmd(&mut app, "inner.json");
        assert!(app.file_prompt.is_none());
        assert_eq!(
            app.current_path,
            Some(std::fs::canonicalize(dir.join("sub").join("inner.json")).unwrap())
        );
        // Reopen: ls sub shows result path sub/inner.json with basename inner.json;
        // typing basename resolves via displayed result list and opens it.
        app.open_prompt(PromptKind::Open);
        app.file_prompt.as_mut().unwrap().cwd = dir.clone();
        run_cmd(&mut app, "ls sub");
        assert!(app
            .file_prompt
            .as_ref()
            .unwrap()
            .results
            .iter()
            .any(|r| r.path == "sub/inner.json" && r.name == "inner.json"));
        run_cmd(&mut app, "inner.json");
        assert!(app.file_prompt.is_none());
        assert_eq!(
            app.current_path,
            Some(std::fs::canonicalize(dir.join("sub").join("inner.json")).unwrap())
        );
        // Reopen: select file result with Down and open with Enter.
        app.open_prompt(PromptKind::Open);
        app.file_prompt.as_mut().unwrap().cwd = dir.clone();
        run_cmd(&mut app, "ls");
        app.handle_key(key(KeyCode::Down)); // proj.json
        assert_eq!(app.file_prompt.as_ref().unwrap().input.iter().collect::<String>(), "proj.json");
        app.handle_key(key(KeyCode::Enter));
        assert!(app.file_prompt.is_none());
        assert_eq!(app.file_format, Some(FileFormat::Json));
        assert_eq!(app.current_path, Some(std::fs::canonicalize(dir.join("proj.json")).unwrap()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn global_function_keys_and_ctrl_focus_theme_layout_help() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        // F1 new project
        app.song.title = "X".into();
        app.handle_key(fkey(1));
        assert_eq!(app.song.title, "Untitled");
        // F2 open prompt
        app.handle_key(fkey(2));
        assert_eq!(app.active_modal(), 1);
        app.handle_key(key(KeyCode::Esc));
        assert!(app.file_prompt.is_none());
        // F6 rename prompt
        app.handle_key(fkey(6));
        assert!(app.file_prompt.is_some());
        let raw = "Renamed";
        app.prompt_confirm(PromptKind::RenameProject, raw).unwrap();
        app.file_prompt = None;
        assert_eq!(app.song.title, "Renamed");
        // F3 save prompts when no path
        app.handle_key(fkey(3));
        assert_eq!(app.file_prompt.as_ref().map(|p| p.kind), Some(PromptKind::SaveAs));
        app.handle_key(key(KeyCode::Esc));
        // F7 export panel
        app.handle_key(fkey(7));
        assert!(app.show_export);
        assert_eq!(app.active_modal(), 6);
        app.handle_key(key(KeyCode::Esc));
        // F9/F10/F11/F12
        let mode = app.scope_mode;
        app.handle_key(fkey(9));
        assert_ne!(app.scope_mode, mode);
        app.handle_key(fkey(10));
        assert!(app.scope_fullscreen);
        app.handle_key(fkey(10));
        let lang_before = app.lang;
        app.handle_key(fkey(11));
        assert_ne!(app.lang, lang_before);
        app.handle_key(fkey(12));
        assert!(app.show_help);
        assert_eq!(app.active_modal(), 9);
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.show_help);
        // Ctrl+1/2/3 focus
        app.handle_key(ctrl('2'));
        assert_eq!(app.focus, Focus::Control);
        app.handle_key(ctrl('3'));
        assert_eq!(app.focus, Focus::History);
        app.handle_key(ctrl('1'));
        assert_eq!(app.focus, Focus::Pattern);
        // Ctrl+8 maximize
        app.handle_key(ctrl('8'));
        assert!(app.maximized);
        app.handle_key(ctrl('8'));
        assert!(!app.maximized);
        // Ctrl+9 theme
        let before_theme = app.theme_id;
        app.handle_key(ctrl('9'));
        assert_ne!(app.theme_id, before_theme);
        // Ctrl+F12 current-window help
        app.handle_key(KeyEvent::new(KeyCode::F(12), KeyModifiers::CONTROL));
        assert!(app.show_shortcuts);
        assert_eq!(app.active_modal(), 8);
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.show_shortcuts);
        // Ctrl+0 layout edit: arrows resize focused window, Alt+arrows swap,
        // old panel selection/move/width/height keys are removed.
        app.last_body_rect = Rect::new(0, 2, 120, 40);
        app.panel_rects = [
            Rect::new(0, 2, 78, 8),
            Rect::new(0, 10, 78, 32),
            Rect::new(78, 2, 42, 8),
            Rect::new(78, 10, 42, 14),
            Rect::new(78, 24, 42, 10),
            Rect::new(78, 34, 42, 8),
        ];
        app.handle_key(ctrl('0'));
        assert!(app.layout_edit);
        assert_eq!(app.focused_layout_panel(), 1);
        let rects_of = |app: &App| {
            let mut r = [Rect::default(); 6];
            app.layout_config.as_ref().unwrap().root.layout(app.last_body_rect, &mut r);
            r
        };
        let before = rects_of(&app);
        app.handle_key(key(KeyCode::Right));
        let after_right = rects_of(&app);
        assert!(after_right[1].width > before[1].width);
        assert!(after_right[4].width < before[4].width);
        app.handle_key(key(KeyCode::Left));
        app.handle_key(key(KeyCode::Down));
        let after_down = rects_of(&app);
        assert!(after_down[1].height > before[1].height);
        assert!(after_down[0].height < before[0].height);
        app.handle_key(key(KeyCode::Up));
        // Old shortcuts are removed: numbers/hjkl/-=/[ ] do nothing.
        let snapshot = rects_of(&app);
        for code in [
            KeyCode::Char('2'),
            KeyCode::Char('h'),
            KeyCode::Char('l'),
            KeyCode::Char('-'),
            KeyCode::Char('='),
            KeyCode::Char('['),
            KeyCode::Char(']'),
        ] {
            app.handle_key(key(code));
        }
        assert_eq!(rects_of(&app), snapshot);
        assert_eq!(app.focus, Focus::Pattern);
        // Alt+Up swaps Pattern with its vertical neighbor Scope.
        app.handle_key(KeyEvent::new(KeyCode::Up, KeyModifiers::ALT));
        let swapped = rects_of(&app);
        assert_eq!(swapped[1], before[0]);
        assert_eq!(swapped[0], before[1]);
        // Ctrl+2 switches focused window inside layout edit.
        app.handle_key(ctrl('2'));
        assert_eq!(app.focus, Focus::Control);
        assert_eq!(app.focused_layout_panel(), 4);
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.layout_edit);
        assert_eq!(app.focus, Focus::Control);
    }

    #[test]
    fn f4_close_prompt_and_f5_reset_and_f8_loop_and_esc() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.handle_key(fkey(4));
        assert!(matches!(app.close_prompt.as_ref().map(|p| p.stage), Some(CloseStage::ExitPrompt)));
        app.handle_key(key(KeyCode::Esc));
        assert!(app.close_prompt.is_none());

        app.enter_cell_note_stay(60);
        assert!(app.dirty);
        app.handle_key(fkey(4));
        assert!(matches!(app.close_prompt.as_ref().map(|p| p.stage), Some(CloseStage::SavePrompt)));
        app.handle_key(key(KeyCode::Esc));
        assert!(app.close_prompt.is_none());

        app.theme_id = 3;
        app.theme = Theme::preset(3);
        app.layout_config = Some(LayoutConfig { root: LayoutNode::Leaf(0) });
        app.handle_key(fkey(5));
        assert_eq!(app.theme_id, 0);
        assert!(app.layout_config.is_none());
        assert_eq!(app.song.title, "Untitled");
        assert_eq!(app.history.len(), 1);

        let loop_before = app.song.loop_song;
        app.handle_key(fkey(8));
        assert_ne!(app.song.loop_song, loop_before);
        app.scope_fullscreen = true;
        app.handle_key(key(KeyCode::Esc));
        assert!(!app.scope_fullscreen);
    }

    #[test]
    fn ctrl_z_and_alt_and_old_tab_focus_are_cancelled() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.enter_cell_note_stay(60);
        let pos_before = app.history_pos;
        app.handle_key(ctrl('z'));
        assert_eq!(app.history_pos, pos_before, "Ctrl+Z is cancelled");
        let alt_p = KeyEvent::new(KeyCode::Char('p'), KeyModifiers::ALT);
        let audition = app.key_audition;
        app.handle_key(alt_p);
        assert_eq!(app.key_audition, audition, "Alt+P is cancelled");
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.focus, Focus::Pattern, "Tab no longer cycles focus");
        assert!(app.pattern_search.is_some());
        app.handle_key(key(KeyCode::Esc));
        assert!(app.pattern_search.is_none());
    }

    #[test]
    fn j_and_k_swap_up_and_down_in_pattern_control_and_help() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.cursor_row = 5;
        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(app.cursor_row, 6, "j moves down");
        app.handle_key(key(KeyCode::Char('K')));
        assert_eq!(app.cursor_row, 5, "uppercase K moves up");
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.cursor_row, 6, "arrow Down stays down");
        app.handle_key(key(KeyCode::Up));
        assert_eq!(app.cursor_row, 5, "arrow Up stays up");

        app.focus = Focus::Control;
        app.control_row = 2;
        app.handle_key(key(KeyCode::Char('j')));
        assert_eq!(app.control_row, 3, "j selects next setting");
        app.handle_key(key(KeyCode::Char('k')));
        assert_eq!(app.control_row, 2, "k selects previous setting");
    }

    #[test]
    fn tab_search_is_case_insensitive_and_shows_engine_hardware_and_jianpu() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.song.patterns[0].rows[2][0].note = CellNote::Note(60);
        app.song.patterns[0].rows[2][0].inst = Some(0);
        app.song.patterns[0].rows[2][0].effect = Effect::VolumeSlide(0x03);
        app.song.patterns[0].rows[4][1].note = CellNote::Off;
        assert_eq!(
            app.pattern_search_matches("c-4"),
            app.pattern_search_matches("C-4")
        );
        assert!(app.pattern_search_matches("c-4").contains(&(2, 0)));
        assert_eq!(
            app.pattern_search_matches("off"),
            app.pattern_search_matches("OFF")
        );
        assert!(app.pattern_search_matches("off").contains(&(4, 1)));
        assert_eq!(
            app.pattern_search_matches("a03"),
            app.pattern_search_matches("A03")
        );
        assert!(app.pattern_search_matches("a03").contains(&(2, 0)));

        let fields = app.search_cell_fields(2, 0, false);
        let lookup = |label: &str| -> String {
            fields
                .iter()
                .find(|(k, _)| k == label)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        assert_eq!(lookup("通道"), "CH1");
        assert_eq!(lookup("行"), "02");
        assert_eq!(lookup("代码"), "C-401A03");
        assert_eq!(lookup("简谱"), "1");
        let inst = app.cell_preview_instrument(&app.song.patterns[0].rows[2][0], 0);
        let engine = app.song.effective_engine(0, inst.synth);
        assert_eq!(lookup("引擎"), engine.label_in(true));
        let hw = hardware_code(&inst, Some(60), engine);
        assert_eq!(lookup("硬件编码"), hw);
    }

    #[test]
    fn search_list_centering_helper_keeps_cursor_middle() {
        assert_eq!(centered_list_start(10, 50, 10), 6);
        assert_eq!(centered_list_start(0, 50, 10), 0);
        assert_eq!(centered_list_start(49, 50, 10), 40);
        assert_eq!(centered_list_start(2, 3, 10), 0);
        assert_eq!(centered_list_start(0, 0, 10), 0);
        assert_eq!(centered_list_start(3, 20, 1), 3);
    }

    #[test]
    fn tab_search_tab_auditions_selected_result_once_and_enter_jumps() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.song.patterns[0].rows[2][0].note = CellNote::Note(60);
        app.song.patterns[0].rows[2][0].inst = Some(0);
        app.song.patterns[0].rows[5][3].note = CellNote::Note(67);
        app.song.patterns[0].rows[5][3].inst = Some(0);
        app.handle_key(key(KeyCode::Tab));
        assert!(app.pattern_search.is_some());
        app.handle_key(key(KeyCode::Tab));
        assert!(app.pattern_search.is_some(), "Tab must not close search panel");
        assert!(app.message.contains("试听"), "{}", app.message);
        assert!(app.message.contains("C-401---"), "{}", app.message);
        let first_msg = app.message.clone();
        // Pressing Tab again just auditions the same selected content (no engine cycling).
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.message, first_msg);
        // Select second result and audition it.
        app.handle_key(key(KeyCode::Down));
        app.handle_key(key(KeyCode::Tab));
        assert!(app.message.contains("G-401---"), "{}", app.message);
        assert!(app.message.contains("CH4"), "{}", app.message);
        app.handle_key(key(KeyCode::Enter));
        assert!(app.pattern_search.is_none());
        assert_eq!((app.cursor_row, app.cursor_ch), (5, 3));
        assert_eq!(app.focus, Focus::Pattern);
    }

    #[test]
    fn tab_search_esc_closes_and_tab_without_match_keeps_panel() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.handle_key(key(KeyCode::Tab));
        assert!(app.pattern_search.is_some());
        app.handle_key(key(KeyCode::Tab));
        assert!(app.pattern_search.is_some());
        assert!(app.message.contains("没有选中"), "{}", app.message);
        app.handle_key(key(KeyCode::Esc));
        assert!(app.pattern_search.is_none());

        app.song.patterns[0].rows[0][0].note = CellNote::Note(60);
        app.handle_key(key(KeyCode::Tab));
        app.handle_key(key(KeyCode::Tab));
        assert!(app.message.contains("试听"));
        app.handle_key(key(KeyCode::Esc));
        assert!(app.pattern_search.is_none());
    }

    #[test]
    fn search_header_names_and_rows_align_without_field_labels_in_results() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.song.patterns[0].rows[7][4].note = CellNote::Note(60);
        app.song.patterns[0].rows[7][4].inst = Some(0);
        app.handle_key(key(KeyCode::Tab));
        for ch in "C-4".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        let rows = app.pattern_search_matches("C-4");
        assert_eq!(rows, vec![(7, 4)], "single match expected");
        let fields = app.search_cell_fields(7, 4, false);
        let labels: Vec<String> = fields.iter().map(|(l, _)| l.clone()).collect();
        let values: Vec<Vec<String>> = vec![fields.iter().map(|(_, v)| v.clone()).collect()];
        let (widths, gap) = layout_search_columns(&labels, &values);
        let header = format_search_labels(&labels, &widths, gap);
        for label in ["通道", "行", "代码", "简谱", "引擎", "硬件编码"] {
            assert!(header.contains(label), "missing header {label}: {header}");
        }
        let line = format_search_row(&values[0], &widths, gap, "▸ ");
        assert_eq!(text_display_width(&line), text_display_width(&header));
        assert!(line.starts_with("▸ "));
        assert!(!line.contains("代码"), "result rows must not repeat field labels: {line}");
        assert!(line.contains("C-4"));
        assert!(line.contains("CH5"));
        assert!(line.contains("07"));
        assert!(!line.contains("008"), "row number must match pattern zero-based display: {line}");
        let panel = app.pattern_search.as_ref().unwrap();
        assert_eq!(panel.selected, 0);
        app.handle_key(key(KeyCode::Enter));
        assert!(app.pattern_search.is_none());
        assert_eq!((app.cursor_row, app.cursor_ch), (7, 4));
        assert_eq!(app.focus, Focus::Pattern);
    }

    #[test]
    fn search_direction_keys_select_and_enter_jumps_to_channel_cell() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.song.patterns[0].rows[2][0].note = CellNote::Note(60);
        app.song.patterns[0].rows[9][5].note = CellNote::Note(62);
        app.handle_key(key(KeyCode::Tab));
        assert_eq!(app.pattern_search_matches(""), vec![(2, 0), (9, 5)]);
        app.handle_key(key(KeyCode::Down));
        assert_eq!(app.pattern_search.as_ref().unwrap().selected, 1);
        app.handle_key(key(KeyCode::Up));
        assert_eq!(app.pattern_search.as_ref().unwrap().selected, 0);
        app.handle_key(key(KeyCode::Down));
        app.handle_key(key(KeyCode::Enter));
        assert!(app.pattern_search.is_none());
        assert_eq!((app.cursor_row, app.cursor_ch), (9, 5));
        assert_eq!(app.focus, Focus::Pattern);
    }

    #[test]
    fn search_row_numbers_match_pattern_zero_based_grid() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.song.patterns[0].rows[31][2].note = CellNote::Note(60);
        app.song.patterns[0].rows[31][2].inst = Some(0);
        app.handle_key(key(KeyCode::Tab));
        for ch in "C-4".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        let fields = app.search_cell_fields(31, 2, false);
        let row_value = fields.iter().find(|(k, _)| k == "行").unwrap().1.clone();
        assert_eq!(row_value, "31");
        app.handle_key(key(KeyCode::Enter));
        assert_eq!((app.cursor_row, app.cursor_ch), (31, 2));
        assert!(app.message.contains("31"), "{}", app.message);
    }

    #[test]
    fn search_horizontal_scroll_and_slice_display_columns() {
        assert_eq!(slice_display_columns("ab中文cd", 2, 4), "中文");
        assert_eq!(text_display_width(&slice_display_columns("ab中文cd", 2, 4)), 4);
        assert_eq!(slice_display_columns("ab中文cd", 3, 5), " 文cd");
        assert_eq!(text_display_width(&slice_display_columns("ab中文cd", 3, 5)), 5);
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.open_pattern_search();
        app.search_view_width = 20;
        app.search_content_width = 80;
        assert_eq!(app.pattern_search.as_ref().unwrap().scroll_x, 0);
        app.handle_key(key(KeyCode::Right));
        assert_eq!(app.pattern_search.as_ref().unwrap().scroll_x, 4);
        app.handle_key(key(KeyCode::Right));
        assert_eq!(app.pattern_search.as_ref().unwrap().scroll_x, 8);
        app.handle_key(key(KeyCode::Left));
        assert_eq!(app.pattern_search.as_ref().unwrap().scroll_x, 4);
        app.handle_key(key(KeyCode::Char('a')));
        assert_eq!(app.pattern_search.as_ref().unwrap().scroll_x, 0);
        app.search_content_width = 10;
        app.pattern_search.as_mut().unwrap().cursor = 0;
        app.handle_key(key(KeyCode::Right));
        assert_eq!(app.pattern_search.as_ref().unwrap().cursor, 1);
        assert_eq!(app.pattern_search.as_ref().unwrap().scroll_x, 0);
    }

    #[test]
    fn pattern_search_finds_and_jumps_to_cell() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.song.patterns[0].rows[5][2].note = CellNote::Note(60);
        app.song.patterns[0].rows[8][1].note = CellNote::Off;
        app.handle_key(key(KeyCode::Tab));
        assert!(app.pattern_search.is_some());
        for ch in "OFF".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        app.handle_key(key(KeyCode::Enter));
        assert!(app.pattern_search.is_none());
        assert_eq!((app.cursor_row, app.cursor_ch), (8, 1));
    }

    #[test]
    fn footer_fixed_three_lines_contextual_hints_not_truncated() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.message = "测试行为信息".into();
        app.message_is_error = false;
        app.focus = Focus::Pattern;
        for width in [80usize, 150] {
            let lines = app.footer_lines(width);
            assert_eq!(lines.len(), 3, "footer must always be exactly 3 lines");
            let texts: Vec<String> = lines
                .iter()
                .map(|l| l.spans.iter().map(|s| s.content.to_string()).collect())
                .collect();
            assert!(texts[0].starts_with("F1 新建"), "{}", texts[0]);
            assert!(texts[0].ends_with("测试行为信息"), "{}", texts[0]);
            assert_eq!(text_display_width(&texts[0]), width);
            for t in &texts[1..] {
                assert!(text_display_width(t) <= width, "hint too wide: {t}");
            }
            let packed: String = format!("{}{}{}", texts[1], texts[2], "");
            assert!(packed.contains("1-7 简谱"));
            assert!(!packed.contains("F1 帮助"));
            // Every displayed piece is a whole hint item, never split mid-item.
            let items = app.footer_hint_items();
            for t in &texts[1..] {
                if t.is_empty() {
                    continue;
                }
                for piece in t.split(" · ") {
                    assert!(items.iter().any(|i| i == piece), "split hint piece: {piece}");
                }
            }
        }
        app.focus = Focus::Control;
        let items = app.footer_hint_items().join(" · ");
        assert!(items.contains("↑↓ 或 j/k 选择"));
        app.focus = Focus::History;
        let items = app.footer_hint_items().join(" · ");
        assert!(items.contains("Ctrl+2 聚焦歌曲与乐器"));
        app.layout_edit = true;
        let layout_items = app.footer_hint_items().join(" · ");
        assert!(layout_items.contains("减少/增加宽度"));
        assert!(layout_items.contains("与周围窗口对调"));
        assert!(layout_items.contains("切换焦点窗口"));
        assert!(!layout_items.contains("1-6"));
        assert!(!layout_items.contains("h/j/k/l"));
    }

    #[test]
    fn header_fixed_two_lines_info_and_toggle_tags_with_shortcuts() {
        let app = App::new(Song::new(), true, Lang::Zh);
        for width in [80usize, 150] {
            let lines = app.header_lines(width);
            assert_eq!(lines.len(), 2, "header must always be exactly 2 lines");
            let texts: Vec<String> = lines
                .iter()
                .map(|l| l.spans.iter().map(|s| s.content.to_string()).collect())
                .collect();
            for t in &texts {
                assert!(text_display_width(t) <= width, "header too wide: {t}");
            }
            assert!(texts[0].contains("BPM"));
            assert!(!texts[0].contains("[F8]"));
            assert!(!texts[0].contains("[F11]"));
            assert!(texts[1].contains("Space"));
            assert!(texts[1].contains("[F8]"));
            assert!(texts[1].contains("[F9]"));
            assert!(texts[1].contains("[F11]"));
        }
    }

    #[test]
    fn footer_row1_f_keys_left_and_status_right() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.message = "测试状态".into();
        let lines = app.footer_lines(150);
        let row1: String = lines[0].spans.iter().map(|s| s.content.to_string()).collect();
        let keys = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
        let mut pos = 0usize;
        for k in keys {
            let p = row1[pos..].find(&format!("{k} ")).unwrap_or_else(|| panic!("missing {k} in {row1}"));
            pos += p + k.len() + 1;
        }
        assert!(row1.contains("F12 帮助"), "{row1}");
        assert!(row1.ends_with("测试状态"), "{row1}");
        assert_eq!(text_display_width(&row1), 150);
        // Long status is truncated at the right without losing F keys on wide screens.
        let long = "状态".repeat(80);
        app.message = long;
        let lines = app.footer_lines(150);
        let row1: String = lines[0].spans.iter().map(|s| s.content.to_string()).collect();
        assert!(row1.starts_with("F1 新建"));
        assert!(row1.contains("F12 帮助"));
        assert_eq!(text_display_width(&row1), 150);
        // Narrow screen: keeps F shortcuts left and message at far right.
        app.message = "测试状态".into();
        let lines = app.footer_lines(80);
        let row1: String = lines[0].spans.iter().map(|s| s.content.to_string()).collect();
        assert!(row1.starts_with("F1 新建"));
        assert!(row1.ends_with("测试状态"));
        assert_eq!(text_display_width(&row1), 80);
    }

    #[test]
    fn pack_footer_items_never_splits_and_respects_width() {
        let items: Vec<String> = (0..8)
            .map(|i| format!("Key{i}=提示{i}"))
            .collect();
        let lines = pack_footer_hint_lines(&items, 18);
        for line in &lines {
            assert!(text_display_width(line) <= 18, "line too wide: {line}");
            if line.is_empty() {
                continue;
            }
            for piece in line.split(" · ") {
                assert!(items.iter().any(|i| i == piece));
            }
        }
    }

    #[test]
    fn history_rollback_and_branching_keeps_future_records() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.cursor_row = 0;
        app.enter_note(60);
        app.cursor_row = 1;
        app.enter_note(62);
        assert_eq!(app.history.len(), 3);
        app.undo();
        assert_eq!(app.history_pos, 1);
        app.history_selected = 0;
        app.apply_selected_history();
        assert_eq!(app.history_pos, 0);
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Empty);
        app.cursor_row = 0;
        app.enter_note(64);
        assert_eq!(app.history.len(), 4);
        assert_eq!(app.history[2].label_zh, "输入音符 C-4 · CH1 第 1 行");
        assert_eq!(app.history[3].label_zh, "输入音符 D-4 · CH1 第 2 行");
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
        app.undo();
        assert_eq!(app.song.sections[0].rows, 71);
        app.redo();
        assert_eq!(app.song.sections[0].rows, 72);
    }

    #[test]
    fn jianpu_tokens_and_scope_cycle() {
        assert_eq!(jianpu_note_token(60), "1");
        assert_eq!(jianpu_note_token(61), "#1");
        assert_eq!(jianpu_note_token(72), "1'");
        assert_eq!(jianpu_note_token(48), "1,");
        assert_eq!(jianpu_cell_token(Cell::default()), "·");
        let off = Cell { note: CellNote::Off, ..Cell::default() };
        assert_eq!(jianpu_cell_token(off), "0");
        assert_eq!(ScopeMode::Mix.next(), ScopeMode::All);
        assert_eq!(ScopeMode::All.next(), ScopeMode::Active);
        assert_eq!(ScopeMode::Active.next(), ScopeMode::Mix);
    }

    #[test]
    fn tutorial_and_help_documents_cover_migration_in_both_languages() {
        for lang in [Lang::Zh, Lang::En] {
            let pages = tutorial::pages(lang);
            assert!(pages.len() >= 13);
            assert!(pages.iter().all(|(title, lines)| !title.is_empty() && lines.lines().count() >= 8));
            assert!(!shortcuts::canceled(lang).is_empty());
        }
        assert_eq!(tutorial::page_count(Lang::Zh), tutorial::page_count(Lang::En));
        let help = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/HELP.md")).unwrap();
        assert!(help.contains("已取消"));
        assert!(help.contains("TAB"));
        assert!(help.contains("Ctrl+C"));
        assert!(wrap_text_chars("中文abc", 6) == vec!["中文ab", "c"]);
    }

    #[test]
    fn theme_presets_and_helpers_exist() {
        assert_eq!(Theme::preset_count(), 5);
        let mut bgs = Vec::new();
        for id in 0..Theme::preset_count() {
            assert!(!Theme::preset_name(id, true).is_empty());
            assert!(!Theme::preset_name(id, false).is_empty());
            let t = Theme::preset(id);
            assert_ne!(t.bg, Color::Reset);
            assert!(t.accent != t.text || id == 4);
            bgs.push(t.bg);
        }
        for i in 0..bgs.len() {
            for j in (i + 1)..bgs.len() {
                assert_ne!(bgs[i], bgs[j], "theme backgrounds should be distinct");
            }
        }
        assert_eq!(center_text("CH1", 11), "    CH1    ");
        assert_eq!(text_display_width(&truncate_display("中文测试字符串", 7)), 7);
        // Theme background is applied to the whole frame (light theme stays
        // readable even when the terminal default background is dark).
        let backend = ratatui::backend::TestBackend::new(80, 24);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.theme_id = 1;
        app.theme = Theme::preset(1);
        terminal.draw(|f| app.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        assert_eq!(buf[(0, 0)].bg, Theme::light().bg);
        assert_eq!(buf[(79, 23)].bg, Theme::light().bg);
    }

    #[test]
    fn new_project_and_close_restore_previous_project_from_stack() {
        let mut app = App::new(Song::demo(), true, Lang::Zh);
        let old_title = app.song.title.clone();
        app.handle_key(fkey(1));
        assert_eq!(app.song.title, "Untitled");
        assert_eq!(app.project_stack.len(), 1);
        app.handle_key(fkey(4));
        assert!(app.close_prompt.is_none(), "non-dirty close returns to previous project");
        assert_eq!(app.song.title, old_title);
        assert!(app.project_stack.is_empty());
    }

    #[test]
    fn shortcut_help_search_executes_scope_toggle_and_lists_cancelled() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.handle_key(KeyEvent::new(KeyCode::F(12), KeyModifiers::CONTROL));
        assert!(app.show_shortcuts);
        for ch in "F9".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        let rows = app.shortcut_help_rows();
        assert!(rows.iter().any(|(k, _)| k.starts_with("F9")));
        let mode = app.scope_mode;
        app.handle_key(key(KeyCode::Enter));
        assert!(!app.show_shortcuts);
        assert_ne!(app.scope_mode, mode, "Enter should execute selected shortcut");

        app.open_shortcuts();
        for ch in "Alt".chars() {
            app.handle_key(key(KeyCode::Char(ch)));
        }
        let rows = app.shortcut_help_rows();
        assert!(rows.iter().any(|(k, _)| k.contains("已取消")));
        app.handle_key(key(KeyCode::Esc));
    }

    #[test]
    fn note_panel_default_empty_code_confirms_without_error() {
        let mut app = App::new(Song::new(), true, Lang::Zh);
        app.focus = Focus::Pattern;
        app.handle_key(key(KeyCode::Enter));
        app.handle_key(key(KeyCode::Enter));
        assert!(app.note_panel.is_none());
        assert_eq!(app.song.patterns[0].rows[0][0].note, CellNote::Empty);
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
