//! File commands and path completion for the F2 open/import prompt.
//!
//! Commands operate on a prompt-local working directory (the application's
//! process cwd is not changed). Supported: ls, cd, pwd, chmod, help.
//! Paths may be relative, absolute, or start with ~.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Default, Clone)]
pub struct CommandResult {
    pub output: Vec<String>,
    pub error: Option<String>,
    pub new_cwd: Option<PathBuf>,
    /// Selectable file/directory entries found by ls (line = index in output).
    pub entries: Vec<FileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// Path token relative to prompt cwd (or absolute/~) used to open/insert.
    pub path: String,
    /// File/directory basename.
    pub name: String,
    pub is_dir: bool,
    /// Output line index (in CommandResult.output / prompt output).
    pub line: usize,
}

impl CommandResult {
    fn err(msg: String) -> Self {
        CommandResult {
            output: Vec::new(),
            error: Some(msg),
            new_cwd: None,
            entries: Vec::new(),
        }
    }
    fn out(lines: Vec<String>) -> Self {
        CommandResult {
            output: lines,
            error: None,
            new_cwd: None,
            entries: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompletionResult {
    pub input: Vec<char>,
    pub cursor: usize,
    pub output: Vec<String>,
    pub error: Option<String>,
    pub entries: Vec<FileEntry>,
}

pub fn is_file_command(line: &str) -> bool {
    let first = line.trim_start().split_whitespace().next().unwrap_or("");
    matches!(first, "ls" | "cd" | "pwd" | "chmod" | "help" | "?")
}

pub fn tokenize(input: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = input.chars();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            } else {
                cur.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c == '\\' {
            if let Some(n) = chars.next() {
                cur.push(n);
            }
        } else if c.is_whitespace() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if quote.is_some() {
        return Err("unterminated quote".into());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

pub fn expand_user_path(raw: &str) -> PathBuf {
    if raw == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(raw)
}

fn resolve_from(cwd: &Path, raw: &str) -> PathBuf {
    let expanded = expand_user_path(raw);
    if expanded.is_absolute() {
        expanded
    } else {
        cwd.join(expanded)
    }
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

fn display_cwd(cwd: &Path) -> String {
    fs::canonicalize(cwd)
        .unwrap_or_else(|_| normalize_lexical(cwd))
        .display()
        .to_string()
}

fn format_mode(mode: u32) -> String {
    let kind = mode & 0o170000;
    let mut s = String::new();
    s.push(if kind == 0o040000 { 'd' } else if kind == 0o120000 { 'l' } else { '-' });
    let bits = [
        (0o400, 'r'),
        (0o200, 'w'),
        (0o100, 'x'),
        (0o040, 'r'),
        (0o020, 'w'),
        (0o010, 'x'),
        (0o004, 'r'),
        (0o002, 'w'),
        (0o001, 'x'),
    ];
    for (bit, ch) in bits {
        s.push(if mode & bit != 0 { ch } else { '-' });
    }
    s
}

fn ls(cwd: &Path, args: &[String], zh: bool) -> CommandResult {
    let mut show_all = false;
    let mut paths: Vec<&str> = Vec::new();
    let mut end_opts = false;
    for arg in args {
        if !end_opts && arg == "--" {
            end_opts = true;
            continue;
        }
        if !end_opts && arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                match ch {
                    'a' => show_all = true,
                    'l' => {}
                    other => return CommandResult::err(format!("ls: invalid option -- '{other}'")),
                }
            }
        } else {
            paths.push(arg.as_str());
        }
    }
    if paths.is_empty() {
        paths.push(".");
    }
    let mut out = Vec::new();
    let mut had_error = None;
    let mut entries_out: Vec<FileEntry> = Vec::new();
    let join_token = |raw: &str, name: &str| -> String {
        if raw == "." {
            name.to_string()
        } else if raw.ends_with('/') {
            format!("{raw}{name}")
        } else {
            format!("{raw}/{name}")
        }
    };
    for (idx, raw) in paths.iter().enumerate() {
        let path = resolve_from(cwd, raw);
        let meta = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) => {
                let msg = format!("ls: cannot access '{raw}': {e}");
                if had_error.is_none() {
                    had_error = Some(msg.clone());
                }
                out.push(msg);
                continue;
            }
        };
        if meta.is_dir() {
            if paths.len() > 1 {
                if idx > 0 {
                    out.push(String::new());
                }
                out.push(format!("{raw}:"));
            }
            let rd = match fs::read_dir(&path) {
                Ok(rd) => rd,
                Err(e) => {
                    let msg = format!("ls: cannot open '{raw}': {e}");
                    if had_error.is_none() {
                        had_error = Some(msg.clone());
                    }
                    out.push(msg);
                    continue;
                }
            };
            let mut entries: Vec<(String, PathBuf)> = rd
                .filter_map(|e| e.ok())
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if !show_all && name.starts_with('.') {
                        return None;
                    }
                    Some((name, e.path()))
                })
                .collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            if entries.is_empty() {
                out.push(if zh { "(空目录)".to_string() } else { "(empty directory)".to_string() });
            }
            for (name, p) in entries {
                match fs::symlink_metadata(&p) {
                    Ok(m) => {
                        let mode = m.permissions().mode();
                        let is_dir = m.is_dir();
                        let token = if is_dir {
                            format!("{}/", join_token(raw, &name))
                        } else {
                            join_token(raw, &name)
                        };
                        let mut name_disp = token.clone();
                        if !is_dir && m.file_type().is_symlink() {
                            if let Ok(target) = fs::read_link(&p) {
                                name_disp.push_str(&format!(" -> {}", target.display()));
                            }
                        }
                        let line = out.len();
                        out.push(format!(
                            "{} {:>10} {}",
                            format_mode(mode),
                            m.len(),
                            name_disp
                        ));
                        entries_out.push(FileEntry {
                            path: token,
                            name,
                            is_dir,
                            line,
                        });
                    }
                    Err(e) => out.push(format!("ls: '{name}': {e}")),
                }
            }
        } else {
            let mode = meta.permissions().mode();
            let is_dir = meta.is_dir();
            let token = if is_dir && !raw.ends_with('/') {
                format!("{raw}/")
            } else {
                raw.to_string()
            };
            let line = out.len();
            out.push(format!("{} {:>10} {}", format_mode(mode), meta.len(), token));
            entries_out.push(FileEntry {
                path: token,
                name: Path::new(raw)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| raw.to_string()),
                is_dir,
                line,
            });
        }
    }
    CommandResult {
        output: out,
        error: had_error,
        new_cwd: None,
        entries: entries_out,
    }
}

