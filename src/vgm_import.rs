//! General VGM 1.50+ importer for chip register streams.
//!
//! Converts external VGM register writes (SN76489, AY8910, YM3812/OPL2,
//! Game Boy DMG and NES APU) into an editable RKT Song using the existing
//! tracker model and built-in synth engines. Timing is quantized to a fixed
//! 120 BPM / 4 ticks-per-row grid; up to 8 hardware voices map to the 8
//! tracker channels. This is an approximate adaptation for editing/remixing,
//! not a cycle-accurate VGM player. RKT-exported VGM files with embedded
//! project data are handled by the more exact embedded-project path before
//! this module is consulted.

use crate::song::{
    CellNote, Effect, Instrument, Pattern, Song, SynthType, CHANNELS, MAX_PATTERNS, ROWS,
};
use std::collections::HashMap;

const TARGET_BPM: u16 = 120;
const TARGET_SPEED: u16 = 4;
/// 44100 * 2.5 / 120 * 4 = 3675 samples per row.
const ROW_SAMPLES: f64 = 44_100.0 * 2.5 / 120.0 * 4.0;
const MAX_IMPORT_ROWS: usize = MAX_PATTERNS * ROWS;

const SN_DEFAULT_CLOCK: f64 = 3_579_545.0;
const AY_DEFAULT_CLOCK: f64 = 1_789_773.0;
const OPL_DEFAULT_CLOCK: f64 = 3_579_545.0;
const GB_DEFAULT_CLOCK: f64 = 4_194_304.0;
const NES_DEFAULT_CLOCK: f64 = 1_789_772.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum VoiceKind {
    SnTone(u8),
    SnNoise,
    AyTone(u8),
    Opl(u8),
    GbPulse(u8),
    GbWave,
    GbNoise,
    NesPulse(u8),
    NesTriangle,
    NesNoise,
}

impl VoiceKind {
    fn synth(self) -> SynthType {
        match self {
            VoiceKind::SnTone(_) | VoiceKind::AyTone(_) => SynthType::Pulse,
            VoiceKind::SnNoise => SynthType::Noise,
            VoiceKind::Opl(_) => SynthType::Opl2,
            VoiceKind::GbPulse(_) => SynthType::GameBoyPulse,
            VoiceKind::GbWave => SynthType::GameBoyTriangle,
            VoiceKind::GbNoise => SynthType::GameBoyNoise,
            VoiceKind::NesPulse(_) => SynthType::NesPulse,
            VoiceKind::NesTriangle => SynthType::NesTriangle,
            VoiceKind::NesNoise => SynthType::NesNoise,
        }
    }
}

struct Emitter {
    patterns: Vec<Pattern>,
    instruments: Vec<Instrument>,
    channels: HashMap<VoiceKind, usize>,
    active: HashMap<VoiceKind, (u8, usize)>,
    next_channel: usize,
    notes: usize,
    max_row: usize,
}

impl Emitter {
    fn new() -> Self {
        Emitter {
            patterns: Vec::new(),
            instruments: Vec::new(),
            channels: HashMap::new(),
            active: HashMap::new(),
            next_channel: 0,
            notes: 0,
            max_row: 0,
        }
    }

    fn row_for(&self, sample: f64) -> usize {
        if !sample.is_finite() || sample <= 0.0 {
            return 0;
        }
        ((sample / ROW_SAMPLES).floor() as usize).min(MAX_IMPORT_ROWS - 1)
    }

