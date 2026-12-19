//! Real-time playback thread. Streams raw PCM to the system audio player
//! (paplay / pw-play / aplay) and feeds the oscilloscope ring buffer even when
//! no audio backend is available.

use crate::song::{Effect, Instrument, Song, CHANNELS};
use crate::synth::{Channel, PlayInfo, Renderer, PANS, DEFAULT_SAMPLE_RATE};
use std::collections::VecDeque;
use std::io::Write;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const SCOPE_CAP: usize = 2048;
pub const CHANNEL_SCOPE_CAP: usize = 1024;

pub struct SharedState {
    pub scope: VecDeque<f32>,
    pub scope_channels: [VecDeque<f32>; CHANNELS],
    pub active_channels: [bool; CHANNELS],
    pub info: PlayInfo,
    pub audio_status: String,
}

impl Default for SharedState {
    fn default() -> Self {
        SharedState {
            scope: VecDeque::new(),
            scope_channels: std::array::from_fn(|_| VecDeque::new()),
            active_channels: [false; CHANNELS],
            info: PlayInfo::default(),
            audio_status: String::new(),
        }
    }
}

struct PreviewVoice {
    channel: Channel,
    channel_idx: usize,
    elapsed: usize,
    hold: usize,
    released: bool,
}

pub struct AudioCore {
    song: Song,
    sample_rate: f32,
    renderer: Option<Renderer>,
    playing: bool,
    previews: Vec<PreviewVoice>,
    last_info: PlayInfo,
}

impl AudioCore {
    pub fn new(song: Song, sample_rate: f32) -> Self {
        AudioCore {
            song,
            sample_rate,
            renderer: None,
            playing: false,
            previews: Vec::new(),
            last_info: PlayInfo::default(),
        }
    }

    pub fn preview_note(&mut self, midi: u8, inst: Instrument, channel_idx: usize) {
        self.preview_notes(vec![(channel_idx, midi, inst, Effect::None)]);
    }

    pub fn preview_notes(&mut self, notes: Vec<(usize, u8, Instrument, Effect)>) {
        let hold = (self.sample_rate * 0.32) as usize;
        self.previews = notes
            .into_iter()
            .map(|(channel_idx, midi, inst, effect)| {
                let mut channel = Channel::default();
                channel.trigger(midi, inst, effect);
                PreviewVoice {
                    channel,
                    channel_idx: channel_idx % CHANNELS,
                    elapsed: 0,
                    hold,
                    released: false,
                }
            })
            .collect();
    }

    #[allow(dead_code)]
    pub fn play(&mut self, start_order: usize, start_row: usize) {
        self.play_with_loop(start_order, start_row, None);
    }

    pub fn play_with_loop(
        &mut self,
        start_order: usize,
        start_row: usize,
        row_loop: Option<(usize, usize, usize)>,
    ) {
        let mut r = Renderer::new(
            self.song.clone(),
            self.sample_rate,
            start_order,
            start_row,
            self.song.loop_song,
        );
        r.set_row_loop(row_loop);
        self.last_info = r.info();
        self.last_info.playing = true;
        self.last_info.finished = false;
        self.renderer = Some(r);
        self.playing = true;
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.renderer = None;
        self.last_info.playing = false;
    }