fn cd(cwd: &Path, args: &[String], zh: bool) -> CommandResult {
    if args.len() > 1 {
        return CommandResult::err(if zh {
            "cd: 参数过多".into()
        } else {
            "cd: too many arguments".into()
        });
    }
    let target = match args.first() {
        Some(raw) => resolve_from(cwd, raw),
        None => match std::env::var_os("HOME") {
            Some(h) => PathBuf::from(h),
            None => return CommandResult::err("cd: HOME is not set".into()),
        },
    };
    let canonical = match fs::canonicalize(&target) {
        Ok(p) => p,
        Err(e) => return CommandResult::err(format!("cd: {}: {e}", target.display())),
    };
    if !canonical.is_dir() {
        return CommandResult::err(format!("cd: {}: Not a directory", canonical.display()));
    }
    CommandResult {
        output: vec![format!("{}", canonical.display())],
        error: None,
        new_cwd: Some(canonical),
        entries: Vec::new(),
    }
}

#[derive(Debug, Clone)]
enum ChmodSpec {
    Octal(u32),
    Symbolic(Vec<(u8, char, String)>),
}

fn parse_chmod_spec(spec: &str) -> Result<ChmodSpec, String> {
    if !spec.is_empty() && spec.chars().all(|c| ('0'..='7').contains(&c)) && (3..=4).contains(&spec.len()) {
        let mode = u32::from_str_radix(spec, 8).map_err(|e| e.to_string())?;
        if mode <= 0o7777 {
            return Ok(ChmodSpec::Octal(mode));
        }
    }
    let mut clauses = Vec::new();
    for clause in spec.split(',') {
        if clause.is_empty() {
            return Err(format!("chmod: invalid mode '{spec}'"));
        }
        let bytes = clause.as_bytes();
        let mut i = 0usize;
        let mut who: u8 = 0;
        while i < bytes.len() {
            match bytes[i] as char {
                'u' => who |= 1,
                'g' => who |= 2,
                'o' => who |= 4,
                'a' => who |= 7,
                _ => break,
            }
            i += 1;
        }
        if who == 0 {
            who = 7;
        }
        if i >= bytes.len() {
            return Err(format!("chmod: invalid mode '{spec}'"));
        }
        let op = bytes[i] as char;
        if !matches!(op, '+' | '-' | '=') {
            return Err(format!("chmod: invalid mode '{spec}'"));
        }
        i += 1;
        let rest = &clause[i..];
        if rest.is_empty() {
            return Err(format!("chmod: invalid mode '{spec}'"));
        }
        for ch in rest.chars() {
            if !matches!(ch, 'r' | 'w' | 'x' | 'X') {
                return Err(format!("chmod: invalid mode '{spec}'"));
            }
        }
        clauses.push((who, op, rest.to_string()));
    }
    if clauses.is_empty() {
        return Err(format!("chmod: invalid mode '{spec}'"));
    }
    Ok(ChmodSpec::Symbolic(clauses))
}