    fn instrument_for(&mut self, kind: VoiceKind) -> u8 {
        let synth = kind.synth();
        if let Some(pos) = self.instruments.iter().position(|i| i.synth == synth) {
            return pos as u8;
        }
        let name = match synth {
            SynthType::Pulse => "VGM Pulse",
            SynthType::Noise => "VGM Noise",
            SynthType::Opl2 => "VGM OPL2 / YM3812",
            SynthType::GameBoyPulse => "VGM GB Pulse",
            SynthType::GameBoyTriangle => "VGM GB Wave",
            SynthType::GameBoyNoise => "VGM GB Noise",
            SynthType::NesPulse => "VGM NES Pulse",
            SynthType::NesTriangle => "VGM NES Triangle",
            SynthType::NesNoise => "VGM NES Noise",
            _ => "VGM Synth",
        };
        let mut inst = Instrument::new(name, synth);
        inst.duty = 0.5;
        inst.attack_ms = 1;
        inst.decay_ms = 80;
        inst.sustain = 0.85;
        inst.release_ms = 40;
        inst.volume = 12;
        self.instruments.push(inst);
        (self.instruments.len() - 1) as u8
    }

    fn channel_for(&mut self, kind: VoiceKind) -> Option<usize> {
        if let Some(&ch) = self.channels.get(&kind) {
            return Some(ch);
        }
        if self.next_channel >= CHANNELS {
            return None;
        }
        let ch = self.next_channel;
        self.next_channel += 1;
        self.channels.insert(kind, ch);
        Some(ch)
    }

    fn cell_mut(&mut self, row: usize, ch: usize) -> Option<&mut crate::song::Cell> {
        if row >= MAX_IMPORT_ROWS || ch >= CHANNELS {
            return None;
        }
        let pat_idx = row / ROWS;
        let pat_row = row % ROWS;
        while self.patterns.len() <= pat_idx && self.patterns.len() < MAX_PATTERNS {
            self.patterns.push(Pattern::empty());
        }
        self.patterns
            .get_mut(pat_idx)
            .and_then(|p| p.rows.get_mut(pat_row))
            .and_then(|r| r.get_mut(ch))
    }

    fn trigger(&mut self, kind: VoiceKind, midi: u8, sample: f64) {
        let row = self.row_for(sample);
        let Some(ch) = self.channel_for(kind) else {
            return;
        };
        let inst = self.instrument_for(kind);
        if let Some(cell) = self.cell_mut(row, ch) {
            cell.note = CellNote::Note(midi);
            cell.inst = Some(inst);
            cell.effect = Effect::None;
            self.notes += 1;
            self.max_row = self.max_row.max(row);
            self.active.insert(kind, (midi, row));
        }
    }

    fn update_pitch(&mut self, kind: VoiceKind, midi: u8, sample: f64) {
        match self.active.get(&kind).copied() {
            Some((cur, _)) if cur == midi => {}
            Some(_) => self.trigger(kind, midi, sample),
            None => self.trigger(kind, midi, sample),
        }
    }

    fn note_off(&mut self, kind: VoiceKind, sample: f64) {
        let Some((_, start_row)) = self.active.remove(&kind) else {
            return;
        };
        let Some(&ch) = self.channels.get(&kind) else {
            return;
        };
        let mut row = self.row_for(sample).max(start_row + 1);
        if row >= MAX_IMPORT_ROWS {
            return;
        }
        if let Some(cell) = self.cell_mut(row, ch) {
            if matches!(cell.note, CellNote::Note(_)) {
                row += 1;
            } else {
                cell.note = CellNote::Off;
                cell.inst = None;
                cell.effect = Effect::None;
                self.max_row = self.max_row.max(row);
                return;
            }
        }
        if row < MAX_IMPORT_ROWS {
            if let Some(cell) = self.cell_mut(row, ch) {
                cell.note = CellNote::Off;
                cell.inst = None;
                cell.effect = Effect::None;
                self.max_row = self.max_row.max(row);
            }
        }
    }

