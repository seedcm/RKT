//! Tracker song model, instruments, patterns and the built-in keygen demo tune.

use serde::{Deserialize, Serialize};

pub const CHANNELS: usize = 8;
pub const ROWS: usize = 64;
/// Maximum playback rows per section; rows above ROWS repeat the pattern.
pub const MAX_SECTION_ROWS: usize = 1024;
pub const MAX_ORDER: usize = 128;
pub const MAX_PATTERNS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CellNote {
    Empty,
    Note(u8), // MIDI note number, middle C (C-4) = 60
    Off,
}

impl Default for CellNote {
    fn default() -> Self {
        CellNote::Empty
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    None,
    Arpeggio(u8),  // 0x0xy
    Vibrato(u8),   // 0x4xy
    SlideUp(u8),   // 0x1xx
    SlideDown(u8), // 0x2xx
    VolumeSlide(u8), // 0xAxy
}

impl Default for Effect {
    fn default() -> Self {
        Effect::None
    }
}

impl Effect {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            Effect::None => "---",
            Effect::Arpeggio(_) => "ARP",
            Effect::Vibrato(_) => "VIB",
            Effect::SlideUp(_) => "SLD+",
            Effect::SlideDown(_) => "SLD-",
            Effect::VolumeSlide(_) => "VOL",
        }
    }

    pub fn text(&self) -> String {
        match self {
            Effect::None => "---".to_string(),
            Effect::Arpeggio(p) => format!("0{:02X}", p),
            Effect::Vibrato(p) => format!("4{:02X}", p),
            Effect::SlideUp(p) => format!("1{:02X}", p),
            Effect::SlideDown(p) => format!("2{:02X}", p),
            Effect::VolumeSlide(p) => format!("A{:02X}", p),
        }
    }

    #[allow(dead_code)]
    pub fn next_preset(&self) -> Effect {
        match self {
            Effect::None => Effect::Arpeggio(0x47),
            Effect::Arpeggio(_) => Effect::Vibrato(0x44),
            Effect::Vibrato(_) => Effect::SlideUp(0x08),
            Effect::SlideUp(_) => Effect::SlideDown(0x08),
            Effect::SlideDown(_) => Effect::VolumeSlide(0x03),
            Effect::VolumeSlide(_) => Effect::None,
        }
    }

    /// ProTracker MOD effect number and parameter.
    pub fn to_mod(&self) -> (u8, u8) {
        match self {
            Effect::None => (0, 0),
            Effect::Arpeggio(p) => (0x0, *p),
            Effect::Vibrato(p) => (0x4, *p),
            Effect::SlideUp(p) => (0x1, *p),
            Effect::SlideDown(p) => (0x2, *p),
            Effect::VolumeSlide(p) => (0xA, *p),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub note: CellNote,
    pub inst: Option<u8>, // 0-based instrument index
    pub effect: Effect,
}

impl Default for Cell {
    fn default() -> Self {
        Cell { note: CellNote::Empty, inst: None, effect: Effect::None }
    }
}

impl Cell {
    pub fn clear(&mut self) {
        *self = Cell::default();
    }

    pub fn note_text(&self) -> String {
        match self.note {
            CellNote::Empty => "...".to_string(),
            CellNote::Off => "OFF".to_string(),
            CellNote::Note(m) => note_name(m),
        }
    }

    pub fn inst_text(&self) -> String {
        match self.inst {
            Some(i) => format!("{:02}", i + 1),
            None => "--".to_string(),
        }
    }

    pub fn effect_text(&self) -> String {
        self.effect.text()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pattern {
    /// One Vec<Cell> per row; clamped to CHANNELS columns when loaded.
    pub rows: Vec<Vec<Cell>>,
    /// Optional per-row speed overrides (ticks per row, 1..=16); trailing None trimmed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub row_speeds: Vec<Option<u16>>,
}

impl Default for Pattern {
    fn default() -> Self {
        Pattern::empty()
    }
}

impl Pattern {
    pub fn empty() -> Self {
        Pattern {
            rows: vec![vec![Cell::default(); CHANNELS]; ROWS],
            row_speeds: Vec::new(),
        }
    }

    pub fn row_speed(&self, row: usize) -> Option<u16> {
        self.row_speeds
            .get(row)
            .copied()
            .flatten()
            .map(|s| s.clamp(1, 16))
    }

    pub fn set_row_speed(&mut self, row: usize, speed: Option<u16>) {
        let row = row.min(ROWS - 1);
        if speed.is_none() && row >= self.row_speeds.len() {
            return;
        }
        if row >= self.row_speeds.len() {
            self.row_speeds.resize(row + 1, None);
        }
        self.row_speeds[row] = speed.map(|s| s.clamp(1, 16));
        while matches!(self.row_speeds.last(), Some(None)) {
            self.row_speeds.pop();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynthType {
    Pulse,
    Triangle,
    Saw,
    Noise,
    Fm,
    Opl2,
    SidPulse,
    SidSaw,
    SidTriangle,
    SidNoise,
    GameBoyPulse,
    GameBoyTriangle,
    GameBoyNoise,
    NesPulse,
    NesTriangle,
    NesNoise,
    PcSpeaker,
    Sample,
}

pub const ALL_SYNTHS: [SynthType; 18] = [
    SynthType::Pulse,
    SynthType::Triangle,
    SynthType::Saw,
    SynthType::Noise,
    SynthType::Fm,
    SynthType::Opl2,
    SynthType::SidPulse,
    SynthType::SidSaw,
    SynthType::SidTriangle,
    SynthType::SidNoise,
    SynthType::GameBoyPulse,
    SynthType::GameBoyTriangle,
    SynthType::GameBoyNoise,
    SynthType::NesPulse,
    SynthType::NesTriangle,
    SynthType::NesNoise,
    SynthType::PcSpeaker,
    SynthType::Sample,
];

impl SynthType {
    #[allow(dead_code)]
    pub fn label(&self) -> &'static str {
        match self {
            SynthType::Pulse => "Pulse (PSG)",
            SynthType::Triangle => "Triangle (PSG)",
            SynthType::Saw => "Saw",
            SynthType::Noise => "Noise (LFSR)",
            SynthType::Fm => "FM 2-op",
            SynthType::Opl2 => "AdLib / OPL2 FM",
            SynthType::SidPulse => "C64 SID Pulse",
            SynthType::SidSaw => "C64 SID Saw",
            SynthType::SidTriangle => "C64 SID Triangle",
            SynthType::SidNoise => "C64 SID Noise",
            SynthType::GameBoyPulse => "Game Boy Pulse",
            SynthType::GameBoyTriangle => "Game Boy Triangle",
            SynthType::GameBoyNoise => "Game Boy Noise",
            SynthType::NesPulse => "NES Pulse",
            SynthType::NesTriangle => "NES Triangle",
            SynthType::NesNoise => "NES Noise",
            SynthType::PcSpeaker => "PC Speaker Square",
            SynthType::Sample => "Sampler / PCM",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            SynthType::Pulse => "脉冲波 (PSG)",
            SynthType::Triangle => "三角波 (PSG)",
            SynthType::Saw => "锯齿波",
            SynthType::Noise => "噪声 (LFSR)",
            SynthType::Fm => "FM 双算子",
            SynthType::Opl2 => "AdLib / OPL2 FM",
            SynthType::SidPulse => "C64 SID 脉冲",
            SynthType::SidSaw => "C64 SID 锯齿",
            SynthType::SidTriangle => "C64 SID 三角",
            SynthType::SidNoise => "C64 SID 噪声",
            SynthType::GameBoyPulse => "Game Boy 方波",
            SynthType::GameBoyTriangle => "Game Boy 三角波",
            SynthType::GameBoyNoise => "Game Boy 噪声",
            SynthType::NesPulse => "NES 方波",
            SynthType::NesTriangle => "NES 三角波",
            SynthType::NesNoise => "NES 噪声",
            SynthType::PcSpeaker => "PC Speaker 方波",
            SynthType::Sample => "采样器 / PCM",
        }
    }

    pub fn label_in(&self, zh: bool) -> &'static str {
        if zh { self.label_zh() } else { self.label() }
    }

    fn index(&self) -> usize {
        ALL_SYNTHS.iter().position(|s| s == self).unwrap_or(0)
    }

    pub fn next(&self) -> SynthType {
        ALL_SYNTHS[(self.index() + 1) % ALL_SYNTHS.len()]
    }

    pub fn prev(&self) -> SynthType {
        ALL_SYNTHS[(self.index() + ALL_SYNTHS.len() - 1) % ALL_SYNTHS.len()]
    }
}

pub fn cycle_synth_engine(current: Option<SynthType>, step: i32) -> Option<SynthType> {
    let pos = match current {
        None => 0usize,
        Some(s) => ALL_SYNTHS.iter().position(|x| *x == s).map(|i| i + 1).unwrap_or(0),
    };
    let n = ALL_SYNTHS.len() as i32 + 1;
    let next = (pos as i32 + if step >= 0 { 1 } else { -1 }).rem_euclid(n) as usize;
    if next == 0 {
        None
    } else {
        Some(ALL_SYNTHS[next - 1])
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Instrument {
    pub name: String,
    pub synth: SynthType,
    pub duty: f32,       // 0.05..0.75, pulse width / duty
    pub attack_ms: u32,  // 0..1000
    pub decay_ms: u32,   // 0..1500
    pub sustain: f32,    // 0..1
    pub release_ms: u32, // 0..1500
    pub volume: u8,      // 0..15
    pub fm_ratio: f32,   // 0.5..8
    pub fm_index: f32,   // 0..10
    #[serde(default)]
    pub fm_feedback: u8, // 0..7, FM / OPL2 feedback
    #[serde(default)]
    pub opl_wave: u8,    // 0..3, OPL2 waveform
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sample: Vec<f32>, // PCM sample data for SynthType::Sample
    #[serde(default = "default_sample_rate")]
    pub sample_rate: u32,
}

fn default_sample_rate() -> u32 {
    44_100
}

impl Instrument {
    pub fn new(name: &str, synth: SynthType) -> Self {
        Instrument {
            name: name.to_string(),
            synth,
            duty: 0.25,
            attack_ms: 2,
            decay_ms: 120,
            sustain: 0.7,
            release_ms: 100,
            volume: 12,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        }
    }

    pub fn clone_without_sample(&self) -> Self {
        Instrument {
            name: self.name.clone(),
            synth: self.synth,
            duty: self.duty,
            attack_ms: self.attack_ms,
            decay_ms: self.decay_ms,
            sustain: self.sustain,
            release_ms: self.release_ms,
            volume: self.volume,
            fm_ratio: self.fm_ratio,
            fm_index: self.fm_index,
            fm_feedback: self.fm_feedback,
            opl_wave: self.opl_wave,
            sample: Vec::new(),
            sample_rate: self.sample_rate,
        }
    }

    pub fn sample(name: &str, sample_rate: u32, sample: Vec<f32>) -> Self {
        let mut inst = Instrument::new(name, SynthType::Sample);
        inst.sample = sample;
        inst.sample_rate = sample_rate.max(1);
        inst.attack_ms = 0;
        inst.decay_ms = 0;
        inst.sustain = 1.0;
        inst.release_ms = 60;
        inst.volume = 15;
        inst
    }
}

pub fn default_instruments() -> Vec<Instrument> {
    vec![
        Instrument {
            name: "GB Pulse Lead".into(),
            synth: SynthType::GameBoyPulse,
            duty: 0.25,
            attack_ms: 2,
            decay_ms: 140,
            sustain: 0.62,
            release_ms: 110,
            volume: 12,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "NES Triangle Bass".into(),
            synth: SynthType::NesTriangle,
            duty: 0.5,
            attack_ms: 2,
            decay_ms: 180,
            sustain: 0.85,
            release_ms: 90,
            volume: 14,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "SID Pulse Arp".into(),
            synth: SynthType::SidPulse,
            duty: 0.125,
            attack_ms: 1,
            decay_ms: 90,
            sustain: 0.25,
            release_ms: 50,
            volume: 9,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "NES Noise Drums".into(),
            synth: SynthType::NesNoise,
            duty: 0.5,
            attack_ms: 0,
            decay_ms: 75,
            sustain: 0.0,
            release_ms: 40,
            volume: 11,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "OPL2 Bell".into(),
            synth: SynthType::Opl2,
            duty: 0.5,
            attack_ms: 4,
            decay_ms: 420,
            sustain: 0.22,
            release_ms: 260,
            volume: 10,
            fm_ratio: 2.0,
            fm_index: 2.4,
            fm_feedback: 2,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "SID Saw Lead".into(),
            synth: SynthType::SidSaw,
            duty: 0.5,
            attack_ms: 2,
            decay_ms: 160,
            sustain: 0.7,
            release_ms: 120,
            volume: 12,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "GB Triangle".into(),
            synth: SynthType::GameBoyTriangle,
            duty: 0.5,
            attack_ms: 2,
            decay_ms: 120,
            sustain: 0.8,
            release_ms: 80,
            volume: 12,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "PC Speaker".into(),
            synth: SynthType::PcSpeaker,
            duty: 0.5,
            attack_ms: 0,
            decay_ms: 120,
            sustain: 0.9,
            release_ms: 25,
            volume: 10,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "GB Noise".into(),
            synth: SynthType::GameBoyNoise,
            duty: 0.5,
            attack_ms: 0,
            decay_ms: 90,
            sustain: 0.0,
            release_ms: 40,
            volume: 10,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "NES Pulse".into(),
            synth: SynthType::NesPulse,
            duty: 0.5,
            attack_ms: 2,
            decay_ms: 120,
            sustain: 0.65,
            release_ms: 80,
            volume: 11,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
        Instrument {
            name: "SID Noise".into(),
            synth: SynthType::SidNoise,
            duty: 0.5,
            attack_ms: 0,
            decay_ms: 110,
            sustain: 0.0,
            release_ms: 50,
            volume: 10,
            fm_ratio: 2.0,
            fm_index: 2.0,
            fm_feedback: 0,
            opl_wave: 0,
            sample: Vec::new(),
            sample_rate: 44_100,
        },
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Section {
    pub name: String,
    pub order: usize,
    /// Optional section-wide speed override (ticks per row, 1..=16).
    #[serde(default)]
    pub speed: Option<u16>,
    /// Number of rows played for this section/order slot (1..=MAX_SECTION_ROWS).
    /// Values above ROWS loop the 64-row pattern.
    #[serde(default = "default_section_rows")]
    pub rows: u16,
}

fn default_section_rows() -> u16 {
    ROWS as u16
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Song {
    pub title: String,
    pub bpm: u16,
    pub speed: u16,
    pub loop_song: bool,
    pub instruments: Vec<Instrument>,
    pub patterns: Vec<Pattern>,
    pub order: Vec<usize>,
    #[serde(default)]
    pub sections: Vec<Section>,
    /// Global synth-engine override (None = follow each instrument's engine).
    #[serde(default)]
    pub global_engine: Option<SynthType>,
    /// Per-channel synth-engine overrides (None = follow global/instrument).
    #[serde(default)]
    pub channel_engines: [Option<SynthType>; CHANNELS],
    /// Per-channel mute / off switches (true = channel produces no audio).
    #[serde(default)]
    pub channel_muted: [bool; CHANNELS],
}

impl Song {
    pub fn new() -> Self {
        Song {
            title: "Untitled Keygen".into(),
            bpm: 132,
            speed: 6,
            loop_song: true,
            instruments: default_instruments(),
            patterns: vec![Pattern::empty()],
            order: vec![0],
            sections: Vec::new(),
            global_engine: None,
            channel_engines: [None; CHANNELS],
            channel_muted: [false; CHANNELS],
        }
    }

    pub fn demo() -> Self {
        let mut song = Song {
            title: "Neon Keygen".into(),
            bpm: 132,
            speed: 6,
            loop_song: true,
            instruments: default_instruments(),
            patterns: vec![Pattern::empty(), Pattern::empty()],
            order: vec![0, 1, 0],
            sections: vec![
                Section { name: "Intro A".into(), order: 0, speed: None, rows: ROWS as u16 },
                Section { name: "Bridge B".into(), order: 1, speed: None, rows: ROWS as u16 },
                Section { name: "Final A".into(), order: 2, speed: None, rows: ROWS as u16 },
            ],
            global_engine: None,
            channel_engines: [None; CHANNELS],
            channel_muted: [false; CHANNELS],
        };
        fill_pattern_a(&mut song.patterns[0]);
        fill_pattern_b(&mut song.patterns[1]);
        song
    }

    pub fn section_at_order(&self, order: usize) -> Option<&Section> {
        self.sections.iter().find(|s| s.order == order)
    }

    pub fn section_speed_at(&self, order: usize) -> Option<u16> {
        self.section_at_order(order)
            .and_then(|s| s.speed)
            .map(|s| s.clamp(1, 16))
    }

    pub fn section_rows_at(&self, order: usize) -> usize {
        self.section_at_order(order)
            .map(|s| s.rows as usize)
            .unwrap_or(ROWS)
            .clamp(1, MAX_SECTION_ROWS)
    }

    pub fn speed_at(&self, order_pos: usize, row: usize) -> u16 {
        let pat_idx = self.order.get(order_pos).copied().unwrap_or(0);
        let row_speed = self
            .patterns
            .get(pat_idx)
            .and_then(|p| p.row_speed(row));
        row_speed
            .or_else(|| self.section_speed_at(order_pos))
            .unwrap_or(self.speed.clamp(1, 16))
    }

    pub fn cycle_speed_override(current: Option<u16>, step: i32) -> Option<u16> {
        let pos = current.map(|s| s.clamp(1, 16) as i32).unwrap_or(0);
        let next = (pos + if step >= 0 { 1 } else { -1 }).rem_euclid(17);
        if next == 0 {
            None
        } else {
            Some(next as u16)
        }
    }

    pub fn channel_modified_vs(&self, baseline: &Song, pat_idx: usize, ch: usize) -> bool {
        if ch >= CHANNELS {
            return false;
        }
        let a = self.patterns.get(pat_idx);
        let b = baseline.patterns.get(pat_idx);
        let rows_diff = (0..ROWS).any(|r| {
            let ca = a
                .and_then(|p| p.rows.get(r))
                .and_then(|row| row.get(ch))
                .copied()
                .unwrap_or_default();
            let cb = b
                .and_then(|p| p.rows.get(r))
                .and_then(|row| row.get(ch))
                .copied()
                .unwrap_or_default();
            ca != cb
        });
        if rows_diff {
            return true;
        }
        if self.global_engine != baseline.global_engine {
            return true;
        }
        let ea = self.channel_engines.get(ch).copied().flatten();
        let eb = baseline.channel_engines.get(ch).copied().flatten();
        if ea != eb {
            return true;
        }
        self.channel_is_muted(ch) != baseline.channel_is_muted(ch)
    }

    pub fn effective_engine(&self, ch: usize, instrument_synth: SynthType) -> SynthType {
        self.channel_engines
            .get(ch)
            .copied()
            .flatten()
            .or(self.global_engine)
            .unwrap_or(instrument_synth)
    }

    pub fn apply_engine_override(&self, ch: usize, inst: &mut Instrument) {
        inst.synth = self.effective_engine(ch, inst.synth);
    }

    pub fn cycle_global_engine(&mut self, step: i32) {
        self.global_engine = cycle_synth_engine(self.global_engine, step);
    }

    pub fn cycle_channel_engine(&mut self, ch: usize, step: i32) {
        if let Some(slot) = self.channel_engines.get_mut(ch) {
            *slot = cycle_synth_engine(*slot, step);
        }
    }

    pub fn channel_is_muted(&self, ch: usize) -> bool {
        self.channel_muted.get(ch).copied().unwrap_or(false)
    }

    pub fn toggle_channel_mute(&mut self, ch: usize) {
        if let Some(slot) = self.channel_muted.get_mut(ch) {
            *slot = !*slot;
        }
    }

    pub fn slug(&self) -> String {
        let mut s = String::new();
        let mut last_dash = false;
        for c in self.title.chars() {
            if c.is_ascii_alphanumeric() {
                s.push(c.to_ascii_lowercase());
                last_dash = false;
            } else if !last_dash {
                s.push('-');
                last_dash = true;
            }
        }
        let trimmed = s.trim_matches('-').to_string();
        if trimmed.is_empty() { "keygen-song".into() } else { trimmed }
    }

    pub fn clamp(&mut self) {
        self.bpm = self.bpm.clamp(40, 300);
        self.speed = self.speed.clamp(1, 16);
        if self.instruments.is_empty() {
            self.instruments = default_instruments();
        }
        for inst in &mut self.instruments {
            if inst.sample_rate == 0 {
                inst.sample_rate = 44_100;
            }
        }
        if self.patterns.is_empty() {
            self.patterns.push(Pattern::empty());
        }
        if self.order.is_empty() {
            self.order.push(0);
        }
        if self.order.len() > MAX_ORDER {
            self.order.truncate(MAX_ORDER);
        }
        if self.sections.len() > 64 {
            self.sections.truncate(64);
        }
        let last_order = self.order.len().saturating_sub(1);
        for sec in &mut self.sections {
            sec.order = sec.order.min(last_order);
            sec.speed = sec.speed.map(|s| s.clamp(1, 16));
            sec.rows = sec.rows.clamp(1, MAX_SECTION_ROWS as u16);
            if sec.name.trim().is_empty() {
                sec.name = "Section".into();
            }
            if sec.name.chars().count() > 48 {
                sec.name = sec.name.chars().take(48).collect();
            }
        }
        self.sections.sort_by_key(|s| s.order);
        for pat in &mut self.patterns {
            if pat.rows.len() < ROWS {
                pat.rows.resize_with(ROWS, || vec![Cell::default(); CHANNELS]);
            } else if pat.rows.len() > ROWS {
                pat.rows.truncate(ROWS);
            }
            for row in &mut pat.rows {
                if row.len() < CHANNELS {
                    row.resize(CHANNELS, Cell::default());
                } else if row.len() > CHANNELS {
                    row.truncate(CHANNELS);
                }
            }
            if pat.row_speeds.len() > ROWS {
                pat.row_speeds.truncate(ROWS);
            }
            for sp in &mut pat.row_speeds {
                *sp = sp.map(|s| s.clamp(1, 16));
            }
            while matches!(pat.row_speeds.last(), Some(None)) {
                pat.row_speeds.pop();
            }
        }
        let max_pat = self.patterns.len();
        for slot in &mut self.order {
            if *slot >= max_pat {
                *slot = 0;
            }
        }
    }

    #[allow(dead_code)]
    pub fn add_pattern(&mut self) -> Option<usize> {
        if self.patterns.len() >= MAX_PATTERNS || self.order.len() >= MAX_ORDER {
            return None;
        }
        let idx = self.patterns.len();
        self.patterns.push(Pattern::empty());
        self.order.push(idx);
        Some(idx)
    }

    #[allow(dead_code)]
    pub fn duplicate_current_pattern(&mut self, pattern_idx: usize) -> Option<usize> {
        if self.patterns.len() >= MAX_PATTERNS || self.order.len() >= MAX_ORDER {
            return None;
        }
        let clone = self.patterns.get(pattern_idx)?.clone();
        let idx = self.patterns.len();
        self.patterns.push(clone);
        self.order.push(idx);
        Some(idx)
    }
}

impl Default for Song {
    fn default() -> Self {
        Song::new()
    }
}

pub fn parse_note(input: &str) -> Option<u8> {
    let mut chars = input.trim().chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let mut semi: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut rest: String = chars.collect();
    if rest.starts_with('#') {
        semi += 1;
        rest.remove(0);
    }
    let rest = rest.trim_start_matches('-').trim();
    let octave: i32 = rest.parse().ok()?;
    let midi = 12 * (octave + 1) + semi;
    if (0..=127).contains(&midi) { Some(midi as u8) } else { None }
}

pub fn note_name(midi: u8) -> String {
    let octave = (midi as i32 / 12) - 1;
    let idx = (midi as usize) % 12;
    match idx {
        0 => format!("C-{octave}"),
        1 => format!("C#{octave}"),
        2 => format!("D-{octave}"),
        3 => format!("D#{octave}"),
        4 => format!("E-{octave}"),
        5 => format!("F-{octave}"),
        6 => format!("F#{octave}"),
        7 => format!("G-{octave}"),
        8 => format!("G#{octave}"),
        9 => format!("A-{octave}"),
        10 => format!("A#{octave}"),
        _ => format!("B-{octave}"),
    }
}

fn put(pat: &mut Pattern, row: usize, ch: usize, note: &str, inst: usize, effect: Effect) {
    let cell = &mut pat.rows[row][ch];
    cell.note = if note == "OFF" {
        CellNote::Off
    } else {
        parse_note(note).map(CellNote::Note).unwrap_or(CellNote::Empty)
    };
    cell.inst = if matches!(cell.note, CellNote::Note(_)) { Some(inst as u8) } else { None };
    cell.effect = effect;
}

fn put_effect(pat: &mut Pattern, row: usize, ch: usize, effect: Effect) {
    pat.rows[row][ch].effect = effect;
}

fn put_midi(pat: &mut Pattern, row: usize, ch: usize, midi: u8, inst: usize) {
    let cell = &mut pat.rows[row][ch];
    cell.note = CellNote::Note(midi);
    cell.inst = Some(inst as u8);
    cell.effect = Effect::None;
}

fn fill_bars(pat: &mut Pattern, bars: &[(&str, [&str; 3])]) {
    for (b, (root, tones)) in bars.iter().enumerate() {
        let base = b * 16;
        // Bass: root on the downbeat and the "and" of beat 2.
        put(pat, base, 1, root, 1, Effect::None);
        put(pat, base + 8, 1, root, 1, Effect::None);
        // Arpeggio: one note per row, cycling the chord tones.
        for r in 0..16 {
            put(pat, base + r, 2, tones[r % 3], 2, Effect::None);
        }
    }
}

fn fill_drums(pat: &mut Pattern, busy: bool) {
    for r in 0..ROWS {
        if r % 16 == 0 || r % 16 == 8 {
            put(pat, r, 3, "C4", 3, Effect::None); // kick-ish low noise
        } else if r % 16 == 4 || r % 16 == 12 {
            put(pat, r, 3, "C5", 3, Effect::None); // snare-ish
        } else if r % 2 == 0 && (busy || r % 4 == 2) {
            put(pat, r, 3, "C7", 3, Effect::None); // hi-hat tick
        }
    }
}

fn fill_extra_channels(pat: &mut Pattern, bars: &[(&str, [&str; 3])], busy: bool) {
    for (b, (root, tones)) in bars.iter().enumerate() {
        let base = b * 16;
        let r = parse_note(root).unwrap_or(45);
        let t: Vec<u8> = tones.iter().filter_map(|n| parse_note(n)).collect();
        // CH5: OPL2 Bell chord arpeggio, one octave above the arp.
        if t.len() == 3 {
            for (k, row_off) in [0usize, 4, 8, 12].iter().enumerate() {
                put_midi(pat, base + row_off, 4, t[k % 3].saturating_add(12), 4);
            }
        }
        // CH6: C64 SID saw harmony pad.
        if let Some(cell) = pat.rows[base].get_mut(5) {
            cell.note = CellNote::Note(r.saturating_add(12));
            cell.inst = Some(5);
            cell.effect = Effect::Vibrato(0x45);
        }
        if busy {
            put_midi(pat, base + 8, 5, r.saturating_add(24), 5);
        }
        // CH7: PC Speaker beeper accents.
        if t.len() == 3 {
            put_midi(pat, base + 2, 6, t[2].saturating_add(12), 7);
            put_midi(pat, base + 10, 6, t[1].saturating_add(12), 7);
        }
        // CH8: Game Boy noise off-beat hats.
        let steps: &[usize] = if busy { &[1, 3, 5, 7, 9, 11, 13, 15] } else { &[2, 6, 10, 14] };
        for off in steps {
            put(pat, base + off, 7, "C7", 8, Effect::None);
        }
    }
}

fn fill_pattern_a(pat: &mut Pattern) {
    let bars = [
        ("A2", ["A4", "C5", "E5"]),
        ("F2", ["F4", "A4", "C5"]),
        ("C3", ["C5", "E5", "G5"]),
        ("G2", ["G4", "B4", "D5"]),
    ];
    fill_bars(pat, &bars);
    fill_extra_channels(pat, &bars, false);
    fill_drums(pat, false);
    let lead: &[(usize, &str, Effect)] = &[
        (0, "A4", Effect::None),
        (4, "C5", Effect::None),
        (6, "E5", Effect::None),
        (8, "D5", Effect::Vibrato(0x45)),
        (12, "C5", Effect::None),
        (14, "B4", Effect::None),
        (16, "A4", Effect::None),
        (20, "C5", Effect::None),
        (22, "F5", Effect::None),
        (24, "E5", Effect::Vibrato(0x45)),
        (28, "C5", Effect::None),
        (30, "A4", Effect::None),
        (32, "G4", Effect::None),
        (36, "C5", Effect::None),
        (38, "E5", Effect::None),
        (40, "D5", Effect::None),
        (44, "E5", Effect::None),
        (46, "G5", Effect::Vibrato(0x44)),
        (48, "D5", Effect::None),
        (52, "G5", Effect::None),
        (54, "F5", Effect::None),
        (56, "E5", Effect::None),
        (60, "D5", Effect::None),
        (62, "B4", Effect::None),
    ];
    for (row, note, eff) in lead {
        put(pat, *row, 0, note, 0, *eff);
    }
}

fn fill_pattern_b(pat: &mut Pattern) {
    let bars = [
        ("A2", ["A4", "C5", "E5"]),
        ("F2", ["F4", "A4", "C5"]),
        ("G2", ["G4", "B4", "D5"]),
        ("E2", ["E4", "G#4", "B4"]),
    ];
    fill_bars(pat, &bars);
    fill_extra_channels(pat, &bars, true);
    fill_drums(pat, true);
    let lead: &[(usize, &str, Effect)] = &[
        (0, "E5", Effect::None),
        (2, "A5", Effect::None),
        (4, "G5", Effect::None),
        (6, "E5", Effect::None),
        (8, "D5", Effect::None),
        (12, "C5", Effect::None),
        (14, "D5", Effect::None),
        (16, "C5", Effect::None),
        (20, "F5", Effect::None),
        (22, "A5", Effect::None),
        (24, "G5", Effect::Vibrato(0x45)),
        (28, "F5", Effect::None),
        (30, "E5", Effect::None),
        (32, "D5", Effect::None),
        (36, "G5", Effect::None),
        (38, "B5", Effect::None),
        (40, "A5", Effect::None),
        (44, "G5", Effect::None),
        (46, "D5", Effect::None),
    ];
    for (row, note, eff) in lead {
        put(pat, *row, 0, note, 0, *eff);
    }
    // Last bar: FM bell showcase with a fast arpeggio-like run.
    let bell: &[(usize, &str, Effect)] = &[
        (48, "E5", Effect::None),
        (50, "G#5", Effect::None),
        (52, "B5", Effect::None),
        (54, "A5", Effect::None),
        (56, "G#5", Effect::None),
        (58, "E5", Effect::Arpeggio(0x47)),
        (60, "B5", Effect::None),
        (62, "E5", Effect::Vibrato(0x44)),
    ];
    for (row, note, eff) in bell {
        put(pat, *row, 0, note, 4, *eff);
    }
    put_effect(pat, 32, 2, Effect::Arpeggio(0x37));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names_roundtrip() {
        assert_eq!(parse_note("A4"), Some(69));
        assert_eq!(parse_note("C-4"), Some(60));
        assert_eq!(parse_note("C#4"), Some(61));
        assert_eq!(note_name(60), "C-4");
        assert_eq!(note_name(61), "C#4");
        assert_eq!(note_name(69), "A-4");
        assert_eq!(parse_note(&note_name(69)), Some(69));
    }

    #[test]
    fn engine_override_precedence_and_cycles() {
        let mut song = Song::new();
        assert_eq!(song.effective_engine(0, SynthType::Triangle), SynthType::Triangle);
        song.global_engine = Some(SynthType::Opl2);
        assert_eq!(song.effective_engine(1, SynthType::Triangle), SynthType::Opl2);
        song.channel_engines[2] = Some(SynthType::SidPulse);
        assert_eq!(song.effective_engine(2, SynthType::Triangle), SynthType::SidPulse);
        assert_eq!(song.effective_engine(1, SynthType::Triangle), SynthType::Opl2);
        song.channel_engines[2] = Some(ALL_SYNTHS[ALL_SYNTHS.len() - 1]);
        song.cycle_channel_engine(2, 1);
        assert_eq!(song.channel_engines[2], None);
        song.cycle_channel_engine(2, 1);
        assert_eq!(song.channel_engines[2], Some(ALL_SYNTHS[0]));
        song.global_engine = Some(ALL_SYNTHS[ALL_SYNTHS.len() - 1]);
        song.cycle_global_engine(1);
        assert_eq!(song.global_engine, None);
        song.cycle_global_engine(1);
        assert_eq!(song.global_engine, Some(ALL_SYNTHS[0]));
    }

    #[test]
    fn channel_mute_toggle() {
        let mut song = Song::new();
        assert!(!song.channel_is_muted(3));
        song.toggle_channel_mute(3);
        assert!(song.channel_is_muted(3));
        assert!(!song.channel_is_muted(2));
        song.toggle_channel_mute(3);
        assert!(!song.channel_is_muted(3));
    }

    #[test]
    fn legacy_section_json_defaults_rows_and_large_rows_roundtrip() {
        let legacy: Section = serde_json::from_str(r#"{"name":"A","order":0,"speed":null}"#).unwrap();
        assert_eq!(legacy.rows, ROWS as u16);
        let section = Section {
            name: "Big".into(),
            order: 0,
            speed: None,
            rows: 900,
        };
        let text = serde_json::to_string(&section).unwrap();
        let back: Section = serde_json::from_str(&text).unwrap();
        assert_eq!(back.rows, 900);
    }

    #[test]
    fn section_rows_default_clamp_and_lookup() {
        let mut song = Song::new();
        assert_eq!(song.section_rows_at(0), ROWS);
        song.sections.push(Section {
            name: "A".into(),
            order: 0,
            speed: None,
            rows: 8,
        });
        assert_eq!(song.section_rows_at(0), 8);
        song.sections[0].rows = 128;
        assert_eq!(song.section_rows_at(0), 128);
        song.sections[0].rows = 0;
        song.clamp();
        assert_eq!(song.sections[0].rows, 1);
        song.sections[0].rows = 2000;
        song.clamp();
        assert_eq!(song.sections[0].rows, MAX_SECTION_ROWS as u16);
    }

    #[test]
    fn speed_override_priority_and_cycles() {
        let mut song = Song::new();
        song.speed = 6;
        assert_eq!(song.speed_at(0, 0), 6);
        song.sections.push(Section {
            name: "A".into(),
            order: 0,
            speed: Some(4),
            rows: ROWS as u16,
        });
        assert_eq!(song.speed_at(0, 0), 4);
        song.patterns[0].set_row_speed(2, Some(2));
        assert_eq!(song.speed_at(0, 2), 2);
        assert_eq!(song.speed_at(0, 1), 4);
        song.patterns[0].set_row_speed(2, None);
        assert_eq!(song.speed_at(0, 2), 4);
        assert_eq!(Song::cycle_speed_override(None, 1), Some(1));
        assert_eq!(Song::cycle_speed_override(Some(16), 1), None);
        assert_eq!(Song::cycle_speed_override(None, -1), Some(16));
    }

    #[test]
    fn channel_modified_vs_baseline() {
        let base = Song::new();
        let mut song = Song::new();
        assert!(!song.channel_modified_vs(&base, 0, 2));
        song.patterns[0].rows[0][2].note = CellNote::Note(60);
        assert!(song.channel_modified_vs(&base, 0, 2));
        assert!(!song.channel_modified_vs(&base, 0, 1));
        song.patterns[0].rows[0][2].clear();
        assert!(!song.channel_modified_vs(&base, 0, 2));
        song.channel_engines[3] = Some(SynthType::Pulse);
        assert!(song.channel_modified_vs(&base, 0, 3));
        assert!(!song.channel_modified_vs(&base, 0, 4));
        song.toggle_channel_mute(4);
        assert!(song.channel_modified_vs(&base, 0, 4));
        song.global_engine = Some(SynthType::Opl2);
        assert!(song.channel_modified_vs(&base, 0, 0));
    }

    #[test]
    fn demo_is_valid() {
        let song = Song::demo();
        assert!(song.patterns.len() >= 2);
        assert_eq!(song.order.len(), 3);
        assert!(song.instruments.len() >= 5);
        assert_eq!(song.slug(), "neon-keygen");
        for pat in &song.patterns {
            assert_eq!(pat.rows.len(), ROWS);
        }
    }

    #[test]
    fn legacy_4_channel_patterns_are_padded_to_8() {
        let mut old = Pattern::empty();
        old.rows.truncate(10);
        for row in &mut old.rows {
            row.truncate(4);
        }
        let mut song = Song::new();
        song.patterns.clear();
        song.patterns.push(old);
        song.order = vec![0];
        song.clamp();
        assert_eq!(song.patterns[0].rows.len(), ROWS);
        assert!(song.patterns[0].rows.iter().all(|r| r.len() == CHANNELS));
        assert_eq!(CHANNELS, 8);
    }
}