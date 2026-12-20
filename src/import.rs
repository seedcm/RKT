//! Importers for RKT-supported formats: JSON, MOD (4/6/8CHN), XM, IT,
//! WAV, MP3 and VGM (embedded RKT project or external chip register stream).

use crate::export::load_project;
use crate::song::{
    Cell, CellNote, Effect, Instrument, Pattern, Song, MAX_ORDER, MAX_PATTERNS, CHANNELS, ROWS,
};
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileFormat {
    Json,
    Mod,
    Xm,
    It,
    Wav,
    Mp3,
    Vgm,
}

impl FileFormat {
    pub fn from_path(path: &Path) -> Option<Self> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "json" => Some(FileFormat::Json),
            "mod" => Some(FileFormat::Mod),
            "xm" => Some(FileFormat::Xm),
            "it" => Some(FileFormat::It),
            "wav" => Some(FileFormat::Wav),
            "mp3" => Some(FileFormat::Mp3),
            "vgm" => Some(FileFormat::Vgm),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FileFormat::Json => "JSON",
            FileFormat::Mod => "MOD",
            FileFormat::Xm => "XM",
            FileFormat::It => "IT",
            FileFormat::Wav => "WAV",
            FileFormat::Mp3 => "MP3",
            FileFormat::Vgm => "VGM",
        }
    }

}

pub struct Imported {
    pub song: Song,
    pub format: FileFormat,
    pub summary: String,
}

pub fn supported_formats_hint() -> &'static str {
    "JSON / MOD / XM / IT / WAV / MP3 / VGM"
}

pub fn import_file(path: &Path) -> Result<Imported, String> {
    let data = fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let format = FileFormat::from_path(path).ok_or_else(|| {
        format!(
            "unsupported format / 不支持的文件格式: {} (supported: {})",
            path.display(),
            supported_formats_hint()
        )
    })?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported")
        .to_string();
    let (mut song, details) = match format {
        FileFormat::Json => {
            let song = load_project(path)?;
            (song, "project".to_string())
        }
        FileFormat::Mod => import_mod(&data, &stem)?,
        FileFormat::Xm => import_xm(&data, &stem)?,
        FileFormat::It => import_it(&data, &stem)?,
        FileFormat::Wav => {
            let (pcm, rate) = parse_wav(&data)?;
            let secs = pcm.len() as f32 / rate.max(1) as f32;
            let song = song_from_sample(&stem, pcm, rate);
            (song, format!("{} Hz, {:.2}s sample", rate, secs))
        }
        FileFormat::Mp3 => {
            let (pcm, rate) = decode_mp3(path)?;
            let secs = pcm.len() as f32 / rate.max(1) as f32;
            let song = song_from_sample(&stem, pcm, rate);
            (song, format!("{} Hz, {:.2}s sample", rate, secs))
        }
        FileFormat::Vgm => import_vgm(&data, &stem)?,
    };
    song.clamp();
    Ok(Imported {
        song,
        format,
        summary: format!("{} ({details})", format.label()),
    })
}

fn clean_text(bytes: &[u8]) -> String {
    let text: String = bytes
        .iter()
        .map(|&b| if b == 0 { ' ' } else { b as char })
        .collect();
    text.trim_matches(|c: char| c == ' ' || c == '\0').to_string()
}

fn r_u16(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(o)?, *b.get(o + 1)?]))
}
fn r_u32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(o)?,
        *b.get(o + 1)?,
        *b.get(o + 2)?,
        *b.get(o + 3)?,
    ]))
}
fn eff_from_mod(code: u8, param: u8) -> Effect {
    match code {
        0 if param != 0 => Effect::Arpeggio(param),
        0 => Effect::None,
        1 => Effect::SlideUp(param),
        2 => Effect::SlideDown(param),
        4 => Effect::Vibrato(param),
        0x0A => Effect::VolumeSlide(param),
        _ => Effect::None,
    }
}

fn eff_from_it(code: u8, param: u8) -> Effect {
    match code {
        10 => Effect::Arpeggio(param),   // Jxx
        8 => Effect::Vibrato(param),     // Hxx
        6 => Effect::SlideUp(param),     // Fxx
        5 => Effect::SlideDown(param),   // Exx
        4 => Effect::VolumeSlide(param), // Dxy
        _ => Effect::None,
    }
}

// ---------------------------------------------------------------- MOD ----