    fn finish(mut self, title: &str) -> Option<Song> {
        if self.notes == 0 || self.instruments.is_empty() {
            return None;
        }
        let needed = ((self.max_row + 1 + ROWS - 1) / ROWS).max(1).min(MAX_PATTERNS);
        while self.patterns.len() < needed {
            self.patterns.push(Pattern::empty());
        }
        self.patterns.truncate(needed);
        let mut song = Song::new();
        song.title = title.to_string();
        song.bpm = TARGET_BPM;
        song.speed = TARGET_SPEED;
        song.loop_song = false;
        song.instruments = self.instruments;
        song.patterns = self.patterns;
        song.order = (0..song.patterns.len()).take(128).collect();
        song.sections = Vec::new();
        song.global_engine = None;
        song.channel_engines = [None; CHANNELS];
        song.channel_muted = [false; CHANNELS];
        Some(song)
    }
}

fn freq_to_midi(freq: f64) -> Option<u8> {
    if !freq.is_finite() || freq < 8.0 {
        return None;
    }
    let midi = 69.0 + 12.0 * (freq / 440.0).log2();
    if (0.0..=127.0).contains(&midi) {
        Some(midi.round() as u8)
    } else {
        None
    }
}

fn sn_noise_midi(ctrl: u8) -> u8 {
    match ctrl & 0x03 {
        0 => 72,
        1 => 64,
        2 => 56,
        _ => 48,
    }
}

fn gb_noise_midi(clock: f64, poly: u8) -> u8 {
    let r = (poly & 0x07) as f64;
    let divisor = if r == 0.0 { 0.5 } else { r };
    let shift = ((poly >> 4) & 0x0f) as i32;
    let freq = clock / divisor / 2f64.powi(shift + 1);
    freq_to_midi(freq).unwrap_or(60)
}

fn nes_noise_midi(clock: f64, period_index: u8) -> u8 {
    const PERIODS: [u16; 16] = [
        4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
    ];
    let cycles = PERIODS[(period_index & 0x0f) as usize] as f64;
    let freq = clock / (cycles * 2.0);
    freq_to_midi(freq).unwrap_or(60)
}

// ---------------------------------------------------------------- SN76489

#[derive(Default)]
struct SnState {
    latch: u8,
    period: [u16; 3],
    noise: u8,
    vol: [u8; 4],
}

impl SnState {
    fn write(&mut self, byte: u8, clock: f64, sample: f64, em: &mut Emitter) {
        if byte & 0x80 != 0 {
            self.latch = byte;
            let ch = ((byte >> 5) & 0x03) as usize;
            if byte & 0x10 != 0 {
                self.vol[ch] = byte & 0x0f;
                self.refresh(ch, clock, sample, em);
            } else if ch < 3 {
                self.period[ch] = (self.period[ch] & 0x3f0) | (byte & 0x0f) as u16;
            } else {
                self.noise = byte & 0x07;
                self.refresh(3, clock, sample, em);
            }
        } else {
            let ch = ((self.latch >> 5) & 0x03) as usize;
            if self.latch & 0x10 != 0 {
                self.vol[ch] = byte & 0x0f;
                self.refresh(ch, clock, sample, em);
            } else if ch < 3 {
                self.period[ch] = (self.period[ch] & 0x0f) | (((byte & 0x3f) as u16) << 4);
                self.refresh(ch, clock, sample, em);
            } else {
                self.noise = byte & 0x07;
                self.refresh(3, clock, sample, em);
            }
        }
    }

    fn refresh(&mut self, ch: usize, clock: f64, sample: f64, em: &mut Emitter) {
        if ch < 3 {
            let kind = VoiceKind::SnTone(ch as u8);
            let period = self.period[ch];
            let audible = self.vol[ch] < 15 && period > 0;
            if audible {
                let freq = clock / (32.0 * period as f64);
                if let Some(midi) = freq_to_midi(freq) {
                    em.update_pitch(kind, midi, sample);
                } else {
                    em.note_off(kind, sample);
                }
            } else {
                em.note_off(kind, sample);
            }
        } else {
            let kind = VoiceKind::SnNoise;
            let audible = self.vol[3] < 15;
            if audible {
                em.update_pitch(kind, sn_noise_midi(self.noise), sample);
            } else {
                em.note_off(kind, sample);
            }
        }
    }
}

// ------------------------------------------------------------------ AY8910

