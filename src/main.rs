mod audio;
mod export;
mod filecmd;
mod i18n;
mod import;
mod shortcuts;
mod song;
mod synth;
mod theme;
mod tui;
mod tutorial;
mod vgm;
mod vgm_import;

use crate::export::{save_project, write_it, write_mod, write_mp3, write_wav, write_xm};
use crate::i18n::Lang;
use crate::import::import_file;
use crate::song::Song;
use crate::vgm::write_vgm;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
RKT (RUST-KEYGEN-TUI) — 8-channel terminal tracker, software synthesizer & oscilloscope
RKT（RUST-KEYGEN-TUI）— 8 通道终端 Tracker、软件合成器与示波器

USAGE / 用法:
    rkt [OPTIONS]

OPTIONS / 选项:
    --demo                 Load built-in demo tune 'Neon Keygen' (default) / 载入内置示例曲（默认）
    --new                  Start with an empty project / 新建空白工程
    --no-audio             Disable audio output process (rendering & scopes still run) / 静音运行
    --lang <auto|zh|en>    UI language (default: config or locale) / 界面语言
    --load <FILE>          Open/import JSON/MOD/XM/IT/WAV/MP3/VGM (alias: --import) / 打开或导入
    --export-wav <FILE>    Render 16-bit stereo 44.1 kHz WAV and exit / 导出 WAV
    --export-mod <FILE>    Export 8-channel (8CHN) MOD and exit / 导出 MOD
    --export-xm <FILE>     Export FastTracker II XM and exit / 导出 XM
    --export-it <FILE>     Export Impulse Tracker IT and exit / 导出 IT
    --export-vgm <FILE>    Export VGM 1.71 register stream (embedded project) / 导出 VGM
    --export-mp3 <FILE>    Render WAV then encode via ffmpeg/lame / 导出 MP3（需 ffmpeg 或 lame）
    --save-project <FILE>  Save project JSON and exit / 保存 JSON 工程
    --export-all <DIR>     Export json/wav/mod/xm/it/vgm/mp3 into DIR / 导出全部格式
    -h, --help             Show this help / 显示本帮助

TUI / 交互界面:
    rkt without export options starts the editor. All panels are embedded in the terminal UI.
    F12 / ? opens the built-in 13-page tutorial; Ctrl+F12 / Ctrl+? opens searchable window help.
    F1-F12: new/open/save/close/reset/rename/export/loop/scope/fullscreen/language/help.
    Ctrl+1/2/3 focus Pattern / Song & Instrument / History; Ctrl+8 maximize; Ctrl+9 theme.
    Ctrl+0 layout edit (arrows resize, Alt+arrows swap neighbors; fallback Alt+0 / Ctrl+Shift+0).
    Pattern: 1-7 jianpu, 0 OFF, Enter code panel, Tab search, Space play, f/g audition, s mute,
    z/t undo/redo, x/o row delete/insert, q/e section, [ ] delete/insert section, b channel engine.
    Full shortcut tables, implementation notes and limits: HELP.md / in-app help.

EXAMPLES / 示例:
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