fn apply_chmod_mode(current: u32, spec: &ChmodSpec, is_dir: bool) -> u32 {
    match spec {
        ChmodSpec::Octal(m) => (*m) & 0o7777,
        ChmodSpec::Symbolic(clauses) => {
            let mut mode = current & 0o7777;
            for (who, op, perms) in clauses {
                let mut bits = 0u32;
                let shifts = [(1u8, 6u32), (2u8, 3u32), (4u8, 0u32)];
                for (flag, shift) in shifts {
                    if who & flag == 0 {
                        continue;
                    }
                    let mut group_bits = 0u32;
                    for ch in perms.chars() {
                        group_bits |= match ch {
                            'r' => 0o4,
                            'w' => 0o2,
                            'x' => 0o1,
                            'X' => {
                                if is_dir || (current & 0o111) != 0 {
                                    0o1
                                } else {
                                    0
                                }
                            }
                            _ => 0,
                        };
                    }
                    bits |= group_bits << shift;
                }
                match op {
                    '+' => mode |= bits,
                    '-' => mode &= !bits,
                    '=' => {
                        let clear = match who & 7 {
                            w if w == 7 => 0o777,
                            w if w == 1 => 0o700,
                            w if w == 2 => 0o070,
                            w if w == 4 => 0o007,
                            _ => 0,
                        };
                        mode = (mode & !clear) | bits;
                    }
                    _ => {}
                }
            }
            mode
        }
    }
}

fn collect_recursive(path: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 64 || out.len() >= 5000 {
        return;
    }
    out.push(path.to_path_buf());
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.is_dir() {
            if let Ok(rd) = fs::read_dir(path) {
                let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
                entries.sort();
                for child in entries {
                    collect_recursive(&child, out, depth + 1);
                }
            }
        }
    }
}