fn import_mod(data: &[u8], stem: &str) -> Result<(Song, String), String> {
    if data.len() < 1084 {
        return Err("MOD: file too small".into());
    }
    let title = {
        let t = clean_text(&data[..20]);
        if t.is_empty() { stem.to_string() } else { t }
    };
    let magic = &data[1080..1084];
    let channels = match magic {
        b"M.K." | b"M!K!" | b"4CHN" | b"FLT4" => 4usize,
        b"6CHN" => 6,
        b"8CHN" | b"FLT8" | b"CD81" => 8,
        _ => {
            if magic[2] == b'C' && magic[3] == b'H' && magic[0].is_ascii_digit() && magic[1].is_ascii_digit() {
                ((magic[0] - b'0') as usize) * 10 + (magic[1] - b'0') as usize
            } else if magic[1] == b'C' && magic[2] == b'H' && magic[3] == b'N' && magic[0].is_ascii_digit() {
                (magic[0] - b'0') as usize
            } else {
                4
            }
        }
    };
    if channels == 0 || channels > 32 {
        return Err("MOD: unsupported channel count".into());
    }
    let song_len = (*data.get(950).unwrap_or(&1) as usize).clamp(1, 128);
    let mut orders: Vec<usize> = (0..song_len)
        .map(|i| *data.get(952 + i).unwrap_or(&0) as usize)
        .collect();
    let max_order = orders.iter().copied().max().unwrap_or(0);
    let pattern_count = (max_order + 1).min(MAX_PATTERNS);
    orders.truncate(MAX_ORDER);
    for o in &mut orders {
        *o = (*o).min(pattern_count.saturating_sub(1));
    }

    let sample_headers_start = 20usize;
    let mut sample_info: Vec<(String, u32, u8)> = Vec::new();
    for i in 0..31 {
        let off = sample_headers_start + i * 30;
        if off + 30 > data.len() {
            sample_info.push((String::new(), 0, 0));
            continue;
        }
        let name = clean_text(&data[off..off + 22]);
        let len_words = data
            .get(off + 22..off + 24)
            .map(|s| u16::from_be_bytes([s[0], s[1]]) as u32)
            .unwrap_or(0);
        let vol = data[off + 25];
        sample_info.push((name, len_words * 2, vol));
    }

    let pattern_data_start = 1084usize;
    let pattern_bytes = 64usize * channels * 4usize;
    let sample_data_start = pattern_data_start + pattern_count * pattern_bytes;
    let mut sample_cursor = sample_data_start;
    let mut inst_map: Vec<Option<usize>> = vec![None; 32];
    let mut instruments: Vec<Instrument> = Vec::new();
    for (i, (name, len, vol)) in sample_info.iter().enumerate() {
        if *len == 0 {
            continue;
        }
        let start = sample_cursor;
        let end = start.saturating_add(*len as usize);
        sample_cursor = end;
        if end > data.len() {
            continue;
        }
        let pcm: Vec<f32> = data[start..end]
            .iter()
            .map(|&b| b as i8 as f32 / 128.0)
            .collect();
        let inst_name = if name.is_empty() {
            format!("Sample {:02}", i + 1)
        } else {
            name.clone()
        };
        let mut inst = Instrument::sample(&inst_name, 8287, pcm);
        inst.volume = ((*vol as u32 * 15 + 32) / 64).clamp(1, 15) as u8;
        inst_map[i + 1] = Some(instruments.len());
        instruments.push(inst);
    }

    let mut patterns: Vec<Pattern> = Vec::new();
    for p_idx in 0..pattern_count {
        let mut pat = Pattern::empty();
        let p_start = pattern_data_start + p_idx * pattern_bytes;
        if p_start + pattern_bytes > data.len() {
            patterns.push(pat);
            continue;
        }
        for row in 0..ROWS {
            for ch in 0..CHANNELS.min(channels) {
                let off = p_start + (row * channels + ch) * 4;
                let b0 = data[off];
                let b1 = data[off + 1];
                let b2 = data[off + 2];
                let b3 = data[off + 3];
                let period = (((b0 & 0x0f) as u16) << 8) | b1 as u16;
                let sample_num = ((b0 & 0xf0) | (b2 >> 4)) as usize;
                let eff_code = b2 & 0x0f;
                let mut cell = Cell::default();
                if period > 0 {
                    let semis = 12.0_f32 * (428.0_f32 / period as f32).log2();
                    let midi = (60.0 + semis).round().clamp(0.0, 119.0) as u8;
                    cell.note = CellNote::Note(midi);
                    if let Some(Some(new_idx)) = inst_map.get(sample_num) {
                        cell.inst = Some(*new_idx as u8);
                    }
                } else if sample_num > 0 {
                    if let Some(Some(new_idx)) = inst_map.get(sample_num) {
                        cell.inst = Some(*new_idx as u8);
                    }
                }
                cell.effect = eff_from_mod(eff_code, b3);
                if row < pat.rows.len() && ch < pat.rows[row].len() {
                    pat.rows[row][ch] = cell;
                }
            }
        }
        patterns.push(pat);
    }
    if patterns.is_empty() {
        patterns.push(Pattern::empty());
    }
    let order = if orders.is_empty() { vec![0] } else { orders };
    let inst_count = instruments.len();
    let song = Song {
        title,
        bpm: 125,
        speed: 6,
        loop_song: true,
        instruments,
        patterns,
        order,
        sections: Vec::new(),
        global_engine: None,
        channel_engines: [None; crate::song::CHANNELS],
        channel_muted: [false; crate::song::CHANNELS],
    };
    Ok((
        song,
        format!("{} channels, {} samples, {} patterns", channels, inst_count, pattern_count),
    ))
}

