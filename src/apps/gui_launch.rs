use std::env;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub enum GuiBackend {
    ReuseDisplay,
    Nested { compositor: String },
    Unavailable,
}

pub fn detect_backend() -> GuiBackend {
    if env::var_os("WAYLAND_DISPLAY").is_some() || env::var_os("DISPLAY").is_some() {
        return GuiBackend::ReuseDisplay;
    }

    if let Some(compositor) = find_compositor() {
        GuiBackend::Nested { compositor }
    } else {
        GuiBackend::Unavailable
    }
}

fn find_compositor() -> Option<String> {
    let path_str = env::var("PATH").ok()?;
    let path_dirs: Vec<PathBuf> = env::split_paths(&path_str).collect();

    let compositors = ["cage", "labwc", "weston"];
    for compositor in &compositors {
        for dir in &path_dirs {
            let candidate = dir.join(compositor);
            if candidate.is_file() && is_executable(&candidate) {
                return Some(compositor.to_string());
            }
        }
    }

    None
}

#[cfg(unix)]
fn is_executable(path: &PathBuf) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(metadata) = std::fs::metadata(path) {
        let mode = metadata.permissions().mode();
        (mode & 0o111) != 0
    } else {
        false
    }
}

#[cfg(not(unix))]
fn is_executable(_path: &PathBuf) -> bool {
    true
}

/// Spawn a GUI app. Ok((toast, Some(pid))) on success.
pub fn spawn_gui(command: &str, args: &[String]) -> Result<(String, Option<u32>), String> {
    match detect_backend() {
        GuiBackend::ReuseDisplay => {
            let child = Command::new(command)
                .args(args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to spawn {}: {}", command, e))?;
            let pid = child.id();
            Ok((format!("Started {} (pid {})", command, pid), Some(pid)))
        }
        GuiBackend::Nested { ref compositor } if compositor == "cage" => {
            let mut cmd = Command::new("cage");
            cmd.arg("--");
            cmd.arg(command);
            for arg in args {
                cmd.arg(arg);
            }
            let child = cmd
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to spawn cage: {}", e))?;
            let pid = child.id();
            Ok((
                format!("Started {} via cage (pid {})", command, pid),
                Some(pid),
            ))
        }
        GuiBackend::Nested { compositor } => Err(format!(
            "Found {} but nested spawn supports cage only in this slice. Set WAYLAND_DISPLAY/DISPLAY or install cage.",
            compositor
        )),
        GuiBackend::Unavailable => Err(
            "No graphical display. Install cage for nested GUI or set WAYLAND_DISPLAY/DISPLAY."
                .to_string(),
        ),
    }
}

/// Prefer cage > labwc > weston regardless of `path_hits` order (matches find_compositor).
pub fn pick_compositor<'a>(path_hits: &[&'a str]) -> Option<&'a str> {
    for prefer in ["cage", "labwc", "weston"] {
        if path_hits.iter().any(|&n| n == prefer) {
            return Some(prefer);
        }
    }
    None
}

pub fn cage_command_line(cmd: &str, args: &[String]) -> Vec<String> {
    let mut result = vec!["cage".to_string(), "--".to_string(), cmd.to_string()];
    result.extend(args.iter().cloned());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pick_compositor() {
        assert_eq!(pick_compositor(&["cage"]), Some("cage"));
        assert_eq!(pick_compositor(&["labwc"]), Some("labwc"));
        assert_eq!(pick_compositor(&["weston"]), Some("weston"));
        assert_eq!(pick_compositor(&[]), None);
        assert_eq!(pick_compositor(&["labwc", "cage"]), Some("cage"));
        assert_eq!(pick_compositor(&["cage", "labwc"]), Some("cage"));
        assert_eq!(
            pick_compositor(&["weston", "labwc", "cage"]),
            Some("cage")
        );
        assert_eq!(pick_compositor(&["weston", "labwc"]), Some("labwc"));
    }

    #[test]
    fn test_cage_command_line() {
        assert_eq!(
            cage_command_line("xterm", &[]),
            vec!["cage", "--", "xterm"]
        );
        assert_eq!(
            cage_command_line("firefox", &["-private".to_string()]),
            vec!["cage", "--", "firefox", "-private"]
        );
    }
}