fn chmod(cwd: &Path, args: &[String], zh: bool) -> CommandResult {
    let mut recursive = false;
    let mut rest: Vec<&String> = Vec::new();
    let mut opts = true;
    for arg in args {
        if opts && arg == "--" {
            opts = false;
            continue;
        }
        if opts && arg.starts_with('-') && arg.len() > 1 {
            for ch in arg[1..].chars() {
                match ch {
                    'R' => recursive = true,
                    other => return CommandResult::err(format!("chmod: invalid option -- '{other}'")),
                }
            }
        } else {
            rest.push(arg);
        }
    }
    if rest.len() < 2 {
        return CommandResult::err(if zh {
            "chmod: 用法: chmod [-R] MODE PATH...".into()
        } else {
            "chmod: usage: chmod [-R] MODE PATH...".into()
        });
    }
    let spec = match parse_chmod_spec(rest[0]) {
        Ok(s) => s,
        Err(e) => return CommandResult::err(e),
    };
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for raw in rest.iter().skip(1) {
        let path = resolve_from(cwd, raw);
        if let Err(err) = fs::symlink_metadata(&path) {
            errors.push(format!("chmod: cannot access '{raw}': {err}"));
            continue;
        }
        let mut targets = Vec::new();
        if recursive {
            collect_recursive(&path, &mut targets, 0);
        } else {
            targets.push(path.clone());
        }
        for target in targets {
            let meta = match fs::symlink_metadata(&target) {
                Ok(m) => m,
                Err(e) => {
                    errors.push(format!("chmod: cannot access '{}': {e}", target.display()));
                    continue;
                }
            };
            let is_dir = meta.is_dir();
            let current = meta.permissions().mode();
            let new_mode = apply_chmod_mode(current, &spec, is_dir);
            let mut perms = meta.permissions();
            perms.set_mode(new_mode);
            match fs::set_permissions(&target, perms) {
                Ok(()) => {
                    let disp = target
                        .strip_prefix(cwd)
                        .unwrap_or(&target)
                        .display()
                        .to_string();
                    let disp = if disp.is_empty() { ".".to_string() } else { disp };
                    out.push(format!("chmod: {} -> {:04o}", disp, new_mode));
                }
                Err(e) => errors.push(format!("chmod: cannot change '{}': {e}", target.display())),
            }
        }
    }
    out.extend(errors.iter().cloned());
    CommandResult {
        output: out,
        error: errors.first().cloned(),
        new_cwd: None,
        entries: Vec::new(),
    }
}

fn help_lines(zh: bool) -> Vec<String> {
    if zh {
        vec![
            "文件命令（在当前打开窗口内执行，不离开界面）：".into(),
            "  ls [-a] [PATH]              列出目录：权限 大小 名称（目录以 / 结尾）".into(),
            "  cd [DIR]                    切换当前目录（支持 ~、..、绝对/相对路径）".into(),
            "  pwd                         显示当前目录".into(),
            "  chmod [-R] MODE PATH...     修改权限，如 chmod 644 file、chmod +r file".into(),
            "  help                        显示本帮助".into(),
            "路径输入可直接回车打开/导入；Tab 补全路径；↑/↓ 历史；PgUp/PgDn 滚动输出".into(),
        ]
    } else {
        vec![
            "File commands (run inside this open prompt without leaving the UI):".into(),
            "  ls [-a] [PATH]              list entries: mode size name (dirs end with /)".into(),
            "  cd [DIR]                    change prompt directory (~, .., relative/absolute)".into(),
            "  pwd                         print current directory".into(),
            "  chmod [-R] MODE PATH...     change permissions, e.g. chmod 644 file, chmod +r file".into(),
            "  help                        show this help".into(),
            "Enter a path directly to open/import; Tab completes paths; ↑/↓ history; PgUp/PgDn scroll output".into(),
        ]
    }
}

pub fn run_file_command(cwd: &Path, line: &str, zh: bool) -> CommandResult {
    let tokens = match tokenize(line) {
        Ok(t) => t,
        Err(e) => return CommandResult::err(format!("command: {e}")),
    };
    let Some(cmd) = tokens.first() else {
        return CommandResult::out(Vec::new());
    };
    match cmd.as_str() {
        "ls" => ls(cwd, &tokens[1..], zh),
        "cd" => cd(cwd, &tokens[1..], zh),
        "pwd" => CommandResult::out(vec![display_cwd(cwd)]),
        "chmod" => chmod(cwd, &tokens[1..], zh),
        "help" | "?" => CommandResult::out(help_lines(zh)),
        _ => CommandResult::err(format!("unknown command: {cmd}")),
    }
}

fn longest_common_prefix(values: &[String]) -> String {
    let Some(first) = values.first() else {
        return String::new();
    };
    let mut prefix: Vec<char> = first.chars().collect();
    for v in values.iter().skip(1) {
        let chars: Vec<char> = v.chars().collect();
        let mut n = 0;
        while n < prefix.len() && n < chars.len() && prefix[n] == chars[n] {
            n += 1;
        }
        prefix.truncate(n);
        if prefix.is_empty() {
            break;
        }
    }
    prefix.into_iter().collect()
}