// ---------------------------------------------------------------- XM ----

fn import_xm(data: &[u8], stem: &str) -> Result<(Song, String), String> {
    if data.len() < 80 || !data.starts_with(b"Extended Module: ") {
        return Err("XM: invalid header".into());
    }
    let title = {
        let t = clean_text(&data[17..37]);
        if t.is_empty() { stem.to_string() } else { t }
    };
    let header_size = r_u32(data, 60).unwrap_or(276) as usize;
    let order_len = r_u16(data, 64).unwrap_or(1) as usize;
    let channels = (r_u16(data, 68).unwrap_or(4) as usize).clamp(1, 32);
    let n_patterns = r_u16(data, 70).unwrap_or(1) as usize;
    let n_instruments = r_u16(data, 72).unwrap_or(0) as usize;
    let speed = r_u16(data, 76).unwrap_or(6).clamp(1, 16);
    let bpm = r_u16(data, 78).unwrap_or(125).clamp(40, 300);
    let mut orders: Vec<usize> = Vec::new();
    for i in 0..order_len {
        if let Some(&slot) = data.get(80 + i) {
            orders.push(slot as usize);
        }
    }
    orders.truncate(MAX_ORDER);
    if orders.is_empty() {
        orders.push(0);
    }

    let mut pos = 60usize.saturating_add(header_size);
    let mut patterns: Vec<Pattern> = Vec::new();
    for pi in 0..n_patterns {
        if pos + 9 > data.len() {
            break;
        }
        let packed_len = r_u32(data, pos).unwrap_or(0) as usize;
        let rows = r_u16(data, pos + 5).unwrap_or(64) as usize;
        let packed_size = r_u16(data, pos + 7).unwrap_or(0) as usize;
        pos += 9;
        if pos + packed_size > data.len() {
            break;
        }
        let packed = &data[pos..pos + packed_size];
        pos += packed_size;
        let _ = packed_len;
        if pi >= MAX_PATTERNS {
            continue;
        }
        let mut pat = Pattern::empty();
        let mut p = 0usize;
        let max_rows = rows.min(ROWS);
        for row in 0..max_rows {
            for ch in 0..channels {
                if p >= packed.len() {
                    break;
                }
                let b = packed[p];
                p += 1;
                let mut note = 0u8;
                let mut inst = 0u8;
                let mut fx = 0u8;
                let mut param = 0u8;
                if b & 0x80 != 0 {
                    let flags = b & 0x7f;
                    if flags & 1 != 0 {
                        if p < packed.len() { note = packed[p]; p += 1; }
                    }
                    if flags & 2 != 0 {
                        if p < packed.len() { inst = packed[p]; p += 1; }
                    }
                    if flags & 4 != 0 {
                        if p < packed.len() { p += 1; }
                    }
                    if flags & 8 != 0 {
                        if p < packed.len() { fx = packed[p]; p += 1; }
                    }
                    if flags & 16 != 0 {
                        if p < packed.len() { param = packed[p]; p += 1; }
                    }
                } else {
                    note = b;
                    if p < packed.len() { inst = packed[p]; p += 1; }
                    if p < packed.len() { p += 1; }
                    if p < packed.len() { fx = packed[p]; p += 1; }
                    if p < packed.len() { param = packed[p]; p += 1; }
                }
                if ch >= CHANNELS || row >= pat.rows.len() {
                    continue;
                }
                let mut cell = Cell::default();
                match note {
                    0 => {}
                    97 => cell.note = CellNote::Off,
                    1..=96 => cell.note = CellNote::Note((note + 11).min(119)),
                    _ => {}
                }
                if inst > 0 {
                    cell.inst = Some((inst - 1).min(254));
                }
                cell.effect = eff_from_mod(fx, param);
                pat.rows[row][ch] = cell;
            }
            if p >= packed.len() {
                break;
            }
        }
        patterns.push(pat);
    }
    if patterns.is_empty() {
        patterns.push(Pattern::empty());
    }
    for o in &mut orders {
        *o = (*o).min(patterns.len().saturating_sub(1));
    }

    let mut instruments: Vec<Instrument> = Vec::new();
    for i in 0..n_instruments.min(128) {
        if pos + 4 > data.len() {
            break;
        }
        let inst_size = r_u32(data, pos).unwrap_or(0) as usize;
        if inst_size == 0 {
            pos += 4;
            continue;
        }
        if pos + inst_size > data.len() {
            break;
        }
        let name_raw = clean_text(&data[pos + 4..pos + 26.min(inst_size)]);
        let name = if name_raw.is_empty() { format!("XM Inst {:02}", i + 1) } else { name_raw };
        let num_samples = if inst_size >= 29 { r_u16(data, pos + 27).unwrap_or(0) as usize } else { 0 };
        let sample_header_size = if inst_size >= 33 { r_u32(data, pos + 29).unwrap_or(40) as usize } else { 40 };
        let samples_headers_start = pos + inst_size;
        let headers_bytes = num_samples.saturating_mul(sample_header_size);
        let mut data_start = samples_headers_start.saturating_add(headers_bytes);
        let mut first_pcm: Option<(Vec<f32>, u32, u8, String)> = None;
        let mut total_data = 0usize;
        for si in 0..num_samples {
            let hoff = samples_headers_start + si * sample_header_size;
            if hoff + sample_header_size.min(40) > data.len() || sample_header_size < 40 {
                break;
            }
            let length = r_u32(data, hoff).unwrap_or(0) as usize;
            let vol = data[hoff + 12];
            let stype = data[hoff + 14];
            let rel_note = data[hoff + 16] as i8;
            let sname = clean_text(&data[hoff + 18..hoff + 40]);
            if si == 0 && length > 0 {
                let s_start = data_start;
                let s_end = s_start.saturating_add(length).min(data.len());
                if s_start < s_end {
                    let is_16 = stype & 0x10 != 0;
                    let pcm = if is_16 {
                        let mut old = 0i16;
                        let mut out = Vec::with_capacity((s_end - s_start) / 2);
                        let mut p = s_start;
                        while p + 2 <= s_end {
                            let d = i16::from_le_bytes([data[p], data[p + 1]]);
                            old = old.wrapping_add(d);
                            out.push(old as f32 / 32768.0);
                            p += 2;
                        }
                        out
                    } else {
                        let mut old = 0i8;
                        let mut out = Vec::with_capacity(s_end - s_start);
                        for &b in &data[s_start..s_end] {
                            old = old.wrapping_add(b as i8);
                            out.push(old as f32 / 128.0);
                        }
                        out
                    };
                    let rate = (8363.0f32 * 2.0_f32.powf(rel_note as f32 / 12.0)).round().max(1.0) as u32;
                    first_pcm = Some((pcm, rate, vol, sname));
                }
            }
            total_data = total_data.saturating_add(length);
        }
        let inst = if let Some((pcm, rate, vol, sname)) = first_pcm {
            let mut ins = Instrument::sample(&if sname.is_empty() { name } else { sname }, rate, pcm);
            ins.volume = ((vol as u32 * 15 + 32) / 64).clamp(1, 15) as u8;
            ins
        } else {
            Instrument::new(&name, crate::song::SynthType::Pulse)
        };
        instruments.push(inst);
        data_start = data_start.saturating_add(total_data);
        pos = data_start;
        if pos > data.len() {
            break;
        }
    }
    if instruments.is_empty() {
        instruments = crate::song::default_instruments();
    }
    let order = if orders.is_empty() { vec![0] } else { orders };
    let song = Song {
        title,
        bpm,
        speed,
        loop_song: true,
        instruments,
        patterns,
        order,
        sections: Vec::new(),
        global_engine: None,
        channel_engines: [None; crate::song::CHANNELS],
        channel_muted: [false; crate::song::CHANNELS],
    };
    Ok((song, format!("{} channels, {} instruments, {} patterns", channels, n_instruments, n_patterns)))
}