#[derive(Default)]
struct AyState {
    regs: [u8; 16],
}

impl AyState {
    fn write(&mut self, reg: u8, val: u8, clock: f64, sample: f64, em: &mut Emitter) {
        if reg >= 16 {
            return;
        }
        self.regs[reg as usize] = val;
        match reg {
            0..=5 if reg % 2 == 1 => self.refresh((reg / 2) as usize, clock, sample, em),
            7 => {
                for ch in 0..3 {
                    self.refresh(ch as usize, clock, sample, em);
                }
            }
            8..=10 => self.refresh((reg - 8) as usize, clock, sample, em),
            _ => {}
        }
    }

    fn refresh(&self, ch: usize, clock: f64, sample: f64, em: &mut Emitter) {
        if ch >= 3 {
            return;
        }
        let kind = VoiceKind::AyTone(ch as u8);
        let period = ((self.regs[ch * 2 + 1] as u16 & 0x0f) << 8) | self.regs[ch * 2] as u16;
        let vol = self.regs[8 + ch] & 0x0f;
        let tone_enabled = self.regs[7] & (1 << ch) == 0;
        let audible = tone_enabled && vol > 0 && period > 0;
        if audible {
            let freq = clock / (16.0 * period as f64);
            if let Some(midi) = freq_to_midi(freq) {
                em.update_pitch(kind, midi, sample);
            } else {
                em.note_off(kind, sample);
            }
        } else {
            em.note_off(kind, sample);
        }
    }
}

// ------------------------------------------------------------------- YM3812

#[derive(Default)]
struct OplState {
    fnum_low: [u8; 9],
    key_on: [bool; 9],
}

impl OplState {
    fn write(&mut self, reg: u8, val: u8, clock: f64, sample: f64, em: &mut Emitter) {
        match reg {
            0xA0..=0xA8 => {
                self.fnum_low[(reg - 0xA0) as usize] = val;
            }
            0xB0..=0xB8 => {
                let ch = (reg - 0xB0) as usize;
                let fnum = self.fnum_low[ch] as u16 | (((val & 0x03) as u16) << 8);
                let block = ((val >> 2) & 0x07) as i32;
                let key = val & 0x20 != 0;
                let kind = VoiceKind::Opl(ch as u8);
                let was_key = self.key_on[ch];
                self.key_on[ch] = key;
                if key && fnum > 0 {
                    let denom = 72.0 * 2f64.powi(20 - block);
                    let freq = fnum as f64 * clock / denom;
                    if let Some(midi) = freq_to_midi(freq) {
                        if !was_key {
                            em.trigger(kind, midi, sample);
                        } else {
                            em.update_pitch(kind, midi, sample);
                        }
                    }
                } else if !key {
                    em.note_off(kind, sample);
                }
            }
            _ => {}
        }
    }
}

// ------------------------------------------------------------- Game Boy DMG

#[derive(Default)]
struct GbState {
    pulse_vol: [u8; 2],
    pulse_period: [u16; 2],
    wave_enable: bool,
    wave_vol: u8,
    wave_period: u16,
    noise_vol: u8,
    noise_poly: u8,
}

