mod audio;
mod export;
mod i18n;
mod import;
mod shortcuts;
mod song;
mod synth;
mod theme;
mod tui;
mod tutorial;
mod vgm;

use crate::export::{save_project, write_it, write_mod, write_mp3, write_wav, write_xm};
use crate::i18n::Lang;
use crate::import::import_file;
use crate::song::Song;
use crate::vgm::write_vgm;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
RKT (RUST-KEYGEN-TUI) — keygen / cracktro tracker, multi-chip synthesizer & oscilloscope
RKT（RUST-KEYGEN-TUI）— 8 通道注册机风格跟踪器、多芯片合成器与实时示波器

USAGE / 用法:
    rkt [OPTIONS]

OPTIONS / 选项:
    --demo                 Load the built-in 'Neon Keygen' demo tune (default)
    --new                  Start with an empty pattern and default instruments
    --no-audio             Silent playback mode (scope & clock still run)
    --lang <auto|zh|en>    Interface language / 界面语言（默认读取配置或系统 locale）
    --load <FILE>          Open/import a supported file (or alias --import)
                           JSON / MOD / XM / IT / WAV / MP3 / VGM (RKT metadata)
    --export-wav <FILE>    Render 16-bit stereo 44.1 kHz WAV and exit
    --export-mod <FILE>    Export 8-channel (8CHN) MOD and exit
    --export-xm <FILE>     Export FastTracker II XM and exit
    --export-it <FILE>     Export Impulse Tracker IT and exit
    --export-vgm <FILE>    Export VGM chip music (YM3812/AY8910/SN76489/GB/NES)
    --export-mp3 <FILE>    Render WAV then encode MP3 with ffmpeg/lame
    --save-project <FILE>  Save project JSON and exit
    --export-all <DIR>     Export json/wav/mod/xm/it/vgm/mp3 into DIR
    -h, --help             Show this help

TUI HOTKEYS / 快捷键 (one canonical key per function):
    Space            play / stop from cursor row / 播放或停止
    Tab              cycle Pattern/Song/History / 切换面板/历史
    Arrows           move row / channel cursor / 移动光标
    PgUp / PgDn      jump 16 rows / 翻 16 行
    Home / End       first / last row / 首尾行
    zsxdcvgbhnjm     piano notes, current octave / 当前八度
    q2w3er5t6y7u     piano notes, one octave up / 高八度
    1-7               jianpu notes C..B / 简谱音符
    # / b             jianpu sharp/flat prefix before 1-7 / 简谱升降号前缀
    0                note off (OFF) / 休止
    Enter            audition selected cell / 试听当前格
    Ctrl+Enter       audition whole row / 试听整行
    Backspace        delete current note (keeps effect) / 删除当前音符
    Delete           clear current cell / 清除当前单元格
    f                cycle effect presets / 循环效果
    [ / ]            previous / next instrument / 切换乐器
    8 / 9            octave down / up / 低八度/高八度
    Ctrl+Z / Ctrl+Y  undo / redo (synced with History) / 撤回/重做
    Ctrl+X           clear current pattern / 清除 Pattern
    Ctrl+N / Ctrl+D  new / duplicate pattern / 新增/复制 Pattern
    Ctrl+← / Ctrl+→  previous / next order slot / 切换 order
    Ctrl+T           full categorized shortcut popup (Esc closes) / 快捷键分类
    Alt+1..Alt+6    File/Edit/Sect/View/Export/History group popups / 分类分组小窗
    Alt+7            active module shortcut help popup / 当前模块快捷帮助
    Ctrl+B           section manager / 章节面板
    Alt+N / M / X    add / rename / delete section / 增改删章节
    Alt+J            toggle piano / jianpu input / 键盘/简谱
    Alt+P            key audition on/off (default on) / 按键发声开关
    Alt+G            cycle global engine / 全局引擎
    Alt+E            cycle current channel engine / 当前通道引擎
    Alt+D            mute/unmute current channel / 关闭通道
    Alt+T            cycle current row speed override / 当前行速度
    Alt+8 / Alt+9    decrease / increase section rows (1..1024; >64 loops Pattern) / 当前章节行数
    Ctrl+E           new blank project / 新建空白工程
    Ctrl+O           open / import (JSON/MOD/XM/IT/WAV/MP3/VGM) / 打开导入
    Ctrl+W / Ctrl+S  close project / save project JSON / 关闭/保存
    Alt+S / R / A    save as / save+rename / save-as-rename copy / 另存等
    F3..F8           export WAV / MOD / XM / IT / VGM / MP3 / 导出
    F11              export every format / 导出全部
    F9 / F10 / F12   language / scope mode / fullscreen scopes / 视图
    History panel    Tab focus · ↑↓/PgUp/PgDn select · Enter rollback (future grayed) / 历史记录
    F1               built-in tutorial (12 bilingual pages) / 内置教程
    Ctrl+C           quit / 退出

SYNTH ENGINES / 合成引擎:
    Pulse, Triangle, Saw, Noise, FM 2-op, AdLib/OPL2 FM, C64 SID (pulse/saw/tri/noise),
    Game Boy (pulse/triangle/noise), NES (pulse/triangle/noise), PC Speaker,
    Sample/PCM sampler (for imported MOD/XM/IT samples and WAV/MP3 audio).

EXAMPLES:
    rkt
    rkt --lang zh
    rkt --new --no-audio
    rkt --import out/neon-keygen.mod --export-wav out/mod.wav
    rkt --export-all out
    rkt --lang en --load out/neon-keygen.json --export-wav out/a.wav