// ---------------------------------------------------------------- IT ----

fn import_it(data: &[u8], stem: &str) -> Result<(Song, String), String> {
    if data.len() < 192 || !data.starts_with(b"IMPM") {
        return Err("IT: invalid header".into());
    }
    let title = {
        let t = clean_text(&data[4..30]);
        if t.is_empty() { stem.to_string() } else { t }
    };
    let order_len = r_u16(data, 32).unwrap_or(1) as usize;
    let ins_count = r_u16(data, 34).unwrap_or(0) as usize;
    let smp_count = r_u16(data, 36).unwrap_or(0) as usize;
    let pat_count = r_u16(data, 38).unwrap_or(1) as usize;
    let flags = r_u16(data, 44).unwrap_or(0);
    let speed = (*data.get(50).unwrap_or(&6)).clamp(1, 16) as u16;
    let bpm = (*data.get(51).unwrap_or(&125)).clamp(40, 255) as u16;
    let instrument_mode = flags & 4 != 0 && ins_count > 0;

    let orders_raw = data.get(192..192 + order_len).unwrap_or(&[]);
    let mut orders: Vec<usize> = orders_raw
        .iter()
        .copied()
        .filter(|&o| o != 0xFF)
        .map(|o| o as usize)
        .take(MAX_ORDER)
        .collect();
    if orders.is_empty() {
        orders.push(0);
    }

    let ins_offsets_pos = 192 + order_len;
    let smp_offsets_pos = ins_offsets_pos + ins_count * 4;
    let pat_offsets_pos = smp_offsets_pos + smp_count * 4;

    let mut instruments: Vec<Instrument> = Vec::new();
    let mut sample_map: Vec<Option<usize>> = vec![None; smp_count];
    for si in 0..smp_count {
        let Some(off) = r_u32(data, smp_offsets_pos + si * 4).map(|v| v as usize) else {
            break;
        };
        if off + 76 > data.len() || &data[off..off + 4] != b"IMPS" {
            continue;
        }
        let flg = data[off + 18];
        let vol = data[off + 19];
        let sname = clean_text(&data[off + 20..off + 46]);
        let cvt = data[off + 46];
        let length = r_u32(data, off + 48).unwrap_or(0) as usize;
        let c5speed = r_u32(data, off + 60).unwrap_or(8363).max(1);
        let ptr = r_u32(data, off + 72).unwrap_or(0) as usize;
        if length == 0 || ptr >= data.len() {
            continue;
        }
        let is_16 = flg & 2 != 0;
        let stereo = flg & 4 != 0;
        let bytes_per = if is_16 { 2 } else { 1 };
        let total_bytes = length.saturating_mul(bytes_per).saturating_mul(if stereo { 2 } else { 1 });
        let end = ptr.saturating_add(total_bytes).min(data.len());
        if ptr >= end {
            continue;
        }
        let signed = cvt & 1 != 0;
        let mut pcm = Vec::with_capacity(length);
        if is_16 {
            let mut p = ptr;
            let mut i = 0usize;
            while i < length && p + 2 <= end {
                let raw = i16::from_le_bytes([data[p], data[p + 1]]);
                let v = if signed {
                    raw as f32 / 32768.0
                } else {
                    (raw as u16 as f32 - 32768.0) / 32768.0
                };
                pcm.push(v);
                p += if stereo { 4 } else { 2 };
                i += 1;
            }
        } else {
            let mut p = ptr;
            let mut i = 0usize;
            while i < length && p < end {
                let b = data[p];
                let v = if signed {
                    b as i8 as f32 / 128.0
                } else {
                    (b as f32 - 128.0) / 128.0
                };
                pcm.push(v);
                p += if stereo { 2 } else { 1 };
                i += 1;
            }
        }
        let inst_name = if sname.is_empty() { format!("IT Sample {:02}", si + 1) } else { sname };
        let mut inst = Instrument::sample(&inst_name, c5speed, pcm);
        inst.volume = ((vol as u32 * 15 + 32) / 64).clamp(1, 15) as u8;
        sample_map[si] = Some(instruments.len());
        instruments.push(inst);
    }
    let first_sample_idx = sample_map.iter().find_map(|m| *m);
    let mut inst_map: Vec<Option<usize>> = vec![None; smp_count.max(ins_count)];
    if instrument_mode {
        for (i, slot) in inst_map.iter_mut().enumerate().take(ins_count) {
            *slot = if i < sample_map.len() && sample_map[i].is_some() {
                sample_map[i]
            } else {
                first_sample_idx
            };
        }
    } else {
        for (i, slot) in inst_map.iter_mut().enumerate().take(smp_count) {
            *slot = sample_map[i];
        }
    }

    let mut patterns: Vec<Pattern> = Vec::new();
    for pi in 0..pat_count.min(MAX_PATTERNS) {
        let Some(off) = r_u32(data, pat_offsets_pos + pi * 4).map(|v| v as usize) else {
            break;
        };
        if off + 8 > data.len() {
            patterns.push(Pattern::empty());
            continue;
        }
        let packed_len = r_u16(data, off).unwrap_or(0) as usize;
        let rows = r_u16(data, off + 2).unwrap_or(64) as usize;
        let dstart = off + 8;
        let dend = dstart.saturating_add(packed_len).min(data.len());
        let mut pat = Pattern::empty();
        let mut p = dstart;
        let mut row = 0usize;
        let mut masks = [0u8; 64];
        let mut last_note = [0u8; 64];
        let mut last_inst = [0u8; 64];
        let max_rows = rows.min(ROWS);
        while p < dend && row < max_rows {
            let chvar = data[p];
            p += 1;
            if chvar == 0 {
                row += 1;
                continue;
            }
            let ch = ((chvar - 1) & 63) as usize;
            let mask = if chvar & 128 != 0 {
                if p >= dend { break; }
                let m = data[p];
                p += 1;
                masks[ch] = m;
                m
            } else {
                masks[ch]
            };
            let mut note_val: Option<u8> = None;
            let mut inst_val: Option<u8> = None;
            let mut cmd_val = 0u8;
            let mut param_val = 0u8;
            if mask & 1 != 0 {
                if p < dend {
                    note_val = Some(data[p]);
                    p += 1;
                }
            }
            if mask & 2 != 0 {
                if p < dend {
                    inst_val = Some(data[p]);
                    p += 1;
                }
            }
            if mask & 4 != 0 {
                if p < dend { p += 1; }
            }
            if mask & 8 != 0 {
                if p < dend { cmd_val = data[p]; p += 1; }
                if p < dend { param_val = data[p]; p += 1; }
            }
            if mask & 16 != 0 {
                note_val = Some(last_note[ch]);
            }
            if mask & 32 != 0 {
                inst_val = Some(last_inst[ch]);
            }
            if let Some(n) = note_val {
                last_note[ch] = n;
            }
            if let Some(i) = inst_val {
                last_inst[ch] = i;
            }
            if ch >= CHANNELS || row >= pat.rows.len() {
                continue;
            }
            let mut cell = Cell::default();
            if let Some(n) = note_val {
                cell.note = match n {
                    255 | 254 => CellNote::Off,
                    0..=119 => CellNote::Note(n),
                    _ => CellNote::Empty,
                };
            }
            if let Some(i) = inst_val {
                if i >= 1 {
                    if let Some(Some(new_idx)) = inst_map.get(i as usize - 1) {
                        cell.inst = Some((*new_idx).min(254) as u8);
                    }
                }
            }
            cell.effect = eff_from_it(cmd_val, param_val);
            pat.rows[row][ch] = cell;
        }
        patterns.push(pat);
    }
    if patterns.is_empty() {
        patterns.push(Pattern::empty());
    }
    for o in &mut orders {
        *o = (*o).min(patterns.len().saturating_sub(1));
    }
    if instruments.is_empty() {
        instruments = crate::song::default_instruments();
    }
    let song = Song {
        title,
        bpm,
        speed,
        loop_song: true,
        instruments,
        patterns,
        order: orders,
        sections: Vec::new(),
        global_engine: None,
        channel_engines: [None; crate::song::CHANNELS],
        channel_muted: [false; crate::song::CHANNELS],
    };
    Ok((song, format!("{} samples, {} patterns", smp_count, pat_count)))
}

