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

TUI HOTKEYS / 快捷键 (per RKT-快捷键和功能.md; detail + canceled list: HELP.md):
    Global / 全局:
    Esc              close panel / cancel operations / 关闭面板·取消操作
    F1 / Ctrl+N      new project / 新建项目
    F2 / Ctrl+O      open / import / 打开导入
    F3 / Ctrl+S      save / save as / 保存·另存为
    F4 / Ctrl+Q      close project (prompt save / project history / exit confirm) / 关闭项目
    F5 / Ctrl+R      reset project defaults (theme + layout) / 重置默认
    F6 / Ctrl+E      rename project / 重命名项目
    F7 / Ctrl+D      export panel JSON/WAV/MOD/XM/IT/VGM/MP3/ALL / 导出面板
    F8 / Ctrl+L      loop playback on/off / 循环播放
    F9 / Ctrl+K      scope mode cycle / 示波器模式
    F10 / Ctrl+P     fullscreen scopes / 全屏示波器
    F11 / Ctrl+U     language cycle / 语言切换
    F12 / ?          tutorial / 教程
    Ctrl+F12 / Ctrl+? window help search & execute / 当前窗口帮助搜索执行
    Ctrl+1/2/3       focus Pattern / Song & Instrument / History / 聚焦窗口
    Ctrl+8           maximize focused window / 最大化当前窗口
    Ctrl+9           cycle theme (saved) / 切换主题并保存
    Ctrl+0           layout edit: arrows resize focused window, Alt+arrows swap neighbors; fallback Alt+0/Ctrl+Shift+0 / 布局调整：方向键缩放，Alt+方向对调
    h/← l/→ k/↑ j/↓  move / adjust value in other panels / 移动·调整数值
    Ctrl+C           emergency quit (not in spec; listed in HELP.md) / 应急退出
    Pattern / 编曲:
    1-7              jianpu note entry / 简谱输入
    8 / 9            record loop range start / end / 循环段落起止
    0                OFF / 休止
    Enter            note/effect code panel (e.g. C-404445) / 音符效果代码面板
    \\               key audition on/off / 按键发声
    Tab              search panel: header row + single-line values; ←→ scroll on overflow; ↑↓ select; Enter jumps; Tab auditions selected once; Esc closes / 搜索·字段标题·单行结果·←→横向滚动·↑↓选择·Enter跳转·Tab单次试听
    = / -            BPM + / - / BPM 增减
    u / d            cell note octave + / - / 当前格八度
    Backspace        delete note keep effect / 删音符保留效果
    Del              clear cell incl effect / 清格含效果
    x / o            delete row / insert row below / 删除行·下方插入行
    q / e            previous / next section / 上一·下一章节
    [ / ]            delete section / insert section after / 删除·新增章节
    Space            play/stop (loop range aware) / 播放停止
    f / g            audition cell / row / 试听格·行
    s                mute/unmute channel / 通道静音
    z / t            undo / redo history / 历史回滚·恢复
    c / v            app clipboard copy / paste cell / 复制·粘贴格
    , / .            section speed - / + / 章节速度
    b                cycle channel engine + audition / 切通道引擎试听

REMOVED / 已取消快捷键（完整清单与待调整项见 HELP.md）:
    Old F1 tutorial · F3-F8/F11 per-format export · F9 lang · F10 scope · F12 fullscreen
    Old Tab focus cycle · l loop · Ctrl+Z/Y undo/redo · Ctrl+N pattern · Ctrl+D duplicate
    Old Ctrl+E new project · Ctrl+W close · Ctrl+B sections · Ctrl+T shortcuts · Ctrl+X clear
    All old Alt+* shortcuts (Alt+P/J/G/E/D/T/N/M/X/1-6/8/9 ...) · keyboard piano keys · #/b prefixes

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