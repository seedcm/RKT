//! VGM (Video Game Music) export.
//!
//! VGM has no standard SID command, so C64 SID voices are mapped to the
//! closest PSG (AY8910 tone / SN76489 noise); OPL2 -> YM3812, Game Boy ->
//! DMG, NES -> APU, PC Speaker -> SN76489. The file contains real chip
//! register writes and sample-accurate waits at 44.1 kHz.

use crate::song::{CellNote, Effect, Instrument, Song, SynthType, CHANNELS};
use crate::synth::midi_to_freq;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

const VGM_RATE: f64 = 44100.0;
const SN_CLOCK: f32 = 3_579_545.0;
const AY_CLOCK: f32 = 1_789_773.0;
const GB_CLOCK: f32 = 4_194_304.0;
const NES_CLOCK: f32 = 1_789_772.0;
const OPL_CLOCK: f64 = 3_579_545.0;

const OPL_OFF: [u8; 9] = [0x00, 0x01, 0x02, 0x08, 0x09, 0x0A, 0x10, 0x11, 0x12];
const OPL_MULTS: [f32; 16] = [0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 10.0, 12.0, 12.0, 15.0, 15.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum VoiceId {
    Opl(u8),
    Ay(u8),
    SnTone(u8),
    SnNoise,
    GbPulse(u8),
    GbWave,
    GbNoise,
    NesPulse(u8),
    NesTri,
    NesNoise,
}

struct VgmBuilder {
    data: Vec<u8>,
    total_samples: u32,
}

impl VgmBuilder {
    fn new() -> Self {
        VgmBuilder { data: Vec::new(), total_samples: 0 }
    }
    fn sn(&mut self, b: u8) {
        self.data.push(0x50);
        self.data.push(b);
    }
    fn ay(&mut self, reg: u8, val: u8) {
        self.data.push(0xA0);
        self.data.push(reg);
        self.data.push(val);
    }
    fn gb(&mut self, reg: u8, val: u8) {
        self.data.push(0xB3);
        self.data.push(reg);
        self.data.push(val);
    }
    fn nes(&mut self, reg: u8, val: u8) {
        self.data.push(0xB4);
        self.data.push(reg);
        self.data.push(val);
    }
    fn opl(&mut self, reg: u8, val: u8) {
        self.data.push(0x5A);
        self.data.push(reg);
        self.data.push(val);
    }
    fn wait(&mut self, samples: u32) {
        if samples == 0 {
            return;
        }
        let mut left = samples;
        while left > 0 {
            let chunk = left.min(65535);
            self.data.push(0x61);
            self.data.extend_from_slice(&(chunk as u16).to_le_bytes());
            left -= chunk;
            self.total_samples += chunk;
        }
    }
    fn init_chips(&mut self) {
        // SN76489: mute all four voices.
        for ch in 0..4u8 {
            self.sn(0x90 | (ch << 5) | 0x0f);
        }
        // AY8910: enable tone A/B/C, disable noise, silence all.
        self.ay(0x07, 0x38);
        for ch in 0..3u8 {
            self.ay(0x08 + ch, 0);
        }
        // Game Boy DMG: power on, pan all, load triangle wave RAM.
        self.gb(0x16, 0x80);
        self.gb(0x15, 0xff);
        self.gb(0x14, 0x77);
        let wave = [0x01u8, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10];
        for (i, b) in wave.iter().enumerate() {
            // VGM GB register 0x00 maps to 0xFF10; wave RAM 0xFF30..0xFF3F is 0x20..0x2F.
            self.gb(0x20 + i as u8, *b);
        }
        // NES APU: enable pulse1/2, triangle, noise; inhibit frame IRQ.
        self.nes(0x15, 0x0f);
        self.nes(0x17, 0x40);
        // YM3812: melodic mode, silence carriers.
        self.opl(0xbd, 0x00);
        for ch in 0..9u8 {
            self.opl(0x40 + OPL_OFF[ch as usize] + 3, 0x3f);
        }
    }
}

#[derive(Clone)]
struct VgmChannel {
    voice: Option<VoiceId>,
    inst: Option<Instrument>,
    midi: u8,
    base_freq: f32,
    effect: Effect,
    pitch_offset: f32,
    vibrato_phase: f32,
    env_ms: f32,
    note_off: bool,
    release_level: f32,
    release_ms: f32,
    vol_slide: f32,
    last_freq: f32,
    last_vol: i32,
}

impl Default for VgmChannel {
    fn default() -> Self {
        VgmChannel {
            voice: None,
            inst: None,
            midi: 60,
            base_freq: 0.0,
            effect: Effect::None,
            pitch_offset: 0.0,
            vibrato_phase: 0.0,
            env_ms: 0.0,
            note_off: false,
            release_level: 0.0,
            release_ms: 0.0,
            vol_slide: 1.0,
            last_freq: -1.0,
            last_vol: -1,
        }
    }
}

impl VgmChannel {
    fn envelope(&self) -> f32 {
        let Some(inst) = &self.inst else { return 0.0; };
        let attack = inst.attack_ms as f32;
        let decay = inst.decay_ms as f32;
        let sustain = inst.sustain.clamp(0.0, 1.0);
        let release = inst.release_ms as f32;
        if self.note_off {
            if release <= 0.0 {
                0.0
            } else {
                self.release_level * (1.0 - (self.release_ms / release).clamp(0.0, 1.0))
            }
        } else if self.env_ms < attack {
            if attack <= 0.0 { 1.0 } else { self.env_ms / attack }
        } else if self.env_ms < attack + decay {
            if decay <= 0.0 { sustain } else {
                let t = (self.env_ms - attack) / decay;
                1.0 - (1.0 - sustain) * t
            }
        } else {
            sustain
        }
    }

    fn freq_at_tick(&mut self, tick: u32) -> f32 {
        let mut semis = self.pitch_offset;
        match self.effect {
            Effect::Arpeggio(p) => {
                let off = match (tick % 3) as usize {
                    0 => 0,
                    1 => p >> 4,
                    _ => p & 0x0f,
                };
                semis += off as f32;
            }
            Effect::Vibrato(p) => {
                let speed = ((p >> 4).max(1) as f32) * 0.045;
                let depth = (p & 0x0f) as f32 * 0.09;
                self.vibrato_phase += speed;
                if self.vibrato_phase > std::f32::consts::TAU {
                    self.vibrato_phase -= std::f32::consts::TAU;
                }
                semis += self.vibrato_phase.sin() * depth;
            }
            Effect::SlideUp(p) => {
                let amount = if p == 0 { 1.0 } else { p as f32 };
                self.pitch_offset = (self.pitch_offset + amount * 0.025).clamp(-24.0, 24.0);
                semis = self.pitch_offset;
            }
            Effect::SlideDown(p) => {
                let amount = if p == 0 { 1.0 } else { p as f32 };
                self.pitch_offset = (self.pitch_offset - amount * 0.025).clamp(-24.0, 24.0);
                semis = self.pitch_offset;
            }
            Effect::VolumeSlide(p) => {
                let up = (p >> 4) as f32;
                let down = (p & 0x0f) as f32;
                if up > 0.0 {
                    self.vol_slide = (self.vol_slide + up * 0.04).clamp(0.0, 1.0);
                } else if down > 0.0 {
                    self.vol_slide = (self.vol_slide - down * 0.04).clamp(0.0, 1.0);
                }
            }
            Effect::None => {}
        }
        self.base_freq * 2.0_f32.powf(semis / 12.0)
    }
}

fn candidates(synth: SynthType) -> Vec<VoiceId> {
    match synth {
        SynthType::Opl2 | SynthType::Fm => (0..9u8).map(VoiceId::Opl).collect(),
        SynthType::GameBoyPulse => (0..2u8).map(VoiceId::GbPulse).collect(),
        SynthType::GameBoyTriangle => vec![VoiceId::GbWave],
        SynthType::GameBoyNoise => vec![VoiceId::GbNoise],
        SynthType::NesPulse => (0..2u8).map(VoiceId::NesPulse).collect(),
        SynthType::NesTriangle => vec![VoiceId::NesTri],
        SynthType::NesNoise => vec![VoiceId::NesNoise],
        SynthType::PcSpeaker => (0..3u8).map(VoiceId::SnTone).collect(),
        SynthType::Noise | SynthType::SidNoise => vec![VoiceId::SnNoise],
        _ => (0..3u8).map(VoiceId::Ay).collect(),
    }
}

fn allocate_voice(synth: SynthType, used: &HashSet<VoiceId>) -> Option<VoiceId> {
    for v in candidates(synth) {
        if !used.contains(&v) {
            return Some(v);
        }
    }
    // Fallback pools so extra channels still sound through a PSG/FM voice.
    let fallback: Vec<VoiceId> = (0..3u8).map(VoiceId::Ay)
        .chain((0..3u8).map(VoiceId::SnTone))
        .chain((0..9u8).map(VoiceId::Opl))
        .collect();
    fallback.into_iter().find(|v| !used.contains(v))
}

fn sn_period(freq: f32) -> u16 {
    let p = (SN_CLOCK as f64 / (32.0 * freq.max(20.0) as f64)).round();
    p.clamp(1.0, 1023.0) as u16
}

fn ay_period(freq: f32) -> u16 {
    let p = (AY_CLOCK as f64 / (16.0 * freq.max(20.0) as f64)).round();
    p.clamp(1.0, 4095.0) as u16
}

fn gb_period(freq: f32, wave: bool) -> u16 {
    let div = if wave { 64.0 } else { 32.0 };
    let p = 2048.0 - GB_CLOCK as f64 / (div * freq.max(20.0) as f64);
    p.round().clamp(0.0, 2047.0) as u16
}

fn nes_pulse_timer(freq: f32) -> u16 {
    let t = (NES_CLOCK as f64 / (16.0 * freq.max(20.0) as f64)).round() as i64 - 1;
    t.clamp(0, 2047) as u16
}

fn nes_tri_timer(freq: f32) -> u16 {
    let t = (NES_CLOCK as f64 / (32.0 * freq.max(20.0) as f64)).round() as i64 - 1;
    t.clamp(0, 2047) as u16
}

fn opl_fnum_block(freq: f32) -> (u16, u8) {
    let f = freq.max(20.0) as f64;
    for block in (0..=7u8).rev() {
        let fnum = f * 72.0 * 2f64.powi(20 - block as i32) / OPL_CLOCK;
        if fnum <= 1023.0 {
            return (fnum.round().max(0.0) as u16, block);
        }
    }
    (1023, 7)
}

fn opl_mult_code(ratio: f32) -> u8 {
    let mut best = 0u8;
    let mut best_diff = f32::MAX;
    for (i, m) in OPL_MULTS.iter().enumerate() {
        let d = (*m - ratio).abs();
        if d < best_diff {
            best_diff = d;
            best = i as u8;
        }
    }
    best
}

fn opl_rate(ms: u32) -> u8 {
    if ms == 0 {
        15
    } else {
        (15 - (ms as f32 / 60.0).round().clamp(0.0, 14.0) as u8).max(1)
    }
}

fn opl_patch(b: &mut VgmBuilder, idx: u8, inst: &Instrument, vol: u8) {
    let off = OPL_OFF[idx as usize];
    let mod_off = off;
    let car_off = off + 3;
    let mult = opl_mult_code(inst.fm_ratio);
    let ar = opl_rate(inst.attack_ms);
    let dr = opl_rate(inst.decay_ms);
    let rr = opl_rate(inst.release_ms);
    let sl = (((1.0 - inst.sustain.clamp(0.0, 1.0)) * 15.0).round() as u8).min(15);
    let mod_tl = (48.0 - inst.fm_index.clamp(0.0, 8.0) * 6.0).clamp(0.0, 63.0) as u8;
    let car_tl = if vol == 0 { 63 } else { ((15 - vol.min(15)) * 4).min(60) };
    let wave = inst.opl_wave & 3;
    b.opl(0x20 + mod_off, mult);
    b.opl(0x20 + car_off, mult);
    b.opl(0x40 + mod_off, mod_tl);
    b.opl(0x40 + car_off, car_tl);
    b.opl(0x60 + mod_off, (ar << 4) | dr);
    b.opl(0x60 + car_off, (ar << 4) | dr);
    b.opl(0x80 + mod_off, (sl << 4) | rr);
    b.opl(0x80 + car_off, (sl << 4) | rr);
    b.opl(0xC0 + idx, (inst.fm_feedback & 7) << 1);
    b.opl(0xE0 + mod_off, wave);
    b.opl(0xE0 + car_off, wave);
}

fn voice_note_on(b: &mut VgmBuilder, id: VoiceId, inst: &Instrument, freq: f32, vol: u8, midi: u8) {
    match id {
        VoiceId::Opl(idx) => {
            opl_patch(b, idx, inst, vol);
            let (fnum, block) = opl_fnum_block(freq);
            b.opl(0xA0 + idx, (fnum & 0xff) as u8);
            let high = 0x20 | ((block & 7) << 2) | ((fnum >> 8) & 3) as u8;
            b.opl(0xB0 + idx, high);
        }
        VoiceId::Ay(ch) => {
            let p = ay_period(freq);
            b.ay(ch * 2, (p & 0xff) as u8);
            b.ay(ch * 2 + 1, ((p >> 8) & 0x0f) as u8);
            b.ay(0x08 + ch, vol.min(15));
        }
        VoiceId::SnTone(ch) => {
            let p = sn_period(freq);
            b.sn(0x80 | (ch << 5) | (p & 0x0f) as u8);
            b.sn(((p >> 4) & 0x3f) as u8);
            b.sn(0x90 | (ch << 5) | (15 - vol.min(15)));
        }
        VoiceId::SnNoise => {
            let rate = if freq > 1200.0 { 0 } else if freq > 600.0 { 1 } else if freq > 300.0 { 2 } else { 3 };
            b.sn(0xE0 | 0x04 | rate);
            b.sn(0xF0 | (15 - vol.min(15)));
        }
        VoiceId::GbPulse(idx) => {
            let base = if idx == 0 { 0x01 } else { 0x06 };
            let duty = if inst.duty < 0.1875 { 0 } else if inst.duty < 0.375 { 1 } else if inst.duty < 0.625 { 2 } else { 3 };
            b.gb(0x00, 0x00); // sweep off
            b.gb(base, duty << 6);
            b.gb(base + 1, vol.min(15) << 4);
            let p = gb_period(freq, false);
            b.gb(base + 2, (p & 0xff) as u8);
            b.gb(base + 3, 0x80 | ((p >> 8) & 0x07) as u8);
        }
        VoiceId::GbWave => {
            let p = gb_period(freq, true);
            let code = if vol == 0 { 0x00 } else if vol >= 10 { 0x20 } else if vol >= 5 { 0x40 } else { 0x60 };
            b.gb(0x0a, 0x80);
            b.gb(0x0c, code);
            b.gb(0x0d, (p & 0xff) as u8);
            b.gb(0x0e, 0x80 | ((p >> 8) & 0x07) as u8);
        }
        VoiceId::GbNoise => {
            let s = (13 - (midi as i32 - 48).clamp(0, 13)) as u8;
            b.gb(0x10, 0x00);
            b.gb(0x11, vol.min(15) << 4);
            b.gb(0x12, (s << 4) | 0x03);
            b.gb(0x13, 0x80);
        }
        VoiceId::NesPulse(idx) => {
            let base = if idx == 0 { 0x00 } else { 0x04 };
            let duty = if inst.duty < 0.1875 { 0 } else if inst.duty < 0.375 { 1 } else if inst.duty < 0.625 { 2 } else { 3 };
            b.nes(base, (duty << 6) | 0x30 | vol.min(15));
            b.nes(base + 1, 0x08); // sweep disabled
            let t = nes_pulse_timer(freq);
            b.nes(base + 2, (t & 0xff) as u8);
            b.nes(base + 3, 0x08 | ((t >> 8) & 0x07) as u8);
        }
        VoiceId::NesTri => {
            let t = nes_tri_timer(freq);
            b.nes(0x08, 0xff);
            b.nes(0x0a, (t & 0xff) as u8);
            b.nes(0x0b, 0x08 | ((t >> 8) & 0x07) as u8);
        }
        VoiceId::NesNoise => {
            let idx = 15 - (midi as i32 - 48).clamp(0, 15) as u8;
            b.nes(0x0c, 0x30 | vol.min(15));
            b.nes(0x0e, idx & 0x0f);
            b.nes(0x0f, 0x08);
        }
    }
}

fn voice_set_freq(b: &mut VgmBuilder, id: VoiceId, inst: &Instrument, freq: f32, midi: u8) {
    match id {
        VoiceId::Opl(idx) => {
            let (fnum, block) = opl_fnum_block(freq);
            b.opl(0xA0 + idx, (fnum & 0xff) as u8);
            b.opl(0xB0 + idx, 0x20 | ((block & 7) << 2) | ((fnum >> 8) & 3) as u8);
        }
        VoiceId::Ay(ch) => {
            let p = ay_period(freq);
            b.ay(ch * 2, (p & 0xff) as u8);
            b.ay(ch * 2 + 1, ((p >> 8) & 0x0f) as u8);
        }
        VoiceId::SnTone(ch) => {
            let p = sn_period(freq);
            b.sn(0x80 | (ch << 5) | (p & 0x0f) as u8);
            b.sn(((p >> 4) & 0x3f) as u8);
        }
        VoiceId::SnNoise => {
            let rate = if freq > 1200.0 { 0 } else if freq > 600.0 { 1 } else if freq > 300.0 { 2 } else { 3 };
            b.sn(0xE0 | 0x04 | rate);
        }
        VoiceId::GbPulse(idx) => {
            let base = if idx == 0 { 0x01 } else { 0x06 };
            let p = gb_period(freq, false);
            b.gb(base + 2, (p & 0xff) as u8);
            b.gb(base + 3, ((p >> 8) & 0x07) as u8);
        }
        VoiceId::GbWave => {
            let p = gb_period(freq, true);
            b.gb(0x0d, (p & 0xff) as u8);
            b.gb(0x0e, ((p >> 8) & 0x07) as u8);
        }
        VoiceId::GbNoise => {
            let s = (13 - (midi as i32 - 48).clamp(0, 13)) as u8;
            b.gb(0x12, (s << 4) | 0x03);
        }
        VoiceId::NesPulse(idx) => {
            let base = if idx == 0 { 0x00 } else { 0x04 };
            let t = nes_pulse_timer(freq);
            b.nes(base + 2, (t & 0xff) as u8);
            b.nes(base + 3, ((t >> 8) & 0x07) as u8);
        }
        VoiceId::NesTri => {
            let t = nes_tri_timer(freq);
            b.nes(0x0a, (t & 0xff) as u8);
            b.nes(0x0b, ((t >> 8) & 0x07) as u8);
        }
        VoiceId::NesNoise => {
            let idx = 15 - (midi as i32 - 48).clamp(0, 15) as u8;
            b.nes(0x0e, idx & 0x0f);
        }
    }
    let _ = inst;
}

fn voice_set_vol(b: &mut VgmBuilder, id: VoiceId, inst: &Instrument, vol: u8) {
    let v = vol.min(15);
    match id {
        VoiceId::Opl(idx) => {
            let off = OPL_OFF[idx as usize] + 3;
            let tl = if v == 0 { 63 } else { ((15 - v) * 4).min(60) };
            b.opl(0x40 + off, tl);
        }
        VoiceId::Ay(ch) => b.ay(0x08 + ch, v),
        VoiceId::SnTone(ch) => b.sn(0x90 | (ch << 5) | (15 - v)),
        VoiceId::SnNoise => b.sn(0xF0 | (15 - v)),
        VoiceId::GbPulse(idx) => {
            let base = if idx == 0 { 0x01 } else { 0x06 };
            b.gb(base + 1, v << 4);
        }
        VoiceId::GbWave => {
            let code = if v == 0 { 0x00 } else if v >= 10 { 0x20 } else if v >= 5 { 0x40 } else { 0x60 };
            b.gb(0x0c, code);
        }
        VoiceId::GbNoise => b.gb(0x11, v << 4),
        VoiceId::NesPulse(idx) => {
            let base = if idx == 0 { 0x00 } else { 0x04 };
            let duty = if inst.duty < 0.1875 { 0 } else if inst.duty < 0.375 { 1 } else if inst.duty < 0.625 { 2 } else { 3 };
            b.nes(base, (duty << 6) | 0x30 | v);
        }
        VoiceId::NesTri => {
            b.nes(0x08, if v == 0 { 0x00 } else { 0xff });
        }
        VoiceId::NesNoise => b.nes(0x0c, 0x30 | v),
    }
}

fn voice_release(b: &mut VgmBuilder, id: VoiceId, inst: &Instrument, last_freq: f32) {
    match id {
        VoiceId::Opl(idx) => {
            let off = OPL_OFF[idx as usize] + 3;
            let (fnum, block) = opl_fnum_block(last_freq.max(20.0));
            b.opl(0x40 + off, 0x3f);
            b.opl(0xB0 + idx, ((block & 7) << 2) | ((fnum >> 8) & 3) as u8);
        }
        VoiceId::Ay(ch) => b.ay(0x08 + ch, 0),
        VoiceId::SnTone(ch) => b.sn(0x90 | (ch << 5) | 0x0f),
        VoiceId::SnNoise => b.sn(0xff),
        VoiceId::GbPulse(idx) => {
            let base = if idx == 0 { 0x01 } else { 0x06 };
            b.gb(base + 1, 0);
        }
        VoiceId::GbWave => b.gb(0x0a, 0),
        VoiceId::GbNoise => b.gb(0x11, 0),
        VoiceId::NesPulse(idx) => {
            let base = if idx == 0 { 0x00 } else { 0x04 };
            let duty = if inst.duty < 0.1875 { 0 } else if inst.duty < 0.375 { 1 } else if inst.duty < 0.625 { 2 } else { 3 };
            b.nes(base, (duty << 6) | 0x30);
        }
        VoiceId::NesTri => b.nes(0x08, 0x00),
        VoiceId::NesNoise => b.nes(0x0c, 0x30),
    }
}

fn channel_volume(ch: &VgmChannel) -> u8 {
    let Some(inst) = &ch.inst else { return 0; };
    let env = ch.envelope().clamp(0.0, 1.0);
    let peak = env * (inst.volume as f32 / 15.0) * ch.vol_slide.clamp(0.0, 1.0);
    (peak.clamp(0.0, 1.0) * 15.0).round() as u8
}

fn update_voice(b: &mut VgmBuilder, ch: &mut VgmChannel, tick: u32) {
    let Some(id) = ch.voice else { return; };
    let Some(inst) = ch.inst.clone() else { return; };
    let freq = ch.freq_at_tick(tick);
    let vol = channel_volume(ch);
    if ch.last_freq < 0.0 || (freq - ch.last_freq).abs() > ch.last_freq.max(1.0) * 0.0025 {
        voice_set_freq(b, id, &inst, freq, ch.midi);
        ch.last_freq = freq;
    }
    if ch.last_vol != vol as i32 {
        voice_set_vol(b, id, &inst, vol);
        ch.last_vol = vol as i32;
    }
}

fn start_note(
    b: &mut VgmBuilder,
    ch: &mut VgmChannel,
    used: &mut HashSet<VoiceId>,
    midi: u8,
    inst: Instrument,
    effect: Effect,
    tick_ms: f32,
) {
    if let (Some(old_id), Some(old_inst)) = (ch.voice.take(), ch.inst.take()) {
        voice_release(b, old_id, &old_inst, ch.last_freq.max(ch.base_freq));
        used.remove(&old_id);
    }
    let Some(id) = allocate_voice(inst.synth, used) else {
        ch.voice = None;
        return;
    };
    used.insert(id);
    let freq = midi_to_freq(midi);
    ch.voice = Some(id);
    ch.inst = Some(inst.clone());
    ch.midi = midi;
    ch.base_freq = freq;
    ch.effect = effect;
    ch.pitch_offset = 0.0;
    ch.vibrato_phase = 0.0;
    ch.env_ms = tick_ms;
    ch.note_off = false;
    ch.release_level = 0.0;
    ch.release_ms = 0.0;
    ch.vol_slide = 1.0;
    ch.last_freq = freq;
    let vol = channel_volume(ch);
    ch.last_vol = vol as i32;
    voice_note_on(b, id, &inst, freq, vol, midi);
}

fn release_channel(b: &mut VgmBuilder, ch: &mut VgmChannel, used: &mut HashSet<VoiceId>) {
    if let (Some(id), Some(inst)) = (ch.voice.take(), ch.inst.take()) {
        voice_release(b, id, &inst, ch.last_freq.max(ch.base_freq));
        used.remove(&id);
    }
    ch.voice = None;
    ch.last_freq = -1.0;
    ch.last_vol = -1;
}

fn build_vgm_data(song: &Song) -> (Vec<u8>, u32) {
    let mut b = VgmBuilder::new();
    b.init_chips();
    let mut channels: [VgmChannel; CHANNELS] = std::array::from_fn(|_| VgmChannel::default());
    let mut used: HashSet<VoiceId> = HashSet::new();
    let bpm = song.bpm.clamp(40, 300) as f64;
    let tick_ms = (2500.0 / bpm) as f32;
    let tick_samples_f = VGM_RATE * 2.5 / bpm;
    let mut sample_acc = 0.0_f64;

    for (order_idx, &slot) in song.order.iter().take(128).enumerate() {
        let pat = song.patterns.get(slot).cloned().unwrap_or_default();
        let row_limit = song.section_rows_at(order_idx);
        let pat_len = pat.rows.len().max(1);
        for row in 0..row_limit {
            let pat_row = row % pat_len;
            let speed = song.speed_at(order_idx, pat_row).clamp(1, 16) as u32;
            for tick in 0..speed {
                if tick == 0 {
                    for ch_i in 0..CHANNELS {
                        let cell = pat.rows[pat_row][ch_i];
                        match cell.note {
                            CellNote::Note(midi) => {
                                let inst_idx = cell
                                    .inst
                                    .map(|i| i as usize)
                                    .filter(|i| *i < song.instruments.len())
                                    .unwrap_or(0);
                                let mut inst = song
                                    .instruments
                                    .get(inst_idx)
                                    .cloned()
                                    .unwrap_or_else(|| Instrument::new("default", SynthType::Pulse));
                                song.apply_engine_override(ch_i, &mut inst);
                                start_note(&mut b, &mut channels[ch_i], &mut used, midi, inst, cell.effect, tick_ms);
                            }
                            CellNote::Off => {
                                if let Some(inst) = channels[ch_i].inst.clone() {
                                    let cur = channels[ch_i].envelope();
                                    channels[ch_i].note_off = true;
                                    channels[ch_i].release_level = cur;
                                    channels[ch_i].release_ms = 0.0;
                                    channels[ch_i].effect = cell.effect;
                                    if inst.release_ms == 0 {
                                        release_channel(&mut b, &mut channels[ch_i], &mut used);
                                    }
                                }
                            }
                            CellNote::Empty => {
                                channels[ch_i].effect = cell.effect;
                            }
                        }
                    }
                }
                for ch_i in 0..CHANNELS {
                    // Check whether a release tail has finished.
                    if let Some(inst) = channels[ch_i].inst.clone() {
                        if channels[ch_i].note_off {
                            let release = inst.release_ms as f32;
                            if release <= 0.0 || channels[ch_i].release_ms >= release {
                                release_channel(&mut b, &mut channels[ch_i], &mut used);
                                continue;
                            }
                        }
                    }
                    update_voice(&mut b, &mut channels[ch_i], tick);
                    if channels[ch_i].voice.is_some() {
                        channels[ch_i].env_ms += tick_ms;
                        if channels[ch_i].note_off {
                            channels[ch_i].release_ms += tick_ms;
                        }
                    }
                }
                sample_acc += tick_samples_f;
                let wait = sample_acc.floor() as u32;
                sample_acc -= wait as f64;
                b.wait(wait);
            }
        }
    }
    // Release every voice at the end.
    for ch in channels.iter_mut() {
        release_channel(&mut b, ch, &mut used);
    }
    // Final small wait and end-of-data command.
    b.wait(2205);
    b.data.push(0x66);
    (b.data, b.total_samples)
}

pub fn write_vgm(path: &Path, song: &Song) -> Result<(), String> {
    let mut song = song.clone();
    song.clamp();
    let (mut data, total_samples) = build_vgm_data(&song);
    // Embed an uncompressed custom data block with the editable RKT project
    // so VGM files exported by RKT can be imported back into the tracker.
    let json = serde_json::to_vec(&song)
        .map_err(|e| format!("cannot encode embedded project: {e}"))?;
    let mut payload = Vec::with_capacity(json.len() + 4);
    payload.extend_from_slice(b"RKT1");
    payload.extend_from_slice(&json);
    let mut block = Vec::with_capacity(payload.len() + 7);
    block.push(0x67);
    block.push(0x66);
    block.push(0x3f); // custom RKT project payload
    block.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    block.extend_from_slice(&payload);
    let mut with_meta = Vec::with_capacity(data.len() + block.len());
    with_meta.extend_from_slice(&block);
    with_meta.extend_from_slice(&data);
    data = with_meta;
    let file_size = 0x100 + data.len();
    let mut header = vec![0u8; 0x100];
    header[0..4].copy_from_slice(b"Vgm ");
    header[0x04..0x08].copy_from_slice(&((file_size - 4) as u32).to_le_bytes());
    header[0x08..0x0c].copy_from_slice(&0x0000_0171u32.to_le_bytes());
    header[0x0c..0x10].copy_from_slice(&3_579_545u32.to_le_bytes()); // SN76489
    header[0x18..0x1c].copy_from_slice(&total_samples.to_le_bytes());
    header[0x24..0x28].copy_from_slice(&44100u32.to_le_bytes());
    header[0x28..0x2a].copy_from_slice(&0x0009u16.to_le_bytes()); // SN feedback
    header[0x2a] = 16; // SN shift width
    header[0x2b] = 0; // SN flags
    header[0x34..0x38].copy_from_slice(&((0x100u32 - 0x34) as u32).to_le_bytes());
    header[0x50..0x54].copy_from_slice(&3_579_545u32.to_le_bytes()); // YM3812
    header[0x74..0x78].copy_from_slice(&1_789_773u32.to_le_bytes()); // AY8910
    header[0x78] = 0x00; // AY8910 chip type
    header[0x79] = 0x01; // AY8910 flags
    header[0x80..0x84].copy_from_slice(&4_194_304u32.to_le_bytes()); // GB DMG
    header[0x84..0x88].copy_from_slice(&1_789_772u32.to_le_bytes()); // NES APU
    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(&header);
    out.extend_from_slice(&data);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    fs::write(path, &out).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::Song;

    #[test]
    fn vgm_header_and_stream_are_well_formed() {
        let p = std::env::temp_dir().join(format!("rkt-{}.vgm", std::process::id()));
        write_vgm(&p, &Song::demo()).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        std::fs::remove_file(&p).ok();
        assert_eq!(&bytes[0..4], b"Vgm ");
        let eof = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(eof + 4, bytes.len());
        let data_off = u32::from_le_bytes(bytes[0x34..0x38].try_into().unwrap()) as usize + 0x34;
        assert_eq!(data_off, 0x100);
        assert_eq!(*bytes.last().unwrap(), 0x66);
        assert!(bytes[0x100..].windows(2).any(|w| w == [0x5A, 0x00] || w[0] == 0x5A || w[0] == 0xB3 || w[0] == 0xB4 || w[0] == 0xA0));
    }

    #[test]
    fn vgm_respects_section_rows_and_loops_pattern() {
        use crate::song::{Section, ROWS};
        let mut song = Song::new();
        song.bpm = 120;
        song.speed = 1;
        song.order = vec![0];
        song.sections.clear();
        song.sections.push(Section {
            name: "A".into(),
            order: 0,
            speed: None,
            rows: 4,
        });
        let (data4, _) = build_vgm_data(&song);
        song.sections[0].rows = 8;
        let (data8, _) = build_vgm_data(&song);
        song.sections[0].rows = (ROWS + 8) as u16;
        let (data72, _) = build_vgm_data(&song);
        assert!(data8.len() > data4.len(), "section rows must control VGM length");
        assert!(data72.len() > data8.len(), "rows above 64 must extend and loop VGM");
    }
}