";

fn parse_path(args: &mut impl Iterator<Item = String>, opt: &str) -> Result<PathBuf, String> {
    match args.next() {
        Some(v) if !v.is_empty() => Ok(PathBuf::from(v)),
        _ => Err(format!("{opt} needs a file path")),
    }
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let mut use_new = false;
    let mut no_audio = false;
    let mut lang_arg: Option<String> = None;
    let mut load: Option<PathBuf> = None;
    let mut wav: Option<PathBuf> = None;
    let mut mod_out: Option<PathBuf> = None;
    let mut xm: Option<PathBuf> = None;
    let mut it: Option<PathBuf> = None;
    let mut vgm_out: Option<PathBuf> = None;
    let mut mp3: Option<PathBuf> = None;
    let mut save: Option<PathBuf> = None;
    let mut export_all: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            "--demo" => use_new = false,
            "--new" => use_new = true,
            "--no-audio" => no_audio = true,
            "--lang" => match args.next() {
                Some(v) => lang_arg = Some(v),
                None => {
                    eprintln!("error: --lang needs auto|zh|en");
                    return ExitCode::from(2);
                }
            },
            "--load" | "--import" => match parse_path(&mut args, &arg) {
                Ok(p) => load = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--export-wav" => match parse_path(&mut args, "--export-wav") {
                Ok(p) => wav = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--export-mod" => match parse_path(&mut args, "--export-mod") {
                Ok(p) => mod_out = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--export-xm" => match parse_path(&mut args, "--export-xm") {
                Ok(p) => xm = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--export-it" => match parse_path(&mut args, "--export-it") {
                Ok(p) => it = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--export-vgm" => match parse_path(&mut args, "--export-vgm") {
                Ok(p) => vgm_out = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--export-mp3" => match parse_path(&mut args, "--export-mp3") {
                Ok(p) => mp3 = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--export-all" => match parse_path(&mut args, "--export-all") {
                Ok(p) => export_all = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            "--save-project" | "--export-json" => match parse_path(&mut args, &arg) {
                Ok(p) => save = Some(p),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(2);
                }
            },
            other => {
                eprintln!("error: unknown option {other}\n\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }

    let lang = Lang::resolve(lang_arg.as_deref());
    let mut song = if use_new { Song::new() } else { Song::demo() };
    if let Some(path) = load {
        match import_file(&path) {
            Ok(imp) => {
                println!("Imported {}: {}", imp.format.label(), path.display());
                song = imp.song;
            }
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::from(1);
            }
        }
    }

    if let Some(dir) = export_all {
        let slug = song.slug();
        let targets: Vec<(String, PathBuf)> = ["json", "wav", "mod", "xm", "it", "vgm", "mp3"]
            .iter()
            .map(|ext| (ext.to_string(), dir.join(format!("{slug}.{ext}"))))
            .collect();
        for (ext, path) in targets {
            let res: Result<Option<crate::export::RenderSummary>, String> = match ext.as_str() {
                "json" => save_project(&path, &song).map(|_| None),
                "wav" => write_wav(&path, &song).map(Some),
                "mod" => write_mod(&path, &song).map(|_| None),
                "xm" => write_xm(&path, &song).map(|_| None),
                "it" => write_it(&path, &song).map(|_| None),
                "vgm" => write_vgm(&path, &song).map(|_| None),
                "mp3" => write_mp3(&path, &song).map(Some),
                _ => unreachable!(),
            };
            match res {
                Ok(Some(sum)) => println!("{}: {} ({:.2}s)", ext.to_uppercase(), path.display(), sum.seconds),
                Ok(None) => println!("{}: {}", ext.to_uppercase(), path.display()),
                Err(e) => {
                    eprintln!("error exporting {ext}: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        return ExitCode::SUCCESS;
    }

    let headless = wav.is_some() || mod_out.is_some() || xm.is_some() || it.is_some() || vgm_out.is_some() || mp3.is_some() || save.is_some();
    if headless {
        if let Some(path) = save {
            if let Err(e) = save_project(&path, &song) {
                eprintln!("error: {e}");
                return ExitCode::from(1);
            }
            println!("JSON: {}", display_abs(&path));
        }
        if let Some(path) = wav {
            match write_wav(&path, &song) {
                Ok(s) => println!("WAV: {} ({:.2}s, {} frames, peak {:.3})", path.display(), s.seconds, s.frames, s.peak),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        if let Some(path) = mod_out {
            match write_mod(&path, &song) {
                Ok(()) => println!("MOD: {}", path.display()),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        if let Some(path) = xm {
            match write_xm(&path, &song) {
                Ok(()) => println!("XM: {}", path.display()),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        if let Some(path) = it {
            match write_it(&path, &song) {
                Ok(()) => println!("IT: {}", path.display()),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        if let Some(path) = vgm_out {
            match write_vgm(&path, &song) {
                Ok(()) => println!("VGM: {}", path.display()),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        if let Some(path) = mp3 {
            match write_mp3(&path, &song) {
                Ok(s) => println!("MP3: {} ({:.2}s)", path.display(), s.seconds),
                Err(e) => {
                    eprintln!("error: {e}");
                    return ExitCode::from(1);
                }
            }
        }
        return ExitCode::SUCCESS;
    }

    if let Err(e) = tui::run(song, no_audio, lang) {
        eprintln!("error: {e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn display_abs(path: &Path) -> String {
    std::fs::canonicalize(path)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| path.display().to_string())
}