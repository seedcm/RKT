//! WAV rendering, ProTracker MOD export and project save/load.

use crate::song::{CellNote, Effect, Song, CHANNELS, MAX_PATTERNS, MAX_ORDER, ROWS};
use crate::synth::{render_instrument_sample, Renderer, DEFAULT_SAMPLE_RATE};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::Path;

/// ProTracker's C-2 period (428) plays a sample at this rate (3546895 / 428).
pub const MOD_BASE_RATE: f32 = 3546895.0 / 428.0;

#[derive(Clone, Copy, Debug)]
pub struct RenderSummary {
    pub frames: usize,
    pub seconds: f32,
    pub peak: f32,
}

fn ensure_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
    }
    Ok(())
}

fn write_file(path: &Path, data: &[u8]) -> Result<(), String> {
    ensure_parent(path)?;
    let mut f = fs::File::create(path).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
    f.write_all(data).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    Ok(())
}

/// Render one full song pass (loop ignored) to 16-bit stereo 44.1 kHz WAV.
pub fn write_wav(path: &Path, song: &Song) -> Result<RenderSummary, String> {
    let mut renderer = Renderer::new_for_export(song.clone(), DEFAULT_SAMPLE_RATE);
    let max_frames = (DEFAULT_SAMPLE_RATE as usize) * 60 * 15;
    let mut pcm: Vec<i16> = Vec::new();
    let mut frames = 0usize;
    let mut peak = 0.0_f32;
    while !renderer.is_finished() && frames < max_frames {
        let (l, r) = renderer.next_frame();
        peak = peak.max(l.abs()).max(r.abs());
        let li = (l.clamp(-1.0, 1.0) * 32767.0) as i16;
        let ri = (r.clamp(-1.0, 1.0) * 32767.0) as i16;
        pcm.push(li);
        pcm.push(ri);
        frames += 1;
    }
    if frames == 0 {
        pcm.push(0);
        pcm.push(0);
        frames = 1;
    }
    let data_len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + pcm.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&(DEFAULT_SAMPLE_RATE as u32).to_le_bytes());
    out.extend_from_slice(&((DEFAULT_SAMPLE_RATE as u32) * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    write_file(path, &out)?;
    Ok(RenderSummary {
        frames,
        seconds: frames as f32 / DEFAULT_SAMPLE_RATE,
        peak,
    })
}

pub fn mod_period(midi: u8) -> u16 {
    let period = 428.0_f64 * 2.0_f64.powf((60.0 - midi as f64) / 12.0);
    (period.round() as i64).clamp(40, 4095) as u16
}

fn write_fixed(buf: &mut Vec<u8>, text: &str, len: usize) {
    let bytes = text.as_bytes();
    for i in 0..len {
        buf.push(*bytes.get(i).unwrap_or(&b' '));
    }
}

/// Export a 4-channel ProTracker MOD file (.mod). Instruments are baked from
/// the chip/FM synth into 8-bit samples; effects map to MOD effects 0/1/2/4/A.
pub fn write_mod(path: &Path, song: &Song) -> Result<(), String> {
    let mut song = song.clone();
    song.clamp();

    let order_len = song.order.len().min(MAX_ORDER).max(1) as u8;
    let mut pattern_count = 1usize;
    for i in 0..song.order.len().min(MAX_ORDER) {
        pattern_count = pattern_count.max((song.order[i] + 1).min(MAX_PATTERNS));
    }
    pattern_count = pattern_count.min(MAX_PATTERNS);

    // Bake up to 31 instruments into 8-bit signed samples.
    let mut samples: Vec<Vec<u8>> = vec![Vec::new(); 31];
    let mut sample_lengths = [0u16; 31];
    let mut sample_volumes = [0u8; 31];
    let inst_count = song.instruments.len().min(31);
    for i in 0..inst_count {
        let inst = &song.instruments[i];
        let raw = render_instrument_sample(inst, MOD_BASE_RATE);
        let peak = raw.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        let scale = if peak > 1e-6 { 1.0 / peak } else { 0.0 };
        let max_len = 131_070usize;
        let mut pcm: Vec<u8> = raw
            .iter()
            .take(max_len)
            .map(|v| ((v * scale * 127.0).clamp(-127.0, 127.0) as i8) as u8)
            .collect();
        if pcm.len() < 2 {
            pcm = vec![0, 0];
        }
        if pcm.len() % 2 == 1 {
            pcm.push(0);
        }
        sample_lengths[i] = (pcm.len() / 2).min(u16::MAX as usize) as u16;
        sample_volumes[i] = ((inst.volume as u16 * 64 + 7) / 15).clamp(0, 64) as u8;
        samples[i] = pcm;
    }

    let mut out: Vec<u8> = Vec::new();
    // 20-byte title
    write_fixed(&mut out, &song.title, 20);
    // 31 sample headers, 30 bytes each
    for i in 0..31 {
        let name = if i < inst_count { song.instruments[i].name.as_str() } else { "" };
        write_fixed(&mut out, name, 22);
        out.extend_from_slice(&sample_lengths[i].to_be_bytes());
        out.push(0); // finetune
        out.push(sample_volumes[i]);
        out.extend_from_slice(&0u16.to_be_bytes()); // loop start
        out.extend_from_slice(&0u16.to_be_bytes()); // loop length (no loop)
    }
    out.push(order_len);
    out.push(0); // restart position
    let mut order_table = [0u8; 128];
    for (i, slot) in song.order.iter().take(128).enumerate() {
        order_table[i] = (*slot).min(MAX_PATTERNS - 1) as u8;
    }
    out.extend_from_slice(&order_table);
    out.extend_from_slice(b"8CHN");

    // Patterns: 64 rows * 4 channels * 4 bytes.
    for pat_idx in 0..pattern_count {
        for row in 0..ROWS {
            for ch in 0..CHANNELS {
                let cell = song
                    .patterns
                    .get(pat_idx)
                    .map(|p| p.rows[row][ch])
                    .unwrap_or_default();
                let mut eff: (u8, u8) = cell.effect.to_mod();
                let (period, sample_num): (u16, u8) = match cell.note {
                    CellNote::Note(midi) => (
                        mod_period(midi),
                        cell.inst.map(|i| i.saturating_add(1)).unwrap_or(0).min(31),
                    ),
                    CellNote::Off => {
                        if cell.effect == Effect::None {
                            eff = (0xE, 0xC0); // EC0: note cut
                        }
                        (0, 0)
                    }
                    CellNote::Empty => (0, 0),
                };
                let b0 = (sample_num & 0xF0) | (((period >> 8) as u8) & 0x0F);
                let b1 = (period & 0xFF) as u8;
                let b2 = ((sample_num & 0x0F) << 4) | (eff.0 & 0x0F);
                let b3 = eff.1;
                out.push(b0);
                out.push(b1);
                out.push(b2);
                out.push(b3);
            }
        }
    }
    for i in 0..31 {
        out.extend_from_slice(&samples[i]);
    }
    write_file(path, &out)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectFile {
    pub version: u32,
    pub app: String,
    pub song: Song,
}

pub fn save_project(path: &Path, song: &Song) -> Result<(), String> {
    let proj = ProjectFile {
        version: 1,
        app: "rkt".into(),
        song: song.clone(),
    };
    let text = serde_json::to_string_pretty(&proj).map_err(|e| format!("serialize failed: {e}"))?;
    write_file(path, text.as_bytes())
}

pub fn load_project(path: &Path) -> Result<Song, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if let Ok(proj) = serde_json::from_str::<ProjectFile>(&text) {
        let mut song = proj.song;
        song.clamp();
        return Ok(song);
    }
    let mut song: Song = serde_json::from_str(&text).map_err(|e| format!("invalid project {}: {e}", path.display()))?;
    song.clamp();
    Ok(song)
}


fn write_zero_padded(buf: &mut Vec<u8>, text: &str, len: usize) {
    let bytes = text.as_bytes();
    for i in 0..len {
        buf.push(*bytes.get(i).unwrap_or(&0));
    }
}

fn bake_sample(inst: &crate::song::Instrument, rate: f32) -> (Vec<i8>, u8) {
    let raw = render_instrument_sample(inst, rate);
    let peak = raw.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let scale = if peak > 1e-6 { 1.0 / peak } else { 0.0 };
    let mut pcm: Vec<i8> = raw
        .iter()
        .map(|v| (v * scale * 127.0).clamp(-127.0, 127.0) as i8)
        .collect();
    if pcm.len() < 2 {
        pcm = vec![0, 0];
    }
    let vol = ((inst.volume as u16 * 64 + 7) / 15).clamp(0, 64) as u8;
    (pcm, vol)
}

fn xm_note(midi: u8) -> u8 {
    let n = midi as i32 - 11;
    n.clamp(1, 96) as u8
}

/// Export an Extended Module (.xm) with delta-encoded 8-bit sample instruments.
pub fn write_xm(path: &Path, song: &Song) -> Result<(), String> {
    let mut song = song.clone();
    song.clamp();

    let order_len = song.order.len().min(256).max(1);
    let mut pattern_count = 1usize;
    for slot in song.order.iter().take(order_len) {
        pattern_count = pattern_count.max((*slot + 1).min(256));
    }
    let inst_count = song.instruments.len().min(128);

    let mut out: Vec<u8> = Vec::new();
    // Preheader + header (80 bytes before order table).
    out.extend_from_slice(b"Extended Module: ");
    write_zero_padded(&mut out, &song.title, 20);
    out.push(0x1A);
    write_zero_padded(&mut out, "rkt", 20);
    out.extend_from_slice(&0x0104u16.to_le_bytes());
    out.extend_from_slice(&276u32.to_le_bytes());
    out.extend_from_slice(&(order_len as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // restart
    out.extend_from_slice(&(CHANNELS as u16).to_le_bytes());
    out.extend_from_slice(&(pattern_count as u16).to_le_bytes());
    out.extend_from_slice(&(inst_count as u16).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // linear frequency table
    out.extend_from_slice(&song.speed.to_le_bytes());
    out.extend_from_slice(&song.bpm.to_le_bytes());
    let mut order_table = [0u8; 256];
    for (i, slot) in song.order.iter().take(order_len).enumerate() {
        order_table[i] = (*slot).min(255) as u8;
    }
    out.extend_from_slice(&order_table);

    // Patterns.
    for pat_idx in 0..pattern_count {
        let mut packed: Vec<u8> = Vec::new();
        for row in 0..ROWS {
            for ch in 0..CHANNELS {
                let cell = song
                    .patterns
                    .get(pat_idx)
                    .map(|p| p.rows[row][ch])
                    .unwrap_or_default();
                let note_opt = match cell.note {
                    CellNote::Note(m) => Some(xm_note(m)),
                    CellNote::Off => Some(97),
                    CellNote::Empty => None,
                };
                let inst_opt = match cell.note {
                    CellNote::Note(_) => cell.inst.map(|i| i.saturating_add(1).min(128) as u8),
                    _ => None,
                };
                let eff_opt = if cell.effect == Effect::None {
                    None
                } else {
                    Some(cell.effect.to_mod())
                };
                if note_opt.is_none() && inst_opt.is_none() && eff_opt.is_none() {
                    packed.push(0x80);
                    continue;
                }
                let mut mask = 0x80u8;
                if note_opt.is_some() { mask |= 0x01; }
                if inst_opt.is_some() { mask |= 0x02; }
                if eff_opt.is_some() { mask |= 0x08 | 0x10; }
                packed.push(mask);
                if let Some(n) = note_opt { packed.push(n); }
                if let Some(i) = inst_opt { packed.push(i); }
                if let Some((e, p)) = eff_opt {
                    packed.push(e);
                    packed.push(p);
                }
            }
        }
        if packed.len() > u16::MAX as usize {
            return Err("XM pattern packed data exceeds 64 KiB".into());
        }
        out.extend_from_slice(&9u32.to_le_bytes());
        out.push(0); // packing type
        out.extend_from_slice(&(ROWS as u16).to_le_bytes());
        out.extend_from_slice(&(packed.len() as u16).to_le_bytes());
        out.extend_from_slice(&packed);
    }

    // Instruments + samples.
    for i in 0..inst_count {
        let inst = &song.instruments[i];
        let (pcm, volume) = bake_sample(inst, 8363.0);
        let mut even_pcm = pcm.clone();
        if even_pcm.len() % 2 == 1 {
            even_pcm.push(0);
        }
        // 263-byte instrument header
        out.extend_from_slice(&263u32.to_le_bytes());
        write_zero_padded(&mut out, &inst.name, 22);
        out.push(0); // instrument type
        out.extend_from_slice(&1u16.to_le_bytes()); // one sample
        out.extend_from_slice(&40u32.to_le_bytes()); // sample header size
        out.extend_from_slice(&[0u8; 96]); // sample map: sample 0 for all notes
        out.extend_from_slice(&[0u8; 48]); // volume envelope
        out.extend_from_slice(&[0u8; 48]); // panning envelope
        out.push(0); // vol points
        out.push(0); // pan points
        out.push(0); // vol sustain
        out.push(0); // vol loop start
        out.push(0); // vol loop end
        out.push(0); // pan sustain
        out.push(0); // pan loop start
        out.push(0); // pan loop end
        out.push(0); // vol flags
        out.push(0); // pan flags
        out.push(0); // vibrato type
        out.push(0); // vibrato sweep
        out.push(0); // vibrato depth
        out.push(0); // vibrato rate
        out.extend_from_slice(&0u16.to_le_bytes()); // volume fadeout
        out.push(0); // midi enabled
        out.push(0); // midi channel
        out.extend_from_slice(&0u16.to_le_bytes()); // midi program
        out.extend_from_slice(&0u16.to_le_bytes()); // pitch wheel range
        out.push(0); // mute computer
        out.extend_from_slice(&[0u8; 15]); // reserved

        // 40-byte sample header
        out.extend_from_slice(&(even_pcm.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // loop start
        out.extend_from_slice(&0u32.to_le_bytes()); // loop length
        out.push(volume);
        out.push(0); // finetune
        out.push(0); // type: 8-bit, no loop
        out.push(128); // panning
        out.push(0); // relative note
        out.push(0); // reserved
        write_zero_padded(&mut out, &inst.name, 22);

        // Delta-encoded 8-bit sample data.
        let mut old = 0i8;
        for sample in even_pcm {
            let new_v = sample;
            let delta = new_v.wrapping_sub(old) as u8;
            out.push(delta);
            old = new_v;
        }
    }

    write_file(path, &out)
}

/// Export an Impulse Tracker module (.it) using sample mode (no instrument headers).
pub fn write_it(path: &Path, song: &Song) -> Result<(), String> {
    let mut song = song.clone();
    song.clamp();

    let orders: Vec<u8> = if song.order.is_empty() {
        vec![0]
    } else {
        song.order.iter().take(256).map(|v| (*v).min(255) as u8).collect()
    };
    let order_len = orders.len();
    let mut pattern_count = 1usize;
    for &slot in &orders {
        pattern_count = pattern_count.max(slot as usize + 1);
    }
    pattern_count = pattern_count.min(256);
    let sample_count = song.instruments.len().min(99);

    // Packed patterns first so their sizes are known.
    let mut packed_patterns: Vec<Vec<u8>> = Vec::new();
    for pat_idx in 0..pattern_count {
        let mut data: Vec<u8> = Vec::new();
        for row in 0..ROWS {
            for ch in 0..CHANNELS {
                let cell = song
                    .patterns
                    .get(pat_idx)
                    .map(|p| p.rows[row][ch])
                    .unwrap_or_default();
                let note_opt = match cell.note {
                    CellNote::Note(m) => Some(m.min(119)),
                    CellNote::Off => Some(255),
                    CellNote::Empty => None,
                };
                let inst_opt = match cell.note {
                    CellNote::Note(_) => cell.inst.map(|i| i.saturating_add(1).min(99) as u8),
                    _ => None,
                };
                let cmd_opt = if cell.effect == Effect::None {
                    None
                } else {
                    let (num, param) = match cell.effect {
                        Effect::Arpeggio(p) => (10u8, p), // Jxx
                        Effect::Vibrato(p) => (8u8, p),   // Hxx
                        Effect::SlideUp(p) => (6u8, p),   // Fxx
                        Effect::SlideDown(p) => (5u8, p), // Exx
                        Effect::VolumeSlide(p) => (4u8, p), // Dxy
                        Effect::None => unreachable!(),
                    };
                    Some((num, param))
                };
                if note_opt.is_none() && inst_opt.is_none() && cmd_opt.is_none() {
                    continue;
                }
                let mut mask = 0u8;
                if note_opt.is_some() { mask |= 1; }
                if inst_opt.is_some() { mask |= 2; }
                if cmd_opt.is_some() { mask |= 8; }
                data.push(0x80 | ((ch as u8 + 1) & 63));
                data.push(mask);
                if let Some(n) = note_opt { data.push(n); }
                if let Some(i) = inst_opt { data.push(i); }
                if let Some((c, p)) = cmd_opt {
                    data.push(c);
                    data.push(p);
                }
            }
            data.push(0); // end of row
        }
        if data.len() > u16::MAX as usize {
            return Err("IT pattern packed data exceeds 64 KiB".into());
        }
        packed_patterns.push(data);
    }

    // Bake samples.
    let mut baked: Vec<(Vec<i8>, u8)> = Vec::new();
    for i in 0..sample_count {
        let (pcm, vol) = bake_sample(&song.instruments[i], 8363.0);
        let mut even = pcm;
        if even.len() % 2 == 1 {
            even.push(0);
        }
        baked.push((even, vol));
    }

    let header_len = 192usize;
    let orders_off = header_len;
    let sample_ptr_table_off = orders_off + orders.len();
    let pattern_ptr_table_off = sample_ptr_table_off + sample_count * 4;
    let sample_headers_off = pattern_ptr_table_off + pattern_count * 4;
    let sample_headers_len = sample_count * 76;
    let patterns_off = sample_headers_off + sample_headers_len;
    let mut pattern_offsets = Vec::with_capacity(pattern_count);
    let mut cur = patterns_off;
    for pat in &packed_patterns {
        pattern_offsets.push(cur);
        cur += 8 + pat.len();
    }
    let samples_data_off = cur;
    let mut sample_data_offsets = Vec::with_capacity(sample_count);
    let mut sample_cur = samples_data_off;
    for (pcm, _) in &baked {
        sample_data_offsets.push(sample_cur);
        sample_cur += pcm.len();
    }

    let mut out: Vec<u8> = Vec::with_capacity(sample_cur);
    // 192-byte IT header.
    out.extend_from_slice(b"IMPM");
    write_zero_padded(&mut out, &song.title, 26);
    out.extend_from_slice(&0u16.to_le_bytes()); // pattern highlight
    out.extend_from_slice(&(order_len as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // InsNum = 0 (sample mode)
    out.extend_from_slice(&(sample_count as u16).to_le_bytes());
    out.extend_from_slice(&(pattern_count as u16).to_le_bytes());
    out.extend_from_slice(&0x0214u16.to_le_bytes()); // Cwt/v: IT 2.14
    out.extend_from_slice(&0x0214u16.to_le_bytes()); // Cmwt
    out.extend_from_slice(&0x0009u16.to_le_bytes()); // stereo + linear slides, sample mode
    out.extend_from_slice(&0u16.to_le_bytes()); // special
    out.push(128); // global volume
    out.push(64); // mix volume
    out.push(song.speed.clamp(1, 16) as u8);
    out.push(song.bpm.clamp(32, 255) as u8);
    out.push(128); // panning separation
    out.push(0); // pitch wheel depth
    out.extend_from_slice(&0u16.to_le_bytes()); // message length
    out.extend_from_slice(&0u32.to_le_bytes()); // message offset
    out.extend_from_slice(&0u32.to_le_bytes()); // reserved
    let pan_values = [12u8, 52, 52, 12, 20, 44, 44, 20];
    let mut pans = [0u8; 64];
    for (i, p) in pans.iter_mut().enumerate() {
        *p = if i < CHANNELS {
            pan_values[i % pan_values.len()]
        } else {
            0x80 | 32 // disabled unused channels
        };
    }
    out.extend_from_slice(&pans);
    let mut vols = [0u8; 64];
    for (i, v) in vols.iter_mut().enumerate() {
        *v = if i < CHANNELS { 64 } else { 0 };
    }
    out.extend_from_slice(&vols);

    // Orders.
    out.extend_from_slice(&orders);

    // Sample header pointer table (each entry points at its 76-byte sample header).
    for i in 0..sample_count {
        let header_off = sample_headers_off + i * 76;
        out.extend_from_slice(&(header_off as u32).to_le_bytes());
    }
    // Pattern pointer table.
    for off in &pattern_offsets {
        out.extend_from_slice(&(*off as u32).to_le_bytes());
    }

    // Sample headers (76 bytes each).
    for i in 0..sample_count {
        let (pcm, vol) = &baked[i];
        let inst = &song.instruments[i];
        out.extend_from_slice(b"IMPS");
        let dos: String = inst
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .take(8)
            .collect();
        write_fixed(&mut out, &format!("{dos:8.8}    "), 12);
        out.push(0);
        out.push(64); // GvL
        out.push(1); // Flg: sample associated, 8-bit, no loop
        out.push(*vol);
        write_zero_padded(&mut out, &inst.name, 26);
        out.push(1); // Cvt: signed samples
        out.push(0); // DfP
        out.extend_from_slice(&(pcm.len() as u32).to_le_bytes()); // Length in samples
        out.extend_from_slice(&0u32.to_le_bytes()); // loop begin
        out.extend_from_slice(&0u32.to_le_bytes()); // loop end
        out.extend_from_slice(&8363u32.to_le_bytes()); // C5Speed
        out.extend_from_slice(&0u32.to_le_bytes()); // sustain loop begin
        out.extend_from_slice(&0u32.to_le_bytes()); // sustain loop end
        out.extend_from_slice(&(sample_data_offsets[i] as u32).to_le_bytes());
    }

    // Patterns.
    for pat in &packed_patterns {
        out.extend_from_slice(&(pat.len() as u16).to_le_bytes());
        out.extend_from_slice(&(ROWS as u16).to_le_bytes());
        out.extend_from_slice(&[0u8; 4]);
        out.extend_from_slice(pat);
    }

    // Sample data (signed 8-bit).
    for (pcm, _) in &baked {
        out.extend(pcm.iter().map(|s| *s as u8));
    }
    if out.len() != sample_cur {
        return Err(format!("internal IT layout mismatch: {} != {}", out.len(), sample_cur));
    }
    write_file(path, &out)
}

/// Export MP3 by rendering WAV and calling ffmpeg (or lame).
pub fn write_mp3(path: &Path, song: &Song) -> Result<RenderSummary, String> {
    ensure_parent(path)?;
    let tmp = std::env::temp_dir().join(format!(
        "rkt-{}-{}.wav",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let summary = write_wav(&tmp, song)?;
    let ffmpeg = std::process::Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(&tmp)
        .args(["-codec:a", "libmp3lame", "-b:a", "192k"])
        .arg(path)
        .output();
    let ok = match ffmpeg {
        Ok(out) if out.status.success() => true,
        Ok(out) => {
            let _ = fs::remove_file(&tmp);
            return Err(format!("ffmpeg failed: {}", String::from_utf8_lossy(&out.stderr)));
        }
        Err(_) => {
            let lame = std::process::Command::new("lame")
                .args(["--silent", "--preset", "standard"])
                .arg(&tmp)
                .arg(path)
                .output();
            match lame {
                Ok(out) if out.status.success() => true,
                Ok(out) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(format!("lame failed: {}", String::from_utf8_lossy(&out.stderr)));
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    return Err(format!("no MP3 encoder found (ffmpeg/lame): {e}"));
                }
            }
        }
    };
    let _ = fs::remove_file(&tmp);
    if !ok {
        return Err("MP3 encoding failed".into());
    }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::Song;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp(name: &str) -> std::path::PathBuf {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("rkt-{name}-{n}"))
    }

    #[test]
    fn writes_valid_wav() {
        let p = tmp("test.wav");
        let summary = write_wav(&p, &Song::demo()).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        std::fs::remove_file(&p).ok();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(&bytes[36..40], b"data");
        assert!(summary.frames > 44100);
        assert!(summary.peak > 0.02);
        let data_len = u32::from_le_bytes(bytes[40..44].try_into().unwrap()) as usize;
        assert_eq!(data_len, summary.frames * 4);
    }

    #[test]
    fn writes_valid_mod_structure() {
        let p = tmp("test.mod");
        write_mod(&p, &Song::demo()).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        std::fs::remove_file(&p).ok();
        assert!(bytes.len() > 1084);
        assert_eq!(&bytes[1080..1084], b"8CHN");
        assert_eq!(bytes[950], 3); // demo order length
        let sample0_len = u16::from_be_bytes([bytes[20 + 22], bytes[20 + 23]]) as usize * 2;
        assert!(sample0_len > 100);
    }

    #[test]
    fn writes_valid_xm_and_it_headers() {
        let song = Song::demo();
        let xm_path = tmp("test.xm");
        write_xm(&xm_path, &song).unwrap();
        let xm = std::fs::read(&xm_path).unwrap();
        std::fs::remove_file(&xm_path).ok();
        assert!(xm.starts_with(b"Extended Module: "));
        assert_eq!(&xm[37..38], &[0x1A]);
        assert_eq!(&xm[58..60], &[0x04, 0x01]);
        assert_eq!(u16::from_le_bytes(xm[68..70].try_into().unwrap()) as usize, CHANNELS);
        let it_path = tmp("test.it");
        write_it(&it_path, &song).unwrap();
        let it = std::fs::read(&it_path).unwrap();
        std::fs::remove_file(&it_path).ok();
        assert!(it.starts_with(b"IMPM"));
        assert_eq!(&it[40..44], &[0x14, 0x02, 0x14, 0x02]);
    }

    #[test]
    fn project_roundtrip() {
        let p = tmp("test.json");
        save_project(&p, &Song::demo()).unwrap();
        let song = load_project(&p).unwrap();
        std::fs::remove_file(&p).ok();
        assert_eq!(song.title, "Neon Keygen");
        assert_eq!(song.order, vec![0, 1, 0]);
    }
}