// ---------------------------------------------------------------- WAV ----

fn parse_wav(data: &[u8]) -> Result<(Vec<f32>, u32), String> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err("WAV: invalid header".into());
    }
    let mut pos = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut pcm_chunk: Option<&[u8]> = None;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = r_u32(data, pos + 4).unwrap_or(0) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(data.len());
        if body_start > data.len() {
            break;
        }
        if id == b"fmt " && body_end - body_start >= 16 {
            let b = &data[body_start..body_end];
            let format = r_u16(b, 0).unwrap_or(0);
            let channels = r_u16(b, 2).unwrap_or(1);
            let rate = r_u32(b, 4).unwrap_or(44100);
            let bits = r_u16(b, 14).unwrap_or(16);
            fmt = Some((format, channels, rate, bits));
        } else if id == b"data" {
            pcm_chunk = Some(&data[body_start..body_end]);
        }
        pos = body_start.saturating_add(size).saturating_add(size & 1);
        if pos < body_start {
            break;
        }
    }
    let (format, channels_u16, rate, bits) = fmt.ok_or_else(|| "WAV: missing fmt chunk".to_string())?;
    let chunk = pcm_chunk.ok_or_else(|| "WAV: missing data chunk".to_string())?;
    let channels = channels_u16.max(1) as usize;
    if format != 1 && format != 3 {
        return Err(format!("WAV: unsupported format tag {format}"));
    }
    let bytes_per = match (format, bits) {
        (1, 8) => 1usize,
        (1, 16) | (3, 16) => 2,
        (1, 24) => 3,
        (1, 32) | (3, 32) => 4,
        _ => return Err(format!("WAV: unsupported bit depth {bits}")),
    };
    let frame_bytes = bytes_per * channels;
    if frame_bytes == 0 {
        return Err("WAV: empty frame size".into());
    }
    let max_frames = (rate as usize).saturating_mul(300);
    let frames = (chunk.len() / frame_bytes).min(max_frames);
    let mut out = Vec::with_capacity(frames);
    for f in 0..frames {
        let frame_start = f * frame_bytes;
        let mut sum = 0.0f32;
        for c in 0..channels {
            let o = frame_start + c * bytes_per;
            let v = match (format, bits) {
                (3, 32) => f32::from_le_bytes([chunk[o], chunk[o + 1], chunk[o + 2], chunk[o + 3]]),
                (1, 8) => (chunk[o] as f32 - 128.0) / 128.0,
                (1, 16) => i16::from_le_bytes([chunk[o], chunk[o + 1]]) as f32 / 32768.0,
                (1, 24) => {
                    let raw = ((chunk[o] as i32) << 8 | (chunk[o + 1] as i32) << 16 | (chunk[o + 2] as i32) << 24) >> 8;
                    raw as f32 / 8388608.0
                }
                (1, 32) => {
                    i32::from_le_bytes([chunk[o], chunk[o + 1], chunk[o + 2], chunk[o + 3]]) as f32
                        / 2147483648.0
                }
                _ => 0.0,
            };
            sum += v;
        }
        out.push((sum / channels as f32).clamp(-1.0, 1.0));
    }
    if out.is_empty() {
        return Err("WAV: no audio frames".into());
    }
    Ok((out, rate.max(1)))
}