    pub fn update_song(&mut self, mut song: Song) {
        song.clamp();
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.replace_song(song.clone());
            renderer.loop_song = song.loop_song;
        }
        self.song = song;
    }

    pub fn info(&self) -> PlayInfo {
        self.last_info
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Render one block of frames into reusable buffers. Returns the latest info.
    pub fn render_block(
        &mut self,
        frames: usize,
        stereo: &mut Vec<(f32, f32)>,
        mono: &mut Vec<f32>,
        channel_mono: &mut [Vec<f32>; CHANNELS],
        active_out: &mut [bool; CHANNELS],
    ) -> PlayInfo {
        stereo.clear();
        mono.clear();
        for buf in channel_mono.iter_mut() {
            buf.clear();
        }
        *active_out = [false; CHANNELS];
        if !self.playing && self.previews.is_empty() {
            return self.last_info;
        }
        let mut finished = false;
        if self.playing {
            if let Some(renderer) = self.renderer.as_mut() {
                for _ in 0..frames {
                    if renderer.is_finished() {
                        finished = true;
                        break;
                    }
                    let frame = renderer.next_frame_detailed();
                    stereo.push((frame.left, frame.right));
                    mono.push((frame.left + frame.right) * 0.5);
                    for i in 0..CHANNELS {
                        channel_mono[i].push(frame.channels[i]);
                        active_out[i] = frame.active[i];
                    }
                }
                let mut info = renderer.info();
                if renderer.is_finished() {
                    finished = true;
                    info.finished = true;
                    info.playing = false;
                }
                self.last_info = info;
            } else {
                finished = true;
            }
            if finished {
                self.playing = false;
                self.renderer = None;
                self.last_info.playing = false;
                self.last_info.finished = true;
            }
        }
        if !self.previews.is_empty() {
            let sr = self.sample_rate;
            let mut keep = Vec::with_capacity(self.previews.len());
            for mut pv in self.previews.drain(..) {
                let mut alive = true;
                let mut block_idx = 0usize;
                while block_idx < frames {
                    if !pv.released && pv.elapsed >= pv.hold {
                        pv.channel.note_off();
                        pv.released = true;
                    }
                    let s = pv.channel.next_sample(sr);
                    let idx = block_idx;
                    let (pl, pr) = PANS[pv.channel_idx % PANS.len()];
                    let l = s * pl;
                    let r = s * pr;
                    if idx < stereo.len() {
                        stereo[idx].0 = (stereo[idx].0 + l).clamp(-1.0, 1.0);
                        stereo[idx].1 = (stereo[idx].1 + r).clamp(-1.0, 1.0);
                        mono[idx] = (mono[idx] + s * 0.5).clamp(-1.0, 1.0);
                        if pv.channel_idx < CHANNELS && idx < channel_mono[pv.channel_idx].len() {
                            channel_mono[pv.channel_idx][idx] += s;
                        }
                    } else {
                        stereo.push((l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0)));
                        mono.push((s * 0.5).clamp(-1.0, 1.0));
                        for i in 0..CHANNELS {
                            let val = if i == pv.channel_idx { s } else { 0.0 };
                            if channel_mono[i].len() <= idx {
                                channel_mono[i].push(val);
                            } else if i == pv.channel_idx {
                                channel_mono[i][idx] += s;
                            }
                        }
                    }
                    if pv.channel_idx < CHANNELS && idx < active_out.len() {
                        active_out[pv.channel_idx] = true;
                    }
                    pv.elapsed += 1;
                    block_idx += 1;
                    if !pv.channel.is_active() {
                        alive = false;
                        break;
                    }
                }
                if alive {
                    keep.push(pv);
                }
            }
            self.previews = keep;
        }
        self.last_info
    }
}

struct AudioSink {
    name: String,
    child: Child,
    stdin: ChildStdin,
    bytes: Vec<u8>,
}

impl AudioSink {
    fn write_stereo(&mut self, stereo: &[(f32, f32)]) -> Result<(), String> {
        self.bytes.clear();
        self.bytes.reserve(stereo.len() * 4);
        for (l, r) in stereo {
            let li = (l.clamp(-1.0, 1.0) * 32767.0) as i16;
            let ri = (r.clamp(-1.0, 1.0) * 32767.0) as i16;
            self.bytes.extend_from_slice(&li.to_le_bytes());
            self.bytes.extend_from_slice(&ri.to_le_bytes());
        }
        self.stdin
            .write_all(&self.bytes)
            .map_err(|e| format!("write failed: {e}"))?;
        self.stdin.flush().ok();
        if let Ok(Some(status)) = self.child.try_wait() {
            return Err(format!("player exited ({status})"));
        }
        Ok(())
    }
}

impl Drop for AudioSink {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn find_in_path(program: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&paths) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return true;
        }
    }
    false
}

