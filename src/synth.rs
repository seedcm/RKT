//! Software tracker replayer and chip/FM synthesizer.

use crate::song::{Cell, CellNote, Effect, Instrument, Song, SynthType, CHANNELS, ROWS};

pub const DEFAULT_SAMPLE_RATE: f32 = 44100.0;
pub const PANS: [(f32, f32); CHANNELS] = [
    (0.75, 0.25),
    (0.25, 0.75),
    (0.35, 0.65),
    (0.65, 0.35),
    (0.65, 0.35),
    (0.35, 0.65),
    (0.25, 0.75),
    (0.75, 0.25),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayInfo {
    pub playing: bool,
    pub order_pos: usize,
    pub row: usize,
    pub pattern: usize,
    pub finished: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameAudio {
    pub left: f32,
    pub right: f32,
    pub channels: [f32; CHANNELS],
    pub active: [bool; CHANNELS],
}

pub fn midi_to_freq(midi: u8) -> f32 {
    440.0 * 2.0_f32.powf((midi as f32 - 69.0) / 12.0)
}

fn pulse_wave(phase: f32, step: f32, duty: f32) -> f32 {
    let duty = duty.clamp(0.05, 0.75);
    let mut s = if phase < duty { 1.0 } else { -1.0 };
    s += poly_blep(phase, step);
    let mut p2 = phase + (1.0 - duty);
    if p2 >= 1.0 {
        p2 -= 1.0;
    }
    s -= poly_blep(p2, step);
    (s - (2.0 * duty - 1.0)) * 0.8
}

fn triangle_steps(phase: f32) -> f32 {
    let idx = ((phase * 32.0).floor() as i32).rem_euclid(32);
    if idx < 16 {
        (idx as f32 / 15.0) * 2.0 - 1.0
    } else {
        1.0 - ((idx - 16) as f32 / 15.0) * 2.0
    }
}

fn opl_wave(phase: f32, wave: u8) -> f32 {
    let p = phase.rem_euclid(1.0);
    let s = (std::f32::consts::TAU * p).sin();
    match wave & 3 {
        0 => s,                             // sine
        1 => if s >= 0.0 { s } else { 0.0 }, // half-sine
        2 => s.abs(),                        // rectified sine
        _ => {
            // repeating quarter-sine pulses
            if p < 0.25 {
                s
            } else if (0.5..0.75).contains(&p) {
                -s
            } else {
                0.0
            }
        }
    }
}

fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

#[derive(Clone, Debug)]
pub struct Channel {
    pub inst: Instrument,
    active: bool,
    note: u8,
    base_freq: f32,
    freq: f32,
    phase: f32,
    env_time: f32,
    release_time: f32,
    release_level: f32,
    note_off: bool,
    effect: Effect,
    pitch_offset: f32,
    vibrato_phase: f32,
    volume: f32,
    base_volume: f32,
    noise_lfsr: u32,
    noise_acc: f32,
    feedback_last: f32,
    sample_pos: f64,
    inst_index: Option<usize>,
}

impl Default for Channel {
    fn default() -> Self {
        Channel {
            inst: Instrument::new("empty", SynthType::Pulse),
            active: false,
            note: 60,
            base_freq: 0.0,
            freq: 0.0,
            phase: 0.0,
            env_time: 0.0,
            release_time: 0.0,
            release_level: 0.0,
            note_off: false,
            effect: Effect::None,
            pitch_offset: 0.0,
            vibrato_phase: 0.0,
            volume: 0.0,
            base_volume: 0.0,
            noise_lfsr: 0x7fff,
            noise_acc: 0.0,
            feedback_last: 0.0,
            sample_pos: 0.0,
            inst_index: None,
        }
    }
}

impl Channel {
    pub fn trigger(&mut self, midi: u8, inst: Instrument, effect: Effect) {
        self.inst = inst;
        self.active = true;
        self.note = midi;
        self.base_freq = midi_to_freq(midi);
        self.freq = self.base_freq;
        self.phase = 0.0;
        self.env_time = 0.0;
        self.release_time = 0.0;
        self.release_level = 0.0;
        self.note_off = false;
        self.effect = effect;
        self.pitch_offset = 0.0;
        self.vibrato_phase = 0.0;
        self.base_volume = (self.inst.volume as f32 / 15.0).clamp(0.0, 1.0);
        self.volume = self.base_volume;
        self.noise_lfsr = (0x7fff ^ ((midi as u32) << 7) ^ (midi as u32)) | 1;
        self.noise_acc = 0.0;
        self.feedback_last = 0.0;
        self.sample_pos = 0.0;
    }

    pub fn note_off(&mut self) {
        if self.active && !self.note_off {
            self.note_off = true;
            self.release_time = 0.0;
            self.release_level = self.env_level();
        }
    }

    pub fn set_effect(&mut self, effect: Effect) {
        self.effect = effect;
    }

    pub fn silence(&mut self) {
        self.active = false;
        self.note_off = true;
        self.env_time = 0.0;
        self.release_time = 0.0;
        self.release_level = 0.0;
        self.volume = 0.0;
        self.base_volume = 0.0;
        self.effect = Effect::None;
        self.pitch_offset = 0.0;
        self.vibrato_phase = 0.0;
    }

    pub fn apply_instrument(&mut self, inst: Instrument) {
        self.inst = inst;
        self.base_volume = (self.inst.volume as f32 / 15.0).clamp(0.0, 1.0);
        self.volume = self.base_volume;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    fn env_level(&self) -> f32 {
        let attack = self.inst.attack_ms as f32 / 1000.0;
        let decay = self.inst.decay_ms as f32 / 1000.0;
        let release = self.inst.release_ms as f32 / 1000.0;
        let sustain = self.inst.sustain.clamp(0.0, 1.0);
        if self.note_off {
            if release <= 0.0 {
                0.0
            } else {
                let t = (self.release_time / release).clamp(0.0, 1.0);
                self.release_level * (1.0 - t)
            }
        } else if self.env_time < attack {
            if attack <= 0.0 { 1.0 } else { self.env_time / attack }
        } else if self.env_time < attack + decay {
            if decay <= 0.0 { sustain } else {
                let t = (self.env_time - attack) / decay;
                1.0 - (1.0 - sustain) * t
            }
        } else {
            sustain
        }
    }

    fn advance_env(&mut self, dt: f32) {
        self.env_time += dt;
        if self.note_off {
            self.release_time += dt;
            let release = self.inst.release_ms as f32 / 1000.0;
            if release <= 0.0 || self.release_time >= release {
                self.active = false;
            }
        } else {
            let attack = self.inst.attack_ms as f32 / 1000.0;
            let decay = self.inst.decay_ms as f32 / 1000.0;
            if self.inst.sustain <= 0.001 && self.env_time >= attack + decay {
                self.active = false;
            }
        }
    }

    pub fn process_effects(&mut self, tick: u32) {
        let mut semis = self.pitch_offset;
        match self.effect {
            Effect::None => {}
            Effect::Arpeggio(p) => {
                let idx = (tick % 3) as usize;
                let off = match idx {
                    0 => 0,
                    1 => (p >> 4) as u8,
                    _ => p & 0x0f,
                } as f32;
                semis += off;
            }
            Effect::Vibrato(p) => {
                let speed = ((p >> 4).max(1)) as f32 * 0.045;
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
                    self.volume = (self.volume + up * 0.04).clamp(0.0, 1.0);
                } else if down > 0.0 {
                    self.volume = (self.volume - down * 0.04).clamp(0.0, 1.0);
                }
            }
        }
        self.freq = self.base_freq * 2.0_f32.powf(semis / 12.0);
    }

    pub fn next_sample(&mut self, sample_rate: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let dt = 1.0 / sample_rate.max(1.0);
        let level = self.env_level();
        let step = (self.freq / sample_rate).clamp(0.000001, 0.49);
        let phase = self.phase;
        let duty = self.inst.duty.clamp(0.05, 0.75);
        let mut out = match self.inst.synth {
            SynthType::Pulse | SynthType::GameBoyPulse | SynthType::NesPulse | SynthType::SidPulse => {
                pulse_wave(phase, step, duty)
            }
            SynthType::Triangle => {
                let s = if phase < 0.5 { 4.0 * phase - 1.0 } else { 3.0 - 4.0 * phase };
                s * 0.85
            }
            SynthType::SidTriangle => {
                let s = if phase < 0.5 { 4.0 * phase - 1.0 } else { 3.0 - 4.0 * phase };
                s * 0.8
            }
            SynthType::NesTriangle | SynthType::GameBoyTriangle => triangle_steps(phase) * 0.82,
            SynthType::Saw | SynthType::SidSaw => (2.0 * phase - 1.0 - poly_blep(phase, step)) * 0.8,
            SynthType::PcSpeaker => pulse_wave(phase, step, 0.5) * 1.05,
            SynthType::Noise | SynthType::NesNoise | SynthType::GameBoyNoise => {
                self.noise_acc += self.freq / sample_rate;
                let mut guard = 0;
                while self.noise_acc >= 1.0 && guard < 64 {
                    self.noise_acc -= 1.0;
                    guard += 1;
                    let fb = (self.noise_lfsr ^ (self.noise_lfsr >> 1)) & 1;
                    self.noise_lfsr = (self.noise_lfsr >> 1) | (fb << 14);
                }
                if self.noise_lfsr & 1 == 0 { 0.75 } else { -0.75 }
            }
            SynthType::SidNoise => {
                self.noise_acc += self.freq / sample_rate;
                let mut guard = 0;
                while self.noise_acc >= 1.0 && guard < 64 {
                    self.noise_acc -= 1.0;
                    guard += 1;
                    // C64 SID 23-bit LFSR: taps at bits 22 and 17.
                    let fb = ((self.noise_lfsr >> 22) ^ (self.noise_lfsr >> 17)) & 1;
                    self.noise_lfsr = ((self.noise_lfsr << 1) | fb) & 0x7F_FFFF;
                }
                if self.noise_lfsr & 1 == 0 { 0.75 } else { -0.75 }
            }
            SynthType::Fm => {
                let ratio = self.inst.fm_ratio.clamp(0.1, 16.0);
                let index = self.inst.fm_index.clamp(0.0, 20.0);
                let fb_amt = self.inst.fm_feedback.min(7) as f32 * 0.06;
                let mod_phase = std::f32::consts::TAU * phase * ratio + self.feedback_last * fb_amt;
                let mod_sig = mod_phase.sin();
                self.feedback_last = mod_sig;
                let modulator = if index > 0.0 { mod_sig * index } else { 0.0 };
                (std::f32::consts::TAU * phase + modulator).sin() * 0.9
            }
            SynthType::Opl2 => {
                let ratio = self.inst.fm_ratio.clamp(0.1, 16.0);
                let index = self.inst.fm_index.clamp(0.0, 20.0);
                let fb_amt = self.inst.fm_feedback.min(7) as f32 * 0.12;
                let mod_phase = phase * ratio + self.feedback_last * fb_amt;
                let mod_val = opl_wave(mod_phase, self.inst.opl_wave);
                self.feedback_last = mod_val;
                let carrier_phase = phase + (mod_val * index) / std::f32::consts::TAU;
                opl_wave(carrier_phase, self.inst.opl_wave) * 0.9
            }
            SynthType::Sample => {
                let len = self.inst.sample.len();
                if len == 0 {
                    self.active = false;
                    0.0
                } else {
                    let inst_rate = if self.inst.sample_rate == 0 {
                        sample_rate
                    } else {
                        self.inst.sample_rate as f32
                    };
                    let ratio = (self.freq / midi_to_freq(60)).max(0.0);
                    let step_s = ratio * (inst_rate / sample_rate);
                    let pos = self.sample_pos;
                    if pos >= len as f64 {
                        self.active = false;
                        0.0
                    } else {
                        let idx = pos.floor() as usize;
                        let frac = (pos - idx as f64) as f32;
                        let a = self.inst.sample[idx];
                        let b = if idx + 1 < len { self.inst.sample[idx + 1] } else { 0.0 };
                        let s = (a + (b - a) * frac) * 0.9;
                        self.sample_pos += step_s as f64;
                        if self.sample_pos >= len as f64 {
                            self.active = false;
                        }
                        s
                    }
                }
            }
        };
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        out *= level * self.volume;
        self.advance_env(dt);
        out
    }
}

#[derive(Clone, Debug)]
pub struct Renderer {
    pub song: Song,
    pub sample_rate: f32,
    pub loop_song: bool,
    /// Optional pattern row loop: (order_pos, start_row, end_row inclusive).
    pub row_loop: Option<(usize, usize, usize)>,
    order_pos: usize,
    row: usize,
    tick_in_row: u32,
    need_advance: bool,
    tick_remaining: f64,
    channels: Vec<Channel>,
    ending: bool,
    tail_frames: u64,
    finished: bool,
}

impl Renderer {
    pub fn new(song: Song, sample_rate: f32, start_order: usize, start_row: usize, loop_song: bool) -> Self {
        let mut song = song;
        song.clamp();
        let order_pos = start_order.min(song.order.len().saturating_sub(1));
        let row_limit = song.section_rows_at(order_pos).max(1);
        let row = start_row.min(ROWS - 1).min(row_limit - 1);
        Renderer {
            song,
            sample_rate: sample_rate.max(8000.0),
            loop_song,
            row_loop: None,
            order_pos,
            row,
            tick_in_row: 0,
            need_advance: false,
            tick_remaining: 0.0,
            channels: vec![Channel::default(); CHANNELS],
            ending: false,
            tail_frames: 0,
            finished: false,
        }
    }

    pub fn set_row_loop(&mut self, range: Option<(usize, usize, usize)>) {
        self.row_loop = range;
    }

    pub fn new_for_export(song: Song, sample_rate: f32) -> Self {
        Renderer::new(song, sample_rate, 0, 0, false)
    }

    pub fn replace_song(&mut self, mut song: Song) {
        song.clamp();
        if self.order_pos >= song.order.len() {
            self.order_pos = 0;
            self.row = 0;
            self.tick_in_row = 0;
            self.need_advance = false;
            self.tick_remaining = 0.0;
        }
        let limit = song.section_rows_at(self.order_pos).max(1);
        if self.row >= limit {
            self.row = 0;
        }
        self.song = song;
        for i in 0..self.channels.len() {
            if self.song.channel_is_muted(i) {
                self.channels[i].silence();
                continue;
            }
            if let Some(idx) = self.channels[i].inst_index {
                if let Some(mut inst) = self.song.instruments.get(idx).cloned() {
                    self.song.apply_engine_override(i, &mut inst);
                    self.channels[i].apply_instrument(inst);
                }
            }
        }
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    fn pattern_row(&self) -> usize {
        let pat_idx = self
            .song
            .order
            .get(self.order_pos)
            .copied()
            .unwrap_or(0);
        let len = self
            .song
            .patterns
            .get(pat_idx)
            .map(|p| p.rows.len())
            .unwrap_or(ROWS)
            .max(1);
        self.row % len
    }

    pub fn info(&self) -> PlayInfo {
        let pattern = self
            .song
            .order
            .get(self.order_pos)
            .copied()
            .unwrap_or(0)
            .min(self.song.patterns.len().saturating_sub(1));
        PlayInfo {
            playing: !self.finished && !self.ending,
            order_pos: self.order_pos,
            row: self.pattern_row(),
            pattern,
            finished: self.finished,
        }
    }

    fn samples_per_tick(&self) -> f64 {
        let bpm = self.song.bpm.clamp(40, 300) as f64;
        self.sample_rate as f64 * 2.5 / bpm
    }

    fn process_row(&mut self) {
        if self.order_pos >= self.song.order.len() || self.song.patterns.is_empty() {
            self.ending = true;
            for ch in &mut self.channels {
                ch.note_off();
            }
            return;
        }
        let pat_idx = self.song.order[self.order_pos].min(self.song.patterns.len() - 1);
        let row = self.pattern_row();
        let cells: Vec<Cell> = self.song.patterns[pat_idx].rows.get(row).cloned().unwrap_or_default();
        for ch_i in 0..CHANNELS {
            if self.song.channel_is_muted(ch_i) {
                self.channels[ch_i].silence();
                continue;
            }
            let cell = cells.get(ch_i).copied().unwrap_or_default();
            match cell.note {
                CellNote::Note(midi) => {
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
                    self.song.apply_engine_override(ch_i, &mut inst);
                    self.channels[ch_i].trigger(midi, inst, cell.effect);
                    self.channels[ch_i].inst_index = Some(inst_idx);
                }
                CellNote::Off => {
                    self.channels[ch_i].note_off();
                    self.channels[ch_i].set_effect(cell.effect);
                }
                CellNote::Empty => {
                    self.channels[ch_i].set_effect(cell.effect);
                }
            }
        }
    }

    fn process_effects(&mut self, tick: u32) {
        for i in 0..self.channels.len() {
            if self.song.channel_is_muted(i) {
                continue;
            }
            self.channels[i].process_effects(tick);
        }
    }

    fn advance_row(&mut self) {
        self.row += 1;
        let row_limit = self.song.section_rows_at(self.order_pos).max(1);
        if let Some((loop_order, start, end)) = self.row_loop {
            if self.order_pos == loop_order {
                let end = end.min(row_limit.saturating_sub(1));
                if self.row > end {
                    if self.loop_song {
                        self.row = start.min(end);
                    } else {
                        self.ending = true;
                        for ch in &mut self.channels {
                            ch.note_off();
                        }
                    }
                    return;
                }
            }
        }
        if self.row >= row_limit {
            self.row = 0;
            self.order_pos += 1;
            if self.order_pos >= self.song.order.len() {
                if self.loop_song && !self.song.order.is_empty() {
                    self.order_pos = 0;
                } else {
                    self.ending = true;
                    for ch in &mut self.channels {
                        ch.note_off();
                    }
                }
            }
        }
    }

    fn render_channels_detailed(&mut self) -> FrameAudio {
        let mut frame = FrameAudio::default();
        let sr = self.sample_rate;
        let muted: [bool; CHANNELS] =
            std::array::from_fn(|i| self.song.channel_is_muted(i));
        for (i, ch) in self.channels.iter_mut().enumerate() {
            if muted[i] {
                ch.silence();
                continue;
            }
            let s = ch.next_sample(sr);
            frame.channels[i] = s;
            frame.active[i] = ch.is_active();
            if s != 0.0 {
                let (pl, pr) = PANS[i % PANS.len()];
                frame.left += s * pl;
                frame.right += s * pr;
            }
        }
        frame.left = (frame.left * 0.82).tanh();
        frame.right = (frame.right * 0.82).tanh();
        frame
    }

    pub fn next_frame_detailed(&mut self) -> FrameAudio {
        if self.finished {
            return FrameAudio::default();
        }
        if self.ending {
            self.tail_frames += 1;
            let max_tail = (self.sample_rate as u64).saturating_mul(3);
            if self.channels.iter().all(|c| !c.is_active()) || self.tail_frames > max_tail {
                self.finished = true;
                return FrameAudio::default();
            }
            return self.render_channels_detailed();
        }
        if self.tick_remaining <= 0.0 {
            if self.need_advance {
                self.need_advance = false;
                self.advance_row();
                if self.ending {
                    return self.next_frame_detailed();
                }
            }
            if self.tick_in_row == 0 {
                self.process_row();
            }
            self.process_effects(self.tick_in_row);
            self.tick_remaining += self.samples_per_tick().max(1.0);
            self.tick_in_row += 1;
            let row_speed = self
                .song
                .speed_at(self.order_pos, self.pattern_row())
                .max(1) as u32;
            if self.tick_in_row >= row_speed {
                self.tick_in_row = 0;
                self.need_advance = true;
            }
        }
        let frame = self.render_channels_detailed();
        self.tick_remaining -= 1.0;
        frame
    }

    pub fn next_frame(&mut self) -> (f32, f32) {
        let f = self.next_frame_detailed();
        (f.left, f.right)
    }
}

/// Render a single note of an instrument into a mono float buffer.
/// Used by the MOD exporter to bake chip/FM instruments into 8-bit samples.
pub fn render_instrument_sample(inst: &Instrument, sample_rate: f32) -> Vec<f32> {
    if inst.synth == SynthType::Sample && !inst.sample.is_empty() {
        let max_len = (sample_rate * 8.0).min(65_535.0) as usize;
        return inst.sample.iter().take(max_len).copied().collect();
    }
    let mut channel = Channel::default();
    channel.trigger(60, inst.clone(), Effect::None);
    let hold = (sample_rate * 0.55) as usize;
    let max_len = (sample_rate * 1.25) as usize;
    let mut out = Vec::with_capacity(max_len);
    for i in 0..max_len {
        if i == hold {
            channel.note_off();
        }
        let s = channel.next_sample(sample_rate);
        out.push(s);
        if i > hold && !channel.is_active() {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_renders_demo_and_ends() {
        let mut song = Song::demo();
        song.loop_song = false;
        let mut r = Renderer::new_for_export(song, 44100.0);
        let mut peak = 0.0_f32;
        let mut frames = 0usize;
        while !r.is_finished() && frames < 44100 * 90 {
            let (l, rr) = r.next_frame();
            peak = peak.max(l.abs()).max(rr.abs());
            frames += 1;
        }
        assert!(frames > 44100, "demo should be at least one second, got {frames}");
        assert!(peak > 0.02, "expected audible output, peak={peak}");
        assert!(r.is_finished(), "renderer should finish a non-looping song");
    }

    #[test]
    fn replace_song_updates_active_instrument_live() {
        let mut song = Song::new();
        song.loop_song = false;
        song.patterns[0].rows[0][0].note = CellNote::Note(60);
        song.patterns[0].rows[0][0].inst = Some(0);
        song.instruments[0] = Instrument::new("live", SynthType::Pulse);
        song.instruments[0].volume = 15;
        let mut r = Renderer::new_for_export(song.clone(), 44100.0);
        let mut before = 0.0f32;
        for _ in 0..2000 {
            let (l, rr) = r.next_frame();
            before = before.max(l.abs()).max(rr.abs());
        }
        assert!(before > 0.05, "initial note should sound, peak={before}");
        song.instruments[0].volume = 0;
        r.replace_song(song);
        let mut after = 0.0f32;
        for _ in 0..500 {
            let (l, rr) = r.next_frame();
            after = after.max(l.abs()).max(rr.abs());
        }
        assert!(after < 1e-4, "live volume update should silence active channel, peak={after}");
    }

    #[test]
    fn renderer_applies_channel_and_global_engine_overrides() {
        let mut song = Song::new();
        song.loop_song = false;
        song.patterns[0].rows[0][0].note = CellNote::Note(60);
        song.patterns[0].rows[0][0].inst = Some(0);
        song.patterns[0].rows[0][1].note = CellNote::Note(60);
        song.patterns[0].rows[0][1].inst = Some(0);
        song.global_engine = Some(SynthType::SidSaw);
        song.channel_engines[0] = Some(SynthType::Opl2);
        let mut r = Renderer::new_for_export(song.clone(), 44100.0);
        for _ in 0..4 {
            let _ = r.next_frame_detailed();
        }
        assert_eq!(r.channels[0].inst.synth, SynthType::Opl2);
        assert_eq!(r.channels[1].inst.synth, SynthType::SidSaw);
        song.channel_engines[0] = None;
        r.replace_song(song);
        assert_eq!(r.channels[0].inst.synth, SynthType::SidSaw);
    }

    #[test]
    fn renderer_silences_muted_channel_immediately() {
        let mut song = Song::new();
        song.loop_song = false;
        for ch in 0..2 {
            song.patterns[0].rows[0][ch].note = CellNote::Note(60);
            song.patterns[0].rows[0][ch].inst = Some(0);
        }
        song.instruments[0] = Instrument::new("live", SynthType::Pulse);
        song.instruments[0].volume = 15;
        let mut r = Renderer::new_for_export(song.clone(), 44100.0);
        let mut peak = 0.0f32;
        for _ in 0..2000 {
            let f = r.next_frame_detailed();
            peak = peak.max(f.left.abs()).max(f.right.abs());
        }
        assert!(peak > 0.05, "initial notes should sound, peak={peak}");
        song.channel_muted[0] = true;
        r.replace_song(song.clone());
        let mut other_peak = 0.0f32;
        for _ in 0..300 {
            let f = r.next_frame_detailed();
            assert!(f.channels[0].abs() < 1e-6);
            assert!(!f.active[0]);
            other_peak = other_peak.max(f.left.abs()).max(f.right.abs());
        }
        assert!(other_peak > 0.02, "unmuted channel should still sound");
        song.channel_muted = [true; CHANNELS];
        r.replace_song(song);
        for _ in 0..200 {
            let f = r.next_frame_detailed();
            assert!(f.channels[0].abs() < 1e-6 && f.channels[1].abs() < 1e-6);
            assert!(f.left.abs() < 1e-4 && f.right.abs() < 1e-4);
        }
    }

    #[test]
    fn renderer_honors_section_row_count() {
        use crate::song::Section;
        let mut song = Song::new();
        song.bpm = 120;
        song.speed = 1;
        song.loop_song = false;
        song.order = vec![0, 0];
        for order in 0..2 {
            song.sections.push(Section {
                name: format!("S{order}"),
                order,
                speed: None,
                rows: 4,
            });
        }
        song.loop_song = false;
        let mut r = Renderer::new_for_export(song, 44_100.0);
        let mut max_row = 0usize;
        let mut reached_order2 = false;
        for _ in 0..20_000 {
            let info = r.info();
            max_row = max_row.max(info.row);
            if info.order_pos == 1 {
                reached_order2 = true;
                break;
            }
            let _ = r.next_frame_detailed();
        }
        assert!(reached_order2, "renderer should advance after section row limit");
        assert!(max_row < 4, "renderer played past section row count: {max_row}");
    }

    #[test]
    fn renderer_clamps_start_row_and_preserves_long_section_position_on_sync() {
        use crate::song::Section;
        let mut song = Song::new();
        song.bpm = 300;
        song.speed = 1;
        song.loop_song = false;
        song.order = vec![0, 0];
        song.sections.push(Section {
            name: "Long".into(),
            order: 0,
            speed: None,
            rows: (ROWS + 8) as u16,
        });
        song.sections.push(Section {
            name: "Short".into(),
            order: 0,
            speed: None,
            rows: 4,
        });
        let mut short_song = song.clone();
        short_song.sections.clear();
        short_song.sections.push(Section {
            name: "S".into(),
            order: 0,
            speed: None,
            rows: 4,
        });
        let r = Renderer::new(short_song, 44_100.0, 0, 50, false);
        assert_eq!(r.info().row, 3, "start row must clamp to section row limit");

        let mut r = Renderer::new_for_export(song.clone(), 44_100.0);
        for _ in 0..26_000 {
            let _ = r.next_frame_detailed();
        }
        let before = r.info();
        assert_eq!(before.order_pos, 0);
        assert!(before.row < ROWS);
        r.replace_song(song);
        let after = r.info();
        assert_eq!(after.order_pos, 0);
        assert_eq!(after.row, before.row, "live sync must preserve absolute long-section row");
    }

    #[test]
    fn renderer_loops_pattern_when_section_rows_exceed_pattern() {
        use crate::song::Section;
        let mut song = Song::new();
        song.bpm = 300;
        song.speed = 1;
        song.loop_song = false;
        song.order = vec![0, 0];
        song.sections.push(Section {
            name: "Long".into(),
            order: 0,
            speed: None,
            rows: (ROWS + 8) as u16,
        });
        song.sections.push(Section {
            name: "Short".into(),
            order: 1,
            speed: None,
            rows: 1,
        });
        let mut r = Renderer::new_for_export(song, 44_100.0);
        let mut frames = 0usize;
        let mut max_row = 0usize;
        let mut reached_order2 = false;
        for _ in 0..120_000 {
            let info = r.info();
            max_row = max_row.max(info.row);
            frames += 1;
            if info.order_pos == 1 {
                reached_order2 = true;
                break;
            }
            let _ = r.next_frame_detailed();
        }
        assert!(reached_order2, "should advance after 72 rows");
        assert_eq!(max_row, ROWS - 1, "should loop through the 64-row pattern");
        assert!(frames > 25_000, "should play more than 64 rows (played {frames} frames)");
    }

    #[test]
    fn renderer_honors_row_and_section_speed() {
        let mut song = Song::new();
        song.bpm = 120;
        song.speed = 6;
        song.loop_song = false;
        song.sections.push(crate::song::Section {
            name: "A".into(),
            order: 0,
            speed: Some(4),
            rows: ROWS as u16,
        });
        song.patterns[0].set_row_speed(0, Some(2));
        let mut r = Renderer::new_for_export(song, 44100.0);
        let mut f0 = 0usize;
        while r.info().row == 0 && f0 < 100_000 {
            let _ = r.next_frame_detailed();
            f0 += 1;
        }
        assert!((1835..=1842).contains(&f0), "row0 frames={f0}");
        let mut f1 = 0usize;
        while r.info().row == 1 && f1 < 100_000 {
            let _ = r.next_frame_detailed();
            f1 += 1;
        }
        assert!((3670..=3682).contains(&f1), "row1 frames={f1}");
    }

    #[test]
    fn instrument_samples_are_non_zero() {
        for inst in crate::song::default_instruments() {
            let s = render_instrument_sample(&inst, 8287.0);
            assert!(!s.is_empty());
            assert!(s.iter().any(|v| v.abs() > 1e-4), "{} was silent", inst.name);
        }
    }

    #[test]
    fn every_default_instrument_sounds_across_playable_note_range() {
        for inst in crate::song::default_instruments() {
            for midi in (24u8..=119).step_by(1) {
                let mut ch = Channel::default();
                ch.trigger(midi, inst.clone(), Effect::None);
                let mut peak = 0.0_f32;
                for _ in 0..512 {
                    peak = peak.max(ch.next_sample(44_100.0).abs());
                }
                assert!(peak > 1e-4, "silent preview: inst={} midi={midi}", inst.name);
            }
        }
    }

    #[test]
    fn every_synth_engine_makes_sound() {
        for synth in crate::song::ALL_SYNTHS {
            let mut inst = Instrument::new("engine-test", synth);
            if synth == SynthType::Sample {
                let data: Vec<f32> = (0..256)
                    .map(|i| (i as f32 / 256.0 * std::f32::consts::TAU).sin() * 0.8)
                    .collect();
                inst.sample = data;
                inst.sample_rate = 16_000;
            }
            inst.attack_ms = 0;
            inst.decay_ms = 50;
            inst.sustain = 0.9;
            inst.release_ms = 20;
            inst.volume = 12;
            let s = render_instrument_sample(&inst, 16000.0);
            let peak = s.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            assert!(peak > 1e-3, "{:?} was silent (peak {peak})", synth);
        }
    }

    #[test]
    fn renderer_honors_pattern_row_loop_range() {
        let song = Song::new();
        let mut r = Renderer::new(song.clone(), 44100.0, 0, 0, true);
        r.set_row_loop(Some((0, 2, 4)));
        r.row = 4;
        r.advance_row();
        assert_eq!(r.order_pos, 0);
        assert_eq!(r.row, 2, "looped range must wrap to start row");
        r.loop_song = false;
        r.row = 4;
        r.advance_row();
        assert!(r.ending, "range ending with song loop off must stop");
        let mut export = Renderer::new_for_export(song, 44100.0);
        export.set_row_loop(Some((0, 1, 2)));
        assert_eq!(export.row_loop, Some((0, 1, 2)));
    }
}
