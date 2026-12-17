use crate::config::{App, AppKind};
use anyhow::Result;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Split a desktop Exec value into argv, dropping field codes (`%u`, `%F`, …).
fn parse_exec_argv(exec: &str) -> Option<(String, Vec<String>)> {
    let mut argv: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => in_quotes = !in_quotes,
            '\\' if in_quotes => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ' ' | '\t' if !in_quotes => {
                if !cur.is_empty() {
                    argv.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        argv.push(cur);
    }
    argv.retain(|a| !(a.starts_with('%') && a.len() <= 2));
    let command = argv.first()?.clone();
    let args = argv.into_iter().skip(1).collect();
    Some((command, args))
}

/// Parse a .desktop file and extract Name, Exec, and Terminal fields.
/// Returns None if the file is invalid, lacks required fields, or has NoDisplay=true.
fn parse_desktop_file(path: &Path) -> Option<(String, String, Vec<String>, AppKind)> {
    let content = fs::read_to_string(path).ok()?;
    let mut name: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut terminal = false;
    let mut no_display = false;

    for line in content.lines() {
        let line = line.trim();

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if line.starts_with('[') && !line.starts_with("[Desktop Entry]") {
            break;
        }

        if let Some(eq_idx) = line.find('=') {
            let key = line[..eq_idx].trim();
            let value = line[eq_idx + 1..].trim();

            match key {
                "Name" => name = Some(value.to_string()),
                "Exec" => exec = Some(value.to_string()),
                "Terminal" => terminal = value.to_lowercase() == "true",
                "NoDisplay" => no_display = value.to_lowercase() == "true",
                _ => {}
            }
        }
    }

    if no_display || name.is_none() || exec.is_none() {
        return None;
    }

    let name = name?;
    let exec = exec?;
    let (command, args) = parse_exec_argv(&exec)?;
    let kind = if terminal { AppKind::Pty } else { AppKind::Gui };

    Some((name, command, args, kind))
}

/// Scan XDG data directories for .desktop files and parse them.
pub fn discover_desktop_apps() -> Result<Vec<App>> {
    let mut apps = Vec::new();
    let mut seen = HashMap::new();

    let xdg_data_dirs = get_xdg_data_dirs();

    for data_dir in xdg_data_dirs {
        let applications_dir = data_dir.join("applications");
        if !applications_dir.is_dir() {
            continue;
        }

        if let Ok(entries) = fs::read_dir(&applications_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |e| e == "desktop") {
                    if let Some((name, command, args, kind)) = parse_desktop_file(&path) {
                        if !seen.contains_key(&name) {
                            seen.insert(name.clone(), true);
                            apps.push(App {
                                name: name.clone(),
                                command,
                                args,
                                kind,
                                source: "desktop".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    Ok(apps)
}

/// Get all XDG data directories in the correct precedence order.
fn get_xdg_data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    // Add ~/.local/share/applications first (highest priority)
    if let Ok(home) = env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share"));
    }

    // Add $XDG_DATA_DIRS
    if let Ok(xdg_data_dirs) = env::var("XDG_DATA_DIRS") {
        for dir in xdg_data_dirs.split(':') {
            if !dir.is_empty() {
                dirs.push(PathBuf::from(dir));
            }
        }
    }

    // Add /usr/share/applications as fallback (lowest priority)
    dirs.push(PathBuf::from("/usr/share"));

    dirs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_desktop_file_valid() {
        let content = "[Desktop Entry]\nName=Test App\nExec=test-app\nTerminal=false\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-valid.desktop");
        let _ = fs::write(&temp_file, content);

        if let Some((_name, _exec, _args, kind)) = parse_desktop_file(&temp_file) {
            assert_eq!(kind, AppKind::Gui);
        } else {
            panic!("Failed to parse valid desktop file");
        }

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_terminal_true() {
        let content = "[Desktop Entry]\nName=Terminal App\nExec=bash\nTerminal=true\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-terminal-true.desktop");
        let _ = fs::write(&temp_file, content);

        if let Some((_name, _exec, _args, kind)) = parse_desktop_file(&temp_file) {
            assert_eq!(kind, AppKind::Pty);
        } else {
            panic!("Failed to parse terminal app");
        }

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_terminal_false() {
        let content = "[Desktop Entry]\nName=GUI App\nExec=firefox\nTerminal=false\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-terminal-false.desktop");
        let _ = fs::write(&temp_file, content);

        if let Some((_name, _exec, _args, kind)) = parse_desktop_file(&temp_file) {
            assert_eq!(kind, AppKind::Gui);
        } else {
            panic!("Failed to parse GUI app");
        }

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_no_display() {
        let content =
            "[Desktop Entry]\nName=Hidden App\nExec=hidden-app\nNoDisplay=true\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-no-display.desktop");
        let _ = fs::write(&temp_file, content);

        let result = parse_desktop_file(&temp_file);
        assert!(result.is_none(), "Should filter out NoDisplay=true");

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_missing_exec() {
        let content = "[Desktop Entry]\nName=Missing Exec\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-missing-exec.desktop");
        let _ = fs::write(&temp_file, content);

        let result = parse_desktop_file(&temp_file);
        assert!(result.is_none(), "Should reject missing Exec field");

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_missing_name() {
        let content = "[Desktop Entry]\nExec=app\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-missing-name.desktop");
        let _ = fs::write(&temp_file, content);

        let result = parse_desktop_file(&temp_file);
        assert!(result.is_none(), "Should reject missing Name field");

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_strips_exec_args() {
        let content = "[Desktop Entry]\nName=Firefox\nExec=firefox %u\nTerminal=false\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-exec-args.desktop");
        let _ = fs::write(&temp_file, content);

        if let Some((_name, exec, args, _)) = parse_desktop_file(&temp_file) {
            assert_eq!(exec, "firefox", "Should strip %u from Exec");
            assert!(args.is_empty(), "Field codes should not become args");
        } else {
            panic!("Failed to parse exec with args");
        }

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_keeps_real_args() {
        let content =
            "[Desktop Entry]\nName=Foo\nExec=flatpak run org.foo.Bar --safe\nTerminal=false\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-exec-keep-args.desktop");
        let _ = fs::write(&temp_file, content);

        let (name, exec, args, _) =
            parse_desktop_file(&temp_file).expect("parse flatpak Exec");
        assert_eq!(name, "Foo");
        assert_eq!(exec, "flatpak");
        assert_eq!(args, vec!["run", "org.foo.Bar", "--safe"]);

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_case_insensitive_terminal() {
        let content = "[Desktop Entry]\nName=App\nExec=test\nTerminal=TRUE\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-case-terminal.desktop");
        let _ = fs::write(&temp_file, content);

        if let Some((_, _, _, kind)) = parse_desktop_file(&temp_file) {
            assert_eq!(kind, AppKind::Pty, "Terminal should be case-insensitive");
        } else {
            panic!("Failed to parse case-insensitive terminal");
        }

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_parse_desktop_file_case_insensitive_no_display() {
        let content = "[Desktop Entry]\nName=Hidden\nExec=test\nNoDisplay=TRUE\n";
        let temp_file = std::path::PathBuf::from("/tmp/test-case-nodisplay.desktop");
        let _ = fs::write(&temp_file, content);

        let result = parse_desktop_file(&temp_file);
        assert!(
            result.is_none(),
            "NoDisplay should be case-insensitive"
        );

        let _ = fs::remove_file(&temp_file);
    }

    #[test]
    fn test_discover_desktop_apps_dedup() {
        // This test verifies that discover_desktop_apps doesn't panic and handles dedup.
        // It won't create real apps in the test environment, but it exercises the logic.
        match discover_desktop_apps() {
            Ok(apps) => {
                // If system has desktop files, verify no duplicates
                let mut names = std::collections::HashSet::new();
                for app in &apps {
                    assert!(
                        names.insert(&app.name),
                        "Duplicate app name found: {}",
                        app.name
                    );
                }
            }
            Err(e) => panic!("discover_desktop_apps failed: {}", e),
        }
    }

    #[test]
    fn test_get_xdg_data_dirs() {
        let dirs = get_xdg_data_dirs();
        assert!(!dirs.is_empty(), "Should have at least one data dir");
        // Should include /usr/share as fallback
        assert!(
            dirs.iter().any(|d| d.ends_with("share")),
            "Should include /usr/share fallback"
        );
    }

    #[test]
    fn test_parse_desktop_file_whitespace_handling() {
        let content = "[Desktop Entry]\nName = Whitespace App \nExec = test-app \nTerminal = false \n";
        let temp_file = std::path::PathBuf::from("/tmp/test-whitespace.desktop");
        let _ = fs::write(&temp_file, content);

        if let Some((name, exec, args, _)) = parse_desktop_file(&temp_file) {
            assert_eq!(name, "Whitespace App");
            assert_eq!(exec, "test-app");
            assert!(args.is_empty());
        } else {
            panic!("Failed to parse with whitespace");
        }

        let _ = fs::remove_file(&temp_file);
    }
}