fn spawn_sink() -> Option<AudioSink> {
    let sample_rate = DEFAULT_SAMPLE_RATE as u32;
    let candidates: [(&str, Vec<String>); 3] = [
        (
            "paplay",
            vec![
                "--raw".into(),
                "--format=s16le".into(),
                format!("--rate={sample_rate}"),
                "--channels=2".into(),
                "--client-name=rkt".into(),
                "--stream-name=rkt".into(),
            ],
        ),
        (
            "pw-play",
            vec![
                "--raw".into(),
                format!("--rate={sample_rate}"),
                "--channels=2".into(),
                "--format=s16".into(),
                "-".into(),
            ],
        ),
        (
            "aplay",
            vec![
                "-q".into(),
                "-t".into(),
                "raw".into(),
                "-f".into(),
                "S16_LE".into(),
                "-r".into(),
                sample_rate.to_string(),
                "-c".into(),
                "2".into(),
                "-".into(),
            ],
        ),
    ];
    for (program, args) in candidates {
        if !find_in_path(program) {
            continue;
        }
        if let Ok(mut child) = Command::new(program)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(stdin) = child.stdin.take() {
                return Some(AudioSink {
                    name: program.to_string(),
                    child,
                    stdin,
                    bytes: Vec::new(),
                });
            }
        }
    }
    None
}

fn audio_thread(
    core: Arc<Mutex<AudioCore>>,
    shared: Arc<Mutex<SharedState>>,
    stop: Arc<AtomicBool>,
    no_audio: bool,
) {
    let sample_rate = DEFAULT_SAMPLE_RATE;
    let mut sink = if no_audio { None } else { spawn_sink() };
    let mut status = if no_audio {
        "audio: off (silent)".to_string()
    } else if let Some(s) = sink.as_ref() {
        format!("audio: {}", s.name)
    } else {
        "audio: silent (no backend)".to_string()
    };
    shared.lock().unwrap().audio_status = status.clone();

    let mut last = Instant::now();
    let mut stereo: Vec<(f32, f32)> = Vec::new();
    let mut mono: Vec<f32> = Vec::new();
    let mut channel_mono: [Vec<f32>; CHANNELS] = std::array::from_fn(|_| Vec::new());
    let mut active_out = [false; CHANNELS];
    while !stop.load(Ordering::Relaxed) {
        thread::sleep(Duration::from_millis(5));
        let now = Instant::now();
        let elapsed = now.duration_since(last).as_secs_f64();
        if elapsed < 0.010 {
            continue;
        }
        last = now;
        let dt = elapsed.min(0.10);
        let frames = ((sample_rate as f64 * dt).round() as usize)
            .clamp(1, (sample_rate as f64 * 0.1) as usize);
        let info = {
            let mut c = core.lock().unwrap();
            c.render_block(frames, &mut stereo, &mut mono, &mut channel_mono, &mut active_out)
        };
        {
            let mut sh = shared.lock().unwrap();
            if !mono.is_empty() {
                for s in &mono {
                    if sh.scope.len() >= SCOPE_CAP {
                        sh.scope.pop_front();
                    }
                    sh.scope.push_back(*s);
                }
                for i in 0..CHANNELS {
                    for s in &channel_mono[i] {
                        if sh.scope_channels[i].len() >= CHANNEL_SCOPE_CAP {
                            sh.scope_channels[i].pop_front();
                        }
                        sh.scope_channels[i].push_back(*s);
                    }
                }
            }
            sh.active_channels = active_out;
            sh.info = info;
        }
        if let Some(sink_ref) = sink.as_mut() {
            if !stereo.is_empty() {
                if let Err(err) = sink_ref.write_stereo(&stereo) {
                    status = format!("audio: silent ({err})");
                    sink = None;
                    shared.lock().unwrap().audio_status = status.clone();
                }
            }
        }
    }
}

