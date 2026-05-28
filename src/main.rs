use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::process::Command as AsyncCommand;

const RESET: &str = "\x1b[0m";
const BOLD_GREEN: &str = "\x1b[1;32m";
const BOLD_CYAN: &str = "\x1b[1;36m";
const BOLD_MAGENTA: &str = "\x1b[1;35m";
const BOLD_YELLOW: &str = "\x1b[1;33m";
const BOLD_BLUE: &str = "\x1b[1;34m";
const INSTALLED_MARKER: &str = "\x1b[1;32m ✓\x1b[0m";

// ── Mode ────────────────────────────────────────────────────────────────────

enum Mode {
    Interactive,
    DumpAll,
    DumpInstalled,
}

fn parse_mode() -> Mode {
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--dump-all" => return Mode::DumpAll,
            "--dump-installed" => return Mode::DumpInstalled,
            _ => {}
        }
    }
    Mode::Interactive
}

// ── Cache ────────────────────────────────────────────────────────────────────

#[derive(Serialize, Deserialize)]
struct CacheMeta {
    pacman_mtime_secs: u64,
    aur_ts_secs: u64,
}

fn cache_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
    PathBuf::from(home).join(".cache").join("pax")
}

fn cache_file() -> PathBuf {
    cache_dir().join("packages.txt")
}