impl GbState {
    fn write(&mut self, reg: u8, val: u8, clock: f64, sample: f64, em: &mut Emitter) {
        match reg {
            0x02 => {
                self.pulse_vol[0] = (val >> 4) & 0x0f;
                if self.pulse_vol[0] == 0 {
                    em.note_off(VoiceKind::GbPulse(0), sample);
                }
            }
            0x03 => {
                self.pulse_period[0] = (self.pulse_period[0] & 0x700) | val as u16;
            }
            0x04 => {
                self.pulse_period[0] = (self.pulse_period[0] & 0xff) | (((val & 0x07) as u16) << 8);
                if val & 0x80 != 0 {
                    self.trigger_pulse(0, clock, sample, em);
                }
            }
            0x07 => {
                self.pulse_vol[1] = (val >> 4) & 0x0f;
                if self.pulse_vol[1] == 0 {
                    em.note_off(VoiceKind::GbPulse(1), sample);
                }
            }
            0x08 => {
                self.pulse_period[1] = (self.pulse_period[1] & 0x700) | val as u16;
            }
            0x09 => {
                self.pulse_period[1] = (self.pulse_period[1] & 0xff) | (((val & 0x07) as u16) << 8);
                if val & 0x80 != 0 {
                    self.trigger_pulse(1, clock, sample, em);
                }
            }
            0x0A => {
                self.wave_enable = val & 0x80 != 0;
                if !self.wave_enable {
                    em.note_off(VoiceKind::GbWave, sample);
                }
            }
            0x0C => {
                self.wave_vol = (val >> 5) & 0x03;
                if self.wave_vol == 0 {
                    em.note_off(VoiceKind::GbWave, sample);
                }
            }
            0x0D => {
                self.wave_period = (self.wave_period & 0x700) | val as u16;
            }
            0x0E => {
                self.wave_period = (self.wave_period & 0xff) | (((val & 0x07) as u16) << 8);
                if val & 0x80 != 0 {
                    if self.wave_enable && self.wave_vol != 0 {
                        let period = self.wave_period;
                        let freq = if period < 2048 {
                            Some(clock / (64.0 * (2048 - period) as f64))
                        } else {
                            None
                        };
                        if let Some(midi) = freq.and_then(freq_to_midi) {
                            em.trigger(VoiceKind::GbWave, midi, sample);
                        } else {
                            em.note_off(VoiceKind::GbWave, sample);
                        }
                    } else {
                        em.note_off(VoiceKind::GbWave, sample);
                    }
                }
            }
            0x11 => {
                self.noise_vol = (val >> 4) & 0x0f;
                if self.noise_vol == 0 {
                    em.note_off(VoiceKind::GbNoise, sample);
                }
            }
            0x12 => {
                self.noise_poly = val;
            }
            0x13 => {
                if val & 0x80 != 0 && self.noise_vol > 0 {
                    em.trigger(VoiceKind::GbNoise, gb_noise_midi(clock, self.noise_poly), sample);
                } else if self.noise_vol == 0 {
                    em.note_off(VoiceKind::GbNoise, sample);
                }
            }
            0x16 => {
                if val & 0x80 == 0 {
                    for kind in [
                        VoiceKind::GbPulse(0),
                        VoiceKind::GbPulse(1),
                        VoiceKind::GbWave,
                        VoiceKind::GbNoise,
                    ] {
                        em.note_off(kind, sample);
                    }
                }
            }
            _ => {}
        }
    }

    fn trigger_pulse(&mut self, ch: usize, clock: f64, sample: f64, em: &mut Emitter) {
        let kind = VoiceKind::GbPulse(ch as u8);
        let period = self.pulse_period[ch];
        if self.pulse_vol[ch] == 0 || period >= 2048 {
            em.note_off(kind, sample);
            return;
        }
        let freq = clock / (32.0 * (2048 - period) as f64);
        if let Some(midi) = freq_to_midi(freq) {
            em.trigger(kind, midi, sample);
        } else {
            em.note_off(kind, sample);
        }
    }
}

// -------------------------------------------------------------------- NES APU

#[derive(Default)]
struct NesState {
    pulse_ctrl: [u8; 2],
    pulse_period: [u16; 2],
    tri_period: u16,
    noise_vol: u8,
    noise_period: u8,
    status: u8,
}