pub struct AudioHandle {
    pub shared: Arc<Mutex<SharedState>>,
    pub core: Arc<Mutex<AudioCore>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AudioHandle {
    pub fn start(song: Song, no_audio: bool) -> Self {
        let core = Arc::new(Mutex::new(AudioCore::new(song, DEFAULT_SAMPLE_RATE)));
        let shared = Arc::new(Mutex::new(SharedState::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let c = core.clone();
        let s = shared.clone();
        let st = stop.clone();
        let thread = thread::spawn(move || audio_thread(c, s, st, no_audio));
        AudioHandle {
            shared,
            core,
            stop,
            thread: Some(thread),
        }
    }

    #[allow(dead_code)]
    pub fn play(&self, start_order: usize, start_row: usize) {
        self.core.lock().unwrap().play(start_order, start_row);
    }

    pub fn play_with_loop(
        &self,
        start_order: usize,
        start_row: usize,
        row_loop: Option<(usize, usize, usize)>,
    ) {
        self.core
            .lock()
            .unwrap()
            .play_with_loop(start_order, start_row, row_loop);
    }

    pub fn stop(&self) {
        self.core.lock().unwrap().stop();
    }

    pub fn update_song(&self, song: &Song) {
        self.core.lock().unwrap().update_song(song.clone());
    }

    pub fn preview_note(&self, midi: u8, inst: Instrument, channel_idx: usize) {
        self.core.lock().unwrap().preview_note(midi, inst, channel_idx);
    }

    pub fn preview_notes(&self, notes: Vec<(usize, u8, Instrument, Effect)>) {
        self.core.lock().unwrap().preview_notes(notes);
    }

    pub fn is_playing(&self) -> bool {
        self.core.lock().unwrap().is_playing()
    }

    pub fn info(&self) -> PlayInfo {
        self.core.lock().unwrap().info()
    }

    pub fn scopes(
        &self,
        out_mix: &mut Vec<f32>,
        out_channels: &mut [Vec<f32>; CHANNELS],
        active: &mut [bool; CHANNELS],
    ) {
        let sh = self.shared.lock().unwrap();
        out_mix.clear();
        out_mix.extend(sh.scope.iter().copied());
        for i in 0..CHANNELS {
            out_channels[i].clear();
            out_channels[i].extend(sh.scope_channels[i].iter().copied());
            active[i] = sh.active_channels[i];
        }
    }

    pub fn audio_status(&self) -> String {
        self.shared.lock().unwrap().audio_status.clone()
    }
}

impl Drop for AudioHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{Instrument, Song, SynthType};

    #[test]
    fn preview_note_marks_channel_active_in_shared_state() {
        let handle = AudioHandle::start(Song::new(), true);
        handle.preview_note(60, Instrument::new("preview", SynthType::Pulse), 0);
        std::thread::sleep(Duration::from_millis(60));
        let mut mix = Vec::new();
        let mut chans: [Vec<f32>; CHANNELS] = std::array::from_fn(|_| Vec::new());
        let mut active = [false; CHANNELS];
        handle.scopes(&mut mix, &mut chans, &mut active);
        assert!(active[0], "preview active flags: {active:?}, mix={}", mix.len());
    }

    #[test]
    fn preview_row_mixes_multiple_channels() {
        let mut core = AudioCore::new(Song::new(), 44100.0);
        let inst = Instrument::new("preview", SynthType::Pulse);
        core.preview_notes(vec![
            (0, 60, inst.clone(), Effect::None),
            (2, 67, inst, Effect::None),
        ]);
        let mut stereo = Vec::new();
        let mut mono = Vec::new();
        let mut chans: [Vec<f32>; CHANNELS] = std::array::from_fn(|_| Vec::new());
        let mut active = [false; CHANNELS];
        core.render_block(2048, &mut stereo, &mut mono, &mut chans, &mut active);
        assert!(active[0] && active[2]);
        assert!(!active[1]);
        assert!(chans[0].iter().any(|s| s.abs() > 0.01));
        assert!(chans[2].iter().any(|s| s.abs() > 0.01));
        assert!(chans[1].iter().all(|s| s.abs() < 1e-6));
        assert!(stereo.iter().any(|(l, r)| l.abs() + r.abs() > 0.02));
    }

    #[test]
    fn preview_note_renders_without_song_playback() {
        let mut core = AudioCore::new(Song::new(), 44100.0);
        core.preview_note(60, Instrument::new("preview", SynthType::Pulse), 0);
        let mut stereo = Vec::new();
        let mut mono = Vec::new();
        let mut chans: [Vec<f32>; CHANNELS] = std::array::from_fn(|_| Vec::new());
        let mut active = [false; CHANNELS];
        core.render_block(2048, &mut stereo, &mut mono, &mut chans, &mut active);
        assert!(!stereo.is_empty());
        assert!(stereo.iter().any(|(l, r)| l.abs() + r.abs() > 0.01));
        assert!(active[0]);
    }
}