fn decode_mp3(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let tmp = std::env::temp_dir().join(format!(
        "rkt-import-{}-{}.wav",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let out = Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        .args(["-ac", "1", "-ar", "44100", "-f", "wav"])
        .arg(&tmp)
        .output();
    let result = match out {
        Ok(o) if o.status.success() => {
            let bytes = fs::read(&tmp).map_err(|e| format!("MP3: cannot read decoded WAV: {e}"))?;
            parse_wav(&bytes)
        }
        Ok(o) => Err(format!("MP3 decode failed (ffmpeg): {}", String::from_utf8_lossy(&o.stderr))),
        Err(e) => Err(format!("MP3 decode needs ffmpeg: {e}")),
    };
    let _ = fs::remove_file(&tmp);
    result
}

fn song_from_sample(title: &str, samples: Vec<f32>, sample_rate: u32) -> Song {
    let sr = sample_rate.max(1);
    let max_len = (sr as usize).saturating_mul(300);
    let mut pcm = samples;
    if pcm.len() > max_len {
        pcm.truncate(max_len);
    }
    let duration = pcm.len() as f64 / sr as f64;
    let mut best = (f64::INFINITY, 1usize, 1u16, 40u16);
    for orders in 1..=MAX_ORDER {
        for speed in 1..=16u16 {
            for bpm in 40..=300u16 {
                let total = orders as f64 * 64.0 * speed as f64 * 2.5 / bpm as f64;
                if total + 0.0001 >= duration {
                    let excess = total - duration;
                    if excess < best.0 {
                        best = (excess, orders, speed, bpm);
                    }
                }
            }
        }
        if best.0 < 0.01 {
            break;
        }
    }
    let (_, orders, speed, bpm) = if best.0.is_finite() {
        best
    } else {
        (0.0, MAX_ORDER, 16, 40)
    };
    let mut song = Song::new();
    song.title = title.to_string();
    song.bpm = bpm;
    song.speed = speed;
    song.loop_song = false;
    song.instruments = vec![Instrument::sample(title, sr, pcm)];
    song.patterns = vec![Pattern::empty(), Pattern::empty()];
    song.patterns[0].rows[0][0].note = CellNote::Note(60);
    song.patterns[0].rows[0][0].inst = Some(0);
    let mut order = vec![0usize];
    for _ in 1..orders {
        order.push(1);
    }
    song.order = order;
    song
}

// ---------------------------------------------------------------- VGM ----

fn import_vgm(data: &[u8], stem: &str) -> Result<(Song, String), String> {
    if data.len() < 0x40 || &data[0..4] != b"Vgm " {
        return Err("VGM: invalid header".into());
    }
    let data_off = r_u32(data, 0x34).unwrap_or(0) as usize;
    let mut p = if data_off == 0 { 0x40 } else { 0x34 + data_off };
    while p + 7 <= data.len() {
        if data[p] == 0x67 && data[p + 1] == 0x66 {
            let typ = data[p + 2];
            let size = r_u32(data, p + 3).unwrap_or(0) as usize;
            let payload_start = p + 7;
            let payload_end = payload_start.saturating_add(size).min(data.len());
            if payload_start <= data.len() && typ == 0x3f && payload_start < payload_end {
                let payload = &data[payload_start..payload_end];
                if payload.starts_with(b"RKT1") {
                    let song: Song = serde_json::from_slice(&payload[4..])
                        .map_err(|e| format!("VGM: invalid embedded project: {e}"))?;
                    return Ok((song, "embedded RKT project".into()));
                }
            }
            p = payload_start.saturating_add(size);
        } else {
            break;
        }
    }
    crate::vgm_import::import_external_vgm(data, stem)
}

// ------------------------------------------------------------- tests ----

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{write_it, write_mod, write_wav, write_xm};
    use crate::vgm::write_vgm;
    use std::path::PathBuf;

    fn tmp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rkt-import-{}-{name}", std::process::id()))
    }

    #[test]
    fn imports_own_exported_formats() {
        let song = Song::demo();
        for (ext, writer) in [
            ("mod", 0usize),
            ("xm", 1),
            ("it", 2),
            ("vgm", 3),
        ] {
            let p = tmp(&format!("roundtrip.{ext}"));
            match writer {
                0 => write_mod(&p, &song).unwrap(),
                1 => write_xm(&p, &song).unwrap(),
                2 => write_it(&p, &song).unwrap(),
                _ => write_vgm(&p, &song).unwrap(),
            }
            let imp = import_file(&p).unwrap();
            std::fs::remove_file(&p).ok();
            assert_eq!(imp.format.label(), ext.to_ascii_uppercase());
            assert!(!imp.song.patterns.is_empty());
            assert!(!imp.song.instruments.is_empty());
            let notes = imp.song.patterns[0]
                .rows
                .iter()
                .flatten()
                .filter(|c| matches!(c.note, CellNote::Note(_)))
                .count();
            assert!(notes > 0, "{ext} import had no notes");
            if ext != "vgm" {
                assert!(imp.song.instruments.iter().any(|i| !i.sample.is_empty()), "{ext} had no sample data");
            }
        }
    }

    fn strip_embedded_vgm_project(data: &[u8]) -> Vec<u8> {
        let data_off = r_u32(data, 0x34).unwrap_or(0) as usize;
        let start = if data_off == 0 { 0x40 } else { 0x34 + data_off };
        assert_eq!(data[start], 0x67, "expected data block at stream start");
        assert_eq!(data[start + 1], 0x66);
        let size = r_u32(data, start + 3).unwrap() as usize;
        let stream_start = start + 7 + size;
        let mut out = data[..start].to_vec();
        out.extend_from_slice(&data[stream_start..]);
        out
    }

    #[test]
    fn imports_external_vgm_register_stream_into_editable_song() {
        let song = Song::demo();
        let raw_path = tmp("external-full.vgm");
        let ext_path = tmp("external.vgm");
        write_vgm(&raw_path, &song).unwrap();
        let raw = std::fs::read(&raw_path).unwrap();
        std::fs::remove_file(&raw_path).ok();
        let external = strip_embedded_vgm_project(&raw);
        std::fs::write(&ext_path, external).unwrap();
        let imp = import_file(&ext_path).unwrap();
        std::fs::remove_file(&ext_path).ok();
        assert_eq!(imp.format, FileFormat::Vgm);
        assert!(imp.summary.contains("external VGM conversion"), "{}", imp.summary);
        assert!(!imp.song.patterns.is_empty());
        assert!(!imp.song.instruments.is_empty());
        let notes = imp.song.patterns.iter().flat_map(|p| p.rows.iter()).flatten()
            .filter(|c| matches!(c.note, CellNote::Note(_))).count();
        assert!(notes > 0, "external VGM should produce editable notes");
        assert!(imp.song.bpm == 120 && imp.song.speed == 4);
    }

    #[test]
    fn imported_mod_xm_it_json_vgm_are_editable_and_exportable() {
        use crate::export::save_project;
        let demo = Song::demo();
        let cases = [
            ("mod", 0usize),
            ("xm", 1),
            ("it", 2),
            ("vgm", 3),
            ("json", 4),
        ];
        for (ext, writer) in cases {
            let src = tmp(&format!("edit-src.{ext}"));
            match writer {
                0 => write_mod(&src, &demo).unwrap(),
                1 => write_xm(&src, &demo).unwrap(),
                2 => write_it(&src, &demo).unwrap(),
                3 => write_vgm(&src, &demo).unwrap(),
                _ => save_project(&src, &demo).unwrap(),
            }
            let mut imp = import_file(&src).unwrap();
            assert_eq!(imp.format.label(), ext.to_ascii_uppercase());
            // Edit notes/effects/parameters after importing, then save JSON.
            let cell = &mut imp.song.patterns[0].rows[0][0];
            cell.note = CellNote::Note(72);
            cell.inst = Some(0);
            cell.effect = Effect::Arpeggio(0x37);
            imp.song.bpm = 140;
            imp.song.title = format!("Edited {ext}");
            let edited_json = tmp(&format!("edit-out-{ext}.json"));
            save_project(&edited_json, &imp.song).unwrap();
            let reloaded = import_file(&edited_json).unwrap().song;
            std::fs::remove_file(&edited_json).ok();
            let c = &reloaded.patterns[0].rows[0][0];
            assert!(matches!(c.note, CellNote::Note(72)), "{ext} edit note lost");
            assert_eq!(c.effect, Effect::Arpeggio(0x37), "{ext} edit effect lost");
            assert_eq!(reloaded.bpm, 140, "{ext} edit bpm lost");
            assert_eq!(reloaded.title, format!("Edited {ext}"));
            // Export back to the same format and re-import to verify adapter works.
            let out = tmp(&format!("edit-out-{ext}.{ext}"));
            match writer {
                0 => write_mod(&out, &reloaded).unwrap(),
                1 => write_xm(&out, &reloaded).unwrap(),
                2 => write_it(&out, &reloaded).unwrap(),
                3 => write_vgm(&out, &reloaded).unwrap(),
                _ => save_project(&out, &reloaded).unwrap(),
            }
            let again = import_file(&out).unwrap();
            std::fs::remove_file(&out).ok();
            std::fs::remove_file(&src).ok();
            assert!(!again.song.patterns.is_empty(), "{ext} re-import empty");
            assert!(!again.song.instruments.is_empty(), "{ext} re-import no instruments");
            assert!(again.song.patterns[0].rows.iter().flatten()
                .any(|c| matches!(c.note, CellNote::Note(_))), "{ext} re-import no notes");
        }
    }

    #[test]
    fn imports_wav_as_sample_song() {
        let song = Song::demo();
        let p = tmp("sample.wav");
        write_wav(&p, &song).unwrap();
        let imp = import_file(&p).unwrap();
        std::fs::remove_file(&p).ok();
        assert_eq!(imp.format, FileFormat::Wav);
        assert!(imp.song.instruments[0].sample.len() > 1000);
        assert!(matches!(imp.song.patterns[0].rows[0][0].note, CellNote::Note(60)));
    }
}