fn cache_meta_file() -> PathBuf {
    cache_dir().join("meta.json")
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn pacman_db_max_mtime() -> u64 {
    let sync_dir = PathBuf::from("/var/lib/pacman/sync");
    fs::read_dir(&sync_dir)
        .ok()
        .and_then(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter(|e| e.path().extension().map(|x| x == "db").unwrap_or(false))
                .filter_map(|e| e.metadata().ok()?.modified().ok())
                .map(|t| t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
                .max()
        })
        .unwrap_or(0)
}

fn cache_is_valid() -> bool {
    let cf = cache_file();
    if !cf.exists() {
        return false;
    }
    let meta: CacheMeta = match fs::read_to_string(cache_meta_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
    {
        Some(m) => m,
        None => return false,
    };
    let db_mtime = pacman_db_max_mtime();
    let now = now_secs();
    let cache_mtime = cf
        .metadata()
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let pacman_ok = cache_mtime > db_mtime && meta.pacman_mtime_secs >= db_mtime;
    let aur_ok = now.saturating_sub(meta.aur_ts_secs) < 86400;
    pacman_ok && aur_ok
}

fn read_cache() -> Result<Vec<String>> {
    let content = fs::read_to_string(cache_file()).context("read cache")?;
    Ok(content.lines().map(|l| l.to_string()).collect())
}

fn write_cache(lines: &[String]) -> Result<()> {
    fs::create_dir_all(cache_dir()).context("create cache dir")?;
    fs::write(cache_file(), lines.join("\n")).context("write cache")?;
    let meta = CacheMeta {
        pacman_mtime_secs: pacman_db_max_mtime(),
        aur_ts_secs: now_secs(),
    };
    fs::write(
        cache_meta_file(),
        serde_json::to_string(&meta).context("serialize meta")?,
    )
    .context("write meta")?;
    Ok(())
}

// ── Package formatting ───────────────────────────────────────────────────────

fn repo_color(repo: &str) -> &'static str {
    match repo {
        "core" | "core-testing" => BOLD_GREEN,
        "extra" | "extra-testing" => BOLD_CYAN,
        "multilib" | "multilib-testing" => BOLD_MAGENTA,
        "aur" => BOLD_YELLOW,
        _ => BOLD_BLUE,
    }
}

fn format_line(repo: &str, name: &str, version: &str) -> String {
    let color = repo_color(repo);
    let label = format!("{}[{}]{}", color, repo, RESET);
    let visible_len = repo.len() + 2;
    let padding = " ".repeat(20_usize.saturating_sub(visible_len));
    format!("{}{}\t{}\t{}", label, padding, name, version)
}

// ── Installed / updates ──────────────────────────────────────────────────────

fn get_installed() -> HashSet<String> {
    Command::new("pacman")
        .args(["-Qq"])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn annotate_installed(lines: Vec<String>, installed: &HashSet<String>) -> Vec<String> {
    lines
        .into_iter()
        .map(|line| {
            let parts: Vec<&str> = line.splitn(3, '\t').collect();
            if parts.len() == 3 && installed.contains(parts[1].trim()) {
                format!("{}\t{}\t{}{}", parts[0], parts[1], parts[2], INSTALLED_MARKER)
            } else {
                line
            }
        })
        .collect()
}

// Returns {name: new_version} for packages with updates available.
fn get_updates() -> HashMap<String, String> {
    Command::new("pacman")
        .args(["-Qu"])
        .output()
        .map(|o| {
            // pacman -Qu output: "name old_ver -> new_ver"
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter_map(|line| {
                    let parts: Vec<&str> = line.splitn(4, ' ').collect();
                    if parts.len() >= 4 {
                        Some((parts[0].to_string(), parts[3].to_string()))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

// Builds lines for the installed-packages view.
fn build_installed_lines() -> Vec<String> {
    // pacman -Q: "name version"
    let installed_raw = Command::new("pacman")
        .args(["-Q"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();

    let updates = get_updates();

    let mut lines: Vec<String> = installed_raw
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(2, ' ');
            let name = parts.next()?.trim();
            let version = parts.next()?.trim();
            if name.is_empty() {
                return None;
            }
            if let Some(new_ver) = updates.get(name) {
                // Has update
                let label = format!("{}[update]{}", BOLD_YELLOW, RESET);
                let padding = " ".repeat(20_usize.saturating_sub(8)); // "[update]" = 8
                let ver_str = format!(
                    "{} → {}{}{}",
                    version, BOLD_YELLOW, new_ver, RESET
                );
                Some(format!("{}{}\t{}\t{}", label, padding, name, ver_str))
            } else {
                let label = format!("{}[installed]{}", BOLD_GREEN, RESET);
                let padding = " ".repeat(20_usize.saturating_sub(11)); // "[installed]" = 11
                Some(format!("{}{}\t{}\t{}", label, padding, name, version))
            }
        })
        .collect();

    // Sort: updates first, then alphabetical by name
    lines.sort_by(|a, b| {
        let a_update = a.contains("[update]");
        let b_update = b.contains("[update]");
        match (a_update, b_update) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => {
                let a_name = a.split('\t').nth(1).unwrap_or("");
                let b_name = b.split('\t').nth(1).unwrap_or("");
                a_name.cmp(b_name)
            }
        }
    });

    lines
}

// ── Async package list build ─────────────────────────────────────────────────

async fn run_cmd_async(prog: &str, args: &[&str]) -> Result<String> {
    let out = AsyncCommand::new(prog)
        .args(args)
        .output()
        .await
        .with_context(|| format!("{prog} failed"))?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

async fn build_lines() -> Result<Vec<String>> {
    let (pacman_result, yay_result) = tokio::join!(
        run_cmd_async("pacman", &["-Sl"]),
        run_cmd_async("yay", &["-Slq"]),
    );

    let mut official: HashMap<String, (String, String)> = HashMap::new();
    if let Ok(pacman_out) = pacman_result {
        for line in pacman_out.lines() {
            let parts: Vec<&str> = line.splitn(4, ' ').collect();
            if parts.len() >= 3 {
                official.insert(
                    parts[1].to_string(),
                    (parts[0].to_string(), parts[2].to_string()),
                );
            }
        }
    } else {
        eprintln!("pax: warning: pacman -Sl failed, showing AUR only");
    }

    let mut all_names: HashSet<String> = HashSet::new();
    let yay_ok = match yay_result {
        Ok(yay_out) => {
            for line in yay_out.lines() {
                let name = line.trim();
                if !name.is_empty() {
                    all_names.insert(name.to_string());
                }
            }
            true
        }
        Err(_) => {
            eprintln!("pax: warning: yay -Slq failed, showing official only");
            false
        }
    };

    let mut lines: Vec<String> = Vec::with_capacity(official.len() + all_names.len());

    let mut official_sorted: Vec<_> = official.iter().collect();
    official_sorted.sort_by_key(|(name, _)| name.as_str());
    for (name, (repo, version)) in &official_sorted {
        lines.push(format_line(repo, name, version));
    }

    if yay_ok {
        let official_names: HashSet<&str> = official.keys().map(|s| s.as_str()).collect();
        let mut aur_names: Vec<&str> = all_names
            .iter()
            .map(|s| s.as_str())
            .filter(|n| !official_names.contains(n))
            .collect();
        aur_names.sort_unstable();
        for name in aur_names {
            lines.push(format_line("aur", name, "(aur)"));
        }
    }

    Ok(lines)
}

// ── Dump modes (called by fzf reload bindings) ───────────────────────────────

async fn load_all_lines() -> Result<Vec<String>> {
    let lines = if cache_is_valid() {
        match read_cache() {
            Ok(l) if !l.is_empty() => l,
            _ => {
                eprintln!("pax: cache read failed, rebuilding...");
                vec![]
            }
        }
    } else {
        vec![]
    };

    if lines.is_empty() {
        eprintln!("pax: refreshing package list...");
        let fresh = build_lines().await?;
        if let Err(e) = write_cache(&fresh) {
            eprintln!("pax: warning: could not write cache: {e}");
        }
        return Ok(fresh);
    }
    Ok(lines)
}

// ── Project root / update.sh ─────────────────────────────────────────────────

fn project_root() -> Option<PathBuf> {
    // If we're running from the dev directory or via symlink to it
    let exe = std::fs::read_link("/proc/self/exe").ok()
        .or_else(|| std::env::current_exe().ok())?;
    
    // Check if we are in <root>/target/release/pax
    if let Some(root) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
        if root.join("update.sh").exists() {
            return Some(root.to_path_buf());
        }
    }
    None
}

fn update_sh_path() -> Option<PathBuf> {
    // 1. Check system-wide location (AUR/Standard install)
    let system_path = PathBuf::from("/usr/share/sdrx-pax/update.sh");
    if system_path.exists() {
        return Some(system_path);
    }

    // 2. Check current directory of the binary
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("update.sh");
            if p.exists() { return Some(p); }
        }
    }

    // 3. Fallback to project root logic (dev/symlink)
    if let Some(root) = project_root() {
        let p = root.join("update.sh");
        if p.exists() { return Some(p); }
    }

    None
}

// ── fzf ─────────────────────────────────────────────────────────────────────

fn get_terminal_width() -> usize {
    if let Ok(o) = Command::new("stty").arg("size").arg("-F").arg("/dev/tty").output() {
        let s = String::from_utf8_lossy(&o.stdout);
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() == 2 {
            return parts[1].parse().unwrap_or(80);
        }
    }
    80
}

fn run_fzf(lines: &[String], update_sh: Option<&PathBuf>) -> Result<()> {
    let preview_cmd =
        "pacman -Si {2} 2>/dev/null || yay -Si {2} 2>/dev/null || echo 'Package not found'";

    let all_header =
        "TAB: sel  ENTER: inst  CTRL-X: rem  →: installed  CTRL-A: all  ESC: quit";
    let installed_header =
        "TAB: sel  ENTER: upd  CTRL-X: rem  ←: all pkgs  CTRL-U: upd all  ESC: quit";

    let term_width = get_terminal_width();
    let profile_text = "Developed by Sadrach34: https://github.com/Sadrach34";
    let padding = " ".repeat(term_width.saturating_sub(profile_text.len() + 2));
    let profile_link = format!("{}{}{}Developed by Sadrach34: {}https://github.com/Sadrach34{}", padding, BOLD_BLUE, RESET, BOLD_CYAN, RESET);

    // After install: reload list with fresh installed markers, reset view, clear selections
    let enter_bind = format!(
        "enter:execute(yay -S {{+2}})+reload(pax --dump-all 2>/dev/null)+change-prompt(pax> )+change-header({})+deselect-all",
        all_header
    );
    let remove_bind = format!(
        "ctrl-x:execute(yay -Rns {{+2}})+reload(pax --dump-all 2>/dev/null)+change-prompt(pax> )+change-header({})+deselect-all",
        all_header
    );
    let right_bind = format!(
        "right:reload(pax --dump-installed 2>/dev/null)+change-prompt(installed> )+change-header({})",
        installed_header
    );
    let left_bind = format!(
        "left:reload(pax --dump-all 2>/dev/null)+change-prompt(pax> )+change-header({})",
        all_header
    );
    let ctrl_u_bind = match update_sh {
        Some(path) => format!("ctrl-u:execute({})", path.display()),
        None => "ctrl-u:execute(echo 'update.sh not found in project root')".to_string(),
    };

    let mut child = Command::new("fzf")
        .args([
            "--ansi",
            "--multi",
            "--delimiter",
            "\t",
            "--nth",
            "2",
            "--with-nth",
            "1,2,3",
            "--preview",
            preview_cmd,
            "--preview-window",
            "right:50%:wrap",
            "--prompt",
            "pax> ",
            "--header",
            all_header,
            "--footer",
            &profile_link,
            "--layout",
            "reverse",
            "--border",
            "rounded",
            "--bind",
            "ctrl-a:select-all",
            "--bind",
            &enter_bind,
            "--bind",
            &remove_bind,
            "--bind",
            &right_bind,
            "--bind",
            &left_bind,
            "--bind",
            &ctrl_u_bind,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::inherit())
        .spawn()
        .context("failed to spawn fzf")?;

    if let Some(mut stdin) = child.stdin.take() {
        for line in lines {
            writeln!(stdin, "{}", line).ok();
        }
    }

    child.wait().context("fzf wait")?;
    Ok(())
}

fn check_deps() -> Result<()> {
    if Command::new("fzf").arg("--version").output().is_err() {
        anyhow::bail!("pax: fzf is required\n  Install: sudo pacman -S fzf");
    }
    if Command::new("yay").arg("--version").output().is_err() {
        anyhow::bail!("pax: yay is required\n  Install from AUR: https://github.com/Jguer/yay");
    }
    Ok(())
}

fn show_splash() {
    print!("\x1b[?1049h\x1b[H\x1b[2J"); // Alternate screen + home + clear
    
    let logo_lines = vec![
        "███████╗██████╗ ██████╗ ██╗  ██╗      ██████╗   ████╗  ██╗  ██╗",
        "██╔════╝██╔══██╗██╔══██╗╚██╗██╔╝      ██╔══██║ ██╚ ██╗ ╚██╗██╔╝",
        "███████╗██║  ██║██████╔╝ ╚███╔╝ █████ ██████║ ██╚   ██║ ╚███╔╝",
        "╚════██║██║  ██║██╔══██╗ ██╔██╗       ██║     ████████║ ██╔██╗ ",
        "███████║██████╔╝██║  ██║██╔╝ ██╗      ██║     ██║   ██║██╔╝ ██╗",
        "╚══════╝╚═════╝ ╚═╝  ╚═╝╚═╝  ╚═╝      ╚═╝     ╚═╝   ╚═╝╚═╝  ╚═╝",
    ];

    let (width, height): (usize, usize) = if let Ok(o) = Command::new("stty").arg("size").arg("-F").arg("/dev/tty").output() {
        let s = String::from_utf8_lossy(&o.stdout);
        let parts: Vec<&str> = s.split_whitespace().collect();
        if parts.len() == 2 {
            (parts[1].parse().unwrap_or(80), parts[0].parse().unwrap_or(24))
        } else { (80, 24) }
    } else { (80, 24) };

    let start_y = height.saturating_sub(logo_lines.len()) / 2;
    
    for (i, line) in logo_lines.iter().enumerate() {
        let line_len = line.chars().count();
        let start_x = width.saturating_sub(line_len) / 2;
        let color = if i < 6 { BOLD_CYAN } else if i > 7 { BOLD_BLUE } else { RESET };
        print!("\x1b[{};{}H{}{}{}", start_y + i + 1, start_x + 1, color, line, RESET);
    }

    std::io::stdout().flush().ok();
    std::thread::sleep(std::time::Duration::from_millis(1000));
    print!("\x1b[?1049l"); // Exit alternate screen
    std::io::stdout().flush().ok();
}

// ── Main ─────────────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() -> Result<()> {
    // Set up Ctrl+C handler to ensure terminal is cleared on exit
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.ok();
        print!("{}[2J{}[1;1H", 27 as char, 27 as char); // Clear screen
        std::io::stdout().flush().ok();
        std::process::exit(0);
    });

    let mode = parse_mode();
    match mode {
        Mode::DumpAll => {
            let lines = load_all_lines().await?;
            let installed = get_installed();
            let lines = annotate_installed(lines, &installed);
            let stdout = std::io::stdout();
            let mut out = std::io::BufWriter::new(stdout.lock());
            for line in &lines {
                writeln!(out, "{}", line).ok();
            }
            return Ok(());
        }
        Mode::DumpInstalled => {
            let lines = build_installed_lines();
            let stdout = std::io::stdout();
            let mut out = std::io::BufWriter::new(stdout.lock());
            for line in &lines {
                writeln!(out, "{}", line).ok();
            }
            return Ok(());
        }
        Mode::Interactive => {}
    }

    check_deps()?;
    show_splash();

    let lines = load_all_lines().await?;
if lines.is_empty() {
        anyhow::bail!("pax: no packages found");
    }

    let installed = get_installed();
    let lines = annotate_installed(lines, &installed);
    let update_sh = update_sh_path();

    run_fzf(&lines, update_sh.as_ref())?;
    Ok(())
}