impl NesState {
    fn write(&mut self, reg: u8, val: u8, clock: f64, sample: f64, em: &mut Emitter) {
        match reg {
            0x00 | 0x04 => {
                let ch = (reg / 4) as usize;
                self.pulse_ctrl[ch] = val;
                if val & 0x0f == 0 {
                    em.note_off(VoiceKind::NesPulse(ch as u8), sample);
                }
            }
            0x02 | 0x06 => {
                let ch = (reg / 4) as usize;
                self.pulse_period[ch] = (self.pulse_period[ch] & 0x700) | val as u16;
            }
            0x03 | 0x07 => {
                let ch = (reg / 4) as usize;
                self.pulse_period[ch] = (self.pulse_period[ch] & 0xff) | (((val & 0x07) as u16) << 8);
                let kind = VoiceKind::NesPulse(ch as u8);
                let enabled = self.status & (1 << ch) != 0;
                let vol = self.pulse_ctrl[ch] & 0x0f;
                if enabled && vol > 0 {
                    let timer = self.pulse_period[ch] as f64 + 1.0;
                    let freq = clock / (16.0 * timer);
                    if let Some(midi) = freq_to_midi(freq) {
                        em.trigger(kind, midi, sample);
                    }
                } else {
                    em.note_off(kind, sample);
                }
            }
            0x0A => {
                self.tri_period = (self.tri_period & 0x700) | val as u16;
            }
            0x0B => {
                self.tri_period = (self.tri_period & 0xff) | (((val & 0x07) as u16) << 8);
                let enabled = self.status & 0x04 != 0;
                if enabled {
                    let timer = self.tri_period as f64 + 1.0;
                    let freq = clock / (32.0 * timer);
                    if let Some(midi) = freq_to_midi(freq) {
                        em.trigger(VoiceKind::NesTriangle, midi, sample);
                    }
                } else {
                    em.note_off(VoiceKind::NesTriangle, sample);
                }
            }
            0x0C => {
                self.noise_vol = val & 0x0f;
                if self.noise_vol == 0 {
                    em.note_off(VoiceKind::NesNoise, sample);
                }
            }
            0x0E => {
                self.noise_period = val & 0x0f;
            }
            0x0F => {
                let enabled = self.status & 0x08 != 0;
                if enabled && self.noise_vol > 0 {
                    em.trigger(VoiceKind::NesNoise, nes_noise_midi(clock, self.noise_period), sample);
                } else {
                    em.note_off(VoiceKind::NesNoise, sample);
                }
            }
            0x15 => {
                self.status = val;
                if val & 0x01 == 0 {
                    em.note_off(VoiceKind::NesPulse(0), sample);
                }
                if val & 0x02 == 0 {
                    em.note_off(VoiceKind::NesPulse(1), sample);
                }
                if val & 0x04 == 0 {
                    em.note_off(VoiceKind::NesTriangle, sample);
                }
                if val & 0x08 == 0 {
                    em.note_off(VoiceKind::NesNoise, sample);
                }
            }
            _ => {}
        }
    }
}

