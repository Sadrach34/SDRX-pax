use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::os::unix::process::CommandExt;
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
                .map(|t| {
                    t.duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                })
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
            if parts.len() == 3 {
                let name = parts[1].trim();
                if installed.contains(name) {
                    let version_with_marker = format!("{}{}", parts[2], INSTALLED_MARKER);
                    // rebuild line with annotated version
                    return format!("{}\t{}\t{}", parts[0], parts[1], version_with_marker);
                }
            }
            line
        })
        .collect()
}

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

fn run_fzf(lines: &[String]) -> Result<Vec<String>> {
    let preview_cmd =
        "pacman -Si {2} 2>/dev/null || yay -Si {2} 2>/dev/null || echo 'Package not found'";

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
            "TAB: select  ENTER: install  ESC: abort  CTRL-A: select all",
            "--layout",
            "reverse",
            "--border",
            "rounded",
            "--bind",
            "ctrl-a:select-all",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("failed to spawn fzf")?;

    if let Some(mut stdin) = child.stdin.take() {
        for line in lines {
            writeln!(stdin, "{}", line).ok();
        }
    }

    let output = child.wait_with_output().context("fzf wait")?;

    match output.status.code() {
        Some(0) => {}
        Some(1) | Some(130) => return Ok(vec![]), // no match or ESC
        _ => return Ok(vec![]),
    }

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(stdout.lines().map(|l| l.to_string()).collect())
}

fn parse_selections(fzf_lines: &[String]) -> Vec<String> {
    fzf_lines
        .iter()
        .filter(|l| !l.is_empty())
        .filter_map(|l| l.split('\t').nth(1).map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect()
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

fn install(packages: &[String]) -> ! {
    eprintln!(
        "pax: installing {} package{}...",
        packages.len(),
        if packages.len() == 1 { "" } else { "s" }
    );
    let err = Command::new("yay").arg("-S").args(packages).exec();
    eprintln!("pax: exec failed: {err}");
    std::process::exit(1);
}

#[tokio::main]
async fn main() -> Result<()> {
    check_deps()?;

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

    let lines = if lines.is_empty() {
        eprintln!("pax: refreshing package list...");
        let fresh = build_lines().await?;
        if let Err(e) = write_cache(&fresh) {
            eprintln!("pax: warning: could not write cache: {e}");
        }
        fresh
    } else {
        lines
    };

    if lines.is_empty() {
        anyhow::bail!("pax: no packages found");
    }

    let installed = get_installed();
    let lines = annotate_installed(lines, &installed);

    let selected = run_fzf(&lines)?;
    let packages = parse_selections(&selected);

    if packages.is_empty() {
        return Ok(());
    }

    install(&packages);
}