pub fn complete_open_path(
    cwd: &Path,
    input: &[char],
    cursor: usize,
    zh: bool,
) -> CompletionResult {
    let cur = cursor.min(input.len());
    let mut start = cur;
    while start > 0 && !input[start - 1].is_whitespace() {
        start -= 1;
    }
    let mut end = cur;
    while end < input.len() && !input[end].is_whitespace() {
        end += 1;
    }
    let token: String = input[start..end].iter().collect();
    let prefix_str: String = input[..start].iter().collect();
    let before: Vec<&str> = prefix_str.split_whitespace().collect();
    let token_index = before.len();
    let complete_path = match before.first().copied() {
        None => true,
        Some("ls") => token_index >= 1 && !token.starts_with('-'),
        Some("cd") => token_index == 1,
        Some("chmod") => {
            let mut args = 0usize;
            let mut opts = true;
            for t in before.iter().skip(1) {
                if opts && *t == "--" {
                    opts = false;
                    continue;
                }
                if opts && t.starts_with('-') && t.len() > 1 {
                    continue;
                }
                args += 1;
            }
            args >= 1 && !token.starts_with('-')
        }
        _ => false,
    };
    if !complete_path {
        return CompletionResult {
            input: input.to_vec(),
            cursor: cur,
            output: Vec::new(),
            error: None,
            entries: Vec::new(),
        };
    }
    let (dir_part, name_prefix) = match token.rfind('/') {
        Some(i) => (token[..=i].to_string(), token[i + 1..].to_string()),
        None => (String::new(), token.clone()),
    };
    let search_dir = if dir_part.is_empty() {
        cwd.to_path_buf()
    } else if dir_part == "/" {
        PathBuf::from("/")
    } else {
        resolve_from(cwd, dir_part.trim_end_matches('/'))
    };
    let rd = match fs::read_dir(&search_dir) {
        Ok(rd) => rd,
        Err(e) => {
            return CompletionResult {
                input: input.to_vec(),
                cursor: cur,
                output: Vec::new(),
                error: Some(format!("complete: {}: {e}", search_dir.display())),
                entries: Vec::new(),
            }
        }
    };
    let mut names: Vec<(String, bool)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') && !name_prefix.starts_with('.') {
                return None;
            }
            if !name.starts_with(&name_prefix) {
                return None;
            }
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            Some((name, is_dir))
        })
        .collect();
    names.sort_by(|a, b| a.0.cmp(&b.0));
    if names.is_empty() {
        return CompletionResult {
            input: input.to_vec(),
            cursor: cur,
            output: Vec::new(),
            error: Some(format!(
                "{}",
                if zh {
                    format!("无匹配路径: {name_prefix}")
                } else {
                    format!("no match: {name_prefix}")
                }
            )),
            entries: Vec::new(),
        };
    }
    let mut candidates: Vec<String> = names
        .iter()
        .map(|(n, is_dir)| {
            let mut s = format!("{dir_part}{n}");
            if *is_dir {
                s.push('/');
            }
            s
        })
        .collect();
    if names.len() == 1 {
        let replacement = candidates.remove(0);
        let (name, is_dir) = names[0].clone();
        let mut new_input = input.to_vec();
        let repl_chars: Vec<char> = replacement.chars().collect();
        new_input.splice(start..end, repl_chars.iter().copied());
        return CompletionResult {
            input: new_input,
            cursor: start + repl_chars.len(),
            output: Vec::new(),
            error: None,
            entries: vec![FileEntry {
                path: replacement,
                name,
                is_dir,
                line: 0,
            }],
        };
    }
    let name_list: Vec<String> = names.iter().map(|(n, _)| n.clone()).collect();
    let common = longest_common_prefix(&name_list);
    let mut new_input = input.to_vec();
    if common.chars().count() > name_prefix.chars().count() {
        let replacement: Vec<char> = format!("{dir_part}{common}").chars().collect();
        new_input.splice(start..end, replacement.iter().copied());
        let new_cursor = start + replacement.len();
        let mut out = vec![format!(
            "{} ({}):",
            if zh { "Tab 匹配" } else { "Tab matches" },
            candidates.len()
        )];
        for c in candidates.iter().take(200) {
            out.push(format!("  {c}"));
        }
        if candidates.len() > 200 {
            out.push(format!("  ... (+{})", candidates.len() - 200));
        }
        let entries = build_completion_entries(&names, &candidates);
        return CompletionResult {
            input: new_input,
            cursor: new_cursor,
            output: out,
            error: None,
            entries,
        };
    }
    let mut out = vec![format!(
        "{} ({}):",
        if zh { "Tab 匹配" } else { "Tab matches" },
        candidates.len()
    )];
    for c in candidates.iter().take(200) {
        out.push(format!("  {c}"));
    }
    if candidates.len() > 200 {
        out.push(format!("  ... (+{})", candidates.len() - 200));
    }
    let entries = build_completion_entries(&names, &candidates);
    CompletionResult {
        input: new_input,
        cursor: cur,
        output: out,
        error: None,
        entries,
    }
}

