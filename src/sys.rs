use anyhow::Result;
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub async fn find_binaries(query: &str) -> Result<Vec<String>> {
    let paths = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/local/bin".to_string());

    let mut binaries = HashSet::new();

    for path_str in paths.split(':') {
        if let Ok(entries) = std::fs::read_dir(path_str) {
            for entry in entries.flatten() {
                if let Ok(metadata) = entry.metadata() {
                    if metadata.is_file() && is_executable(&metadata) {
                        if let Some(name) = entry.file_name().to_str() {
                            binaries.insert(name.to_string());
                        }
                    }
                }
            }
        }
    }

    let mut results: Vec<String> = binaries.into_iter().collect();

    if !query.is_empty() {
        let matcher = SkimMatcherV2::default();
        results.sort_by(|a, b| {
            let score_a = matcher.fuzzy_match(a, query).unwrap_or(0);
            let score_b = matcher.fuzzy_match(b, query).unwrap_or(0);
            score_b.cmp(&score_a)
        });
        results.retain(|name| matcher.fuzzy_match(name, query).is_some());
    } else {
        results.sort();
    }

    Ok(results.into_iter().take(50).collect())
}

#[cfg(unix)]
fn is_executable(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let permissions = metadata.permissions();
    (permissions.mode() & 0o111) != 0
}

#[cfg(not(unix))]
fn is_executable(_metadata: &std::fs::Metadata) -> bool {
    true
}

/// Host name for the status bar (`/etc/hostname`, then env).
pub fn hostname() -> String {
    if let Ok(s) = fs::read_to_string("/etc/hostname") {
        let t = s.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("HOST"))
        .unwrap_or_else(|_| "localhost".to_string())
}

/// 1-minute load average from `/proc/loadavg`.
pub fn loadavg_1() -> Option<f32> {
    let s = fs::read_to_string("/proc/loadavg").ok()?;
    s.split_whitespace().next()?.parse().ok()
}

/// Used / total memory in MiB (MemTotal − MemAvailable).
pub fn mem_used_total_mib() -> Option<(u64, u64)> {
    let s = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb: Option<u64> = None;
    let mut avail_kb: Option<u64> = None;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next()?.parse().ok();
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next()?.parse().ok();
        }
    }
    let total = total_kb? / 1024;
    let avail = avail_kb? / 1024;
    let used = total.saturating_sub(avail);
    Some((used, total))
}

/// Recent system generation numbers, newest first (e.g. [169, 168, 167]).
pub fn list_nixos_generations(limit: usize) -> Vec<u64> {
    let dir = Path::new("/nix/var/nix/profiles");
    let mut gens = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return gens;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        // Match system-N-link
        let Some(rest) = name.strip_prefix("system-") else { continue };
        let Some(num) = rest.strip_suffix("-link") else { continue };
        if let Ok(n) = num.parse::<u64>() {
            gens.push(n);
        }
    }
    gens.sort_unstable_by(|a, b| b.cmp(a)); // newest first
    gens.truncate(limit);
    gens
}

/// NixOS system generation label, e.g. `gen 169`.
pub fn get_nixos_generation() -> Option<String> {
    if Path::new("/etc/os-release").exists() {
        if let Ok(content) = fs::read_to_string("/etc/os-release") {
            let is_nixos = content.lines().any(|l| {
                l == "ID=nixos" || l.starts_with("ID=nixos") || l.contains("NixOS")
            });
            if !is_nixos {
                return None;
            }
        }
    } else {
        return None;
    }

    // System profile: system-N-link (preferred).
    let system_profile = Path::new("/nix/var/nix/profiles/system");
    if let Ok(target) = fs::read_link(system_profile) {
        if let Some(name) = target.file_name().and_then(|n| n.to_str()) {
            if let Some(num) = name
                .strip_prefix("system-")
                .and_then(|s| s.strip_suffix("-link"))
            {
                return Some(format!("gen {}", num));
            }
            return Some(name.to_string());
        }
    }

    // Fallback: user HM / legacy links.
    let home = std::env::var("HOME").ok()?;
    for rel in [".local/state/nix/profiles/home-manager", ".local/profile"] {
        let link = Path::new(&home).join(rel);
        if let Ok(target) = fs::read_link(&link) {
            if let Some(name) = target.file_name().and_then(|n| n.to_str()) {
                return Some(name.to_string());
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_nonempty() {
        assert!(!hostname().is_empty());
    }

    #[test]
    fn loadavg_parses_on_linux() {
        assert!(loadavg_1().is_some());
    }

    #[test]
    fn meminfo_parses_on_linux() {
        let (used, total) = mem_used_total_mib().expect("meminfo");
        assert!(total > 0);
        assert!(used <= total);
    }

    #[test]
    fn list_nixos_generations_sorted() {
        if !Path::new("/nix/var/nix/profiles").exists() {
            return;
        }
        let gens = list_nixos_generations(5);
        // Check sorted descending (newest first)
        for window in gens.windows(2) {
            assert!(window[0] >= window[1], "generations not sorted descending");
        }
        // Check uniqueness
        let mut seen = std::collections::HashSet::new();
        for &gen in &gens {
            assert!(seen.insert(gen), "duplicate generation");
        }
    }
}