fn read_u32(data: &[u8], off: usize) -> Option<u32> {
    let bytes = data.get(off..off + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Import an external VGM register stream into an editable Song.
/// Returns (Song, summary) on success.
pub fn import_external_vgm(data: &[u8], title: &str) -> Result<(Song, String), String> {
    if data.len() < 0x40 || &data[0..4] != b"Vgm " {
        return Err("VGM: invalid header".into());
    }
    let version = read_u32(data, 0x08).unwrap_or(0);
    let data_off = read_u32(data, 0x34).unwrap_or(0) as usize;
    let start = if version < 0x150 || data_off == 0 {
        0x40
    } else {
        0x34 + data_off
    };
    if start >= data.len() {
        return Err("VGM: invalid data offset".into());
    }
    let clock_or = |off: usize, default: f64| -> f64 {
        read_u32(data, off)
            .filter(|v| *v > 0)
            .map(|v| v as f64)
            .unwrap_or(default)
    };
    let sn_clock = clock_or(0x0C, SN_DEFAULT_CLOCK);
    let opl_clock = clock_or(0x50, OPL_DEFAULT_CLOCK);
    let ay_clock = clock_or(0x74, AY_DEFAULT_CLOCK);
    let gb_clock = clock_or(0x80, GB_DEFAULT_CLOCK);
    let nes_clock = clock_or(0x84, NES_DEFAULT_CLOCK);

    let mut em = Emitter::new();
    let mut sn = SnState::default();
    let mut ay = AyState::default();
    let mut opl = OplState::default();
    let mut gb = GbState::default();
    let mut nes = NesState::default();
    let mut sample = 0.0_f64;
    let mut pos = start;
    let mut seen = [false; 5]; // SN, AY, OPL, GB, NES

    while pos < data.len() {
        let cmd = data[pos];
        pos += 1;
        match cmd {
            0x00 => {}
            0x30 | 0x31 | 0x3F | 0x4F => pos += 1,
            0x50 => {
                if pos >= data.len() {
                    break;
                }
                let byte = data[pos];
                pos += 1;
                sn.write(byte, sn_clock, sample, &mut em);
                seen[0] = true;
            }
            0x51..=0x5F => {
                if pos + 2 > data.len() {
                    break;
                }
                let reg = data[pos];
                let val = data[pos + 1];
                pos += 2;
                if cmd == 0x5A {
                    opl.write(reg, val, opl_clock, sample, &mut em);
                    seen[2] = true;
                }
            }
            0x61 => {
                if pos + 2 > data.len() {
                    break;
                }
                let wait = u16::from_le_bytes([data[pos], data[pos + 1]]) as f64;
                pos += 2;
                sample += wait;
            }
            0x62 => sample += 735.0,
            0x63 => sample += 882.0,
            0x66 => break,
            0x67 => {
                if pos + 6 > data.len() || data[pos] != 0x66 {
                    break;
                }
                let size = read_u32(data, pos + 2).unwrap_or(0) as usize;
                pos += 6;
                pos = pos.saturating_add(size);
            }
            0x70..=0x7F => sample += (cmd & 0x0f) as f64 + 1.0,
            0x80..=0x8F => sample += (cmd & 0x0f) as f64,
            0xA0..=0xAF => {
                if pos + 2 > data.len() {
                    break;
                }
                let reg = data[pos];
                let val = data[pos + 1];
                pos += 2;
                if cmd == 0xA0 {
                    ay.write(reg, val, ay_clock, sample, &mut em);
                    seen[1] = true;
                }
            }
            0xB0..=0xBF => {
                if pos + 2 > data.len() {
                    break;
                }
                let reg = data[pos];
                let val = data[pos + 1];
                pos += 2;
                match cmd {
                    0xB3 => {
                        gb.write(reg, val, gb_clock, sample, &mut em);
                        seen[3] = true;
                    }
                    0xB4 => {
                        nes.write(reg, val, nes_clock, sample, &mut em);
                        seen[4] = true;
                    }
                    _ => {}
                }
            }
            0xC0..=0xDF => pos += 3,
            0xE0..=0xFF => pos += 4,
            _ => break,
        }
        if pos > data.len() {
            break;
        }
    }

    let end_sample = sample + ROW_SAMPLES;
    let active: Vec<VoiceKind> = em.active.keys().copied().collect();
    for kind in active {
        em.note_off(kind, end_sample);
    }
    let notes = em.notes;
    let Some(song) = em.finish(title) else {
        return Err(
            "VGM: no supported chip note events found (supported: SN76489 / AY8910 / YM3812 / Game Boy DMG / NES APU)"
                .into(),
        );
    };
    let mut chips = Vec::new();
    if seen[0] {
        chips.push("SN76489");
    }
    if seen[1] {
        chips.push("AY8910");
    }
    if seen[2] {
        chips.push("YM3812");
    }
    if seen[3] {
        chips.push("GB DMG");
    }
    if seen[4] {
        chips.push("NES APU");
    }
    let details = format!(
        "external VGM conversion: {} chip(s) [{}], {} notes, {} patterns, {} instruments, up to 8 voices",
        chips.len(),
        chips.join("/"),
        notes,
        song.patterns.len(),
        song.instruments.len()
    );
    Ok((song, details))
}