fn build_completion_entries(names: &[(String, bool)], candidates: &[String]) -> Vec<FileEntry> {
    names
        .iter()
        .zip(candidates.iter())
        .take(200)
        .enumerate()
        .map(|(i, ((name, is_dir), path))| FileEntry {
            path: path.clone(),
            name: name.clone(),
            is_dir: *is_dir,
            line: i + 1,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let p = std::env::temp_dir().join(format!("rkt-filecmd-{}-{name}-{stamp}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn tokenize_handles_quotes_and_escapes() {
        assert_eq!(tokenize("ls -la 'a b' c\\ d").unwrap(), vec!["ls", "-la", "a b", "c d"]);
        assert!(tokenize("ls 'unterminated").is_err());
    }

    #[test]
    fn ls_cd_chmod_and_completion_work() {
        let dir = temp_dir("basic");
        fs::write(dir.join("alpha.mod"), b"x").unwrap();
        fs::write(dir.join(".hidden"), b"h").unwrap();
        fs::create_dir(dir.join("sub")).unwrap();
        fs::write(dir.join("sub").join("beta.json"), b"{}").unwrap();
        // ls default hides dotfiles and marks directories
        let r = run_file_command(&dir, "ls", true);
        assert!(r.error.is_none());
        let text = r.output.join("\n");
        assert!(text.contains("alpha.mod"));
        assert!(text.contains("sub/"));
        assert!(!text.contains(".hidden"));
        let r = run_file_command(&dir, "ls -a", true);
        assert!(r.output.join("\n").contains(".hidden"));
        // cd relative + pwd
        let r = run_file_command(&dir, "cd sub", true);
        assert!(r.error.is_none());
        let sub = r.new_cwd.unwrap();
        assert_eq!(sub, fs::canonicalize(dir.join("sub")).unwrap());
        let r = run_file_command(&sub, "pwd", true);
        assert!(r.output[0].ends_with("sub"));
        let r = run_file_command(&sub, "cd ..", true);
        assert_eq!(r.new_cwd.unwrap(), fs::canonicalize(&dir).unwrap());
        // chmod numeric and symbolic
        let file = dir.join("alpha.mod");
        let original = fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        let r = run_file_command(&dir, "chmod 600 alpha.mod", true);
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        let r = run_file_command(&dir, "chmod u+x,go+r alpha.mod", true);
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o744);
        let r = run_file_command(&dir, "chmod -R a-w sub", true);
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(fs::metadata(dir.join("sub")).unwrap().permissions().mode() & 0o222, 0);
        // restore for cleanup
        run_file_command(&dir, "chmod -R 755 .", true);
        // completion: unique prefix and multiple
        let chars: Vec<char> = "ls al".chars().collect();
        let c = complete_open_path(&dir, &chars, chars.len(), true);
        assert!(c.error.is_none(), "completion error: {:?}", c.error);
        let completed: String = c.input.iter().collect();
        assert_eq!(completed, "ls alpha.mod");
        let chars: Vec<char> = "cd sub/be".chars().collect();
        let c = complete_open_path(&dir, &chars, chars.len(), true);
        assert!(c.error.is_none(), "completion error: {:?}", c.error);
        let completed: String = c.input.iter().collect();
        assert_eq!(completed, "cd sub/beta.json");
        let chars: Vec<char> = "ls ".chars().collect();
        let c = complete_open_path(&dir, &chars, chars.len(), true);
        assert!(c.output.iter().any(|l| l.contains("alpha.mod")));
        let _ = fs::set_permissions(dir.join("sub"), fs::Permissions::from_mode(original | 0o700));
        let _ = fs::remove_dir_all(&dir);
    }
}
