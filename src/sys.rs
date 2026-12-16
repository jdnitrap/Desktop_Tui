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

pub fn get_nixos_generation() -> Option<String> {
    if Path::new("/etc/os-release").exists() {
        if let Ok(content) = fs::read_to_string("/etc/os-release") {
            if !content.contains("nixos") {
                return None;
            }
        }
    }

    let home = std::env::var("HOME").ok()?;
    let generation_link = Path::new(&home).join(".local/share/nixos");

    if generation_link.exists() {
        if let Ok(target) = fs::read_link(&generation_link) {
            if let Some(name) = target.file_name() {
                if let Some(name_str) = name.to_str() {
                    return Some(name_str.to_string());
                }
            }
        }
    }

    let profile_link = Path::new(&home).join(".local/profile");
    if profile_link.exists() {
        if let Ok(target) = fs::read_link(&profile_link) {
            if let Some(name) = target.file_name() {
                if let Some(name_str) = name.to_str() {
                    return Some(name_str.to_string());
                }
            }
        }
    }

    None
}
