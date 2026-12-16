use crate::theme::ThemeMode;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::process::Command;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppKind {
    Pty,
    Gui,
    Shell,
}

impl Default for AppKind {
    fn default() -> Self {
        AppKind::Pty
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub kind: AppKind,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub theme: ThemeMode,
    pub active_workspace: usize,
    #[serde(default)]
    pub apps: Vec<App>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: ThemeMode::default(),
            active_workspace: 0,
            apps: Vec::new(),
        }
    }
}

impl Config {
    pub fn load() -> Result<Self> {
        let config_path = crate::theme::Theme::config_path();

        if config_path.exists() {
            let content = fs::read_to_string(&config_path)?;
            let config: Config = toml::from_str(&content)?;
            Ok(config)
        } else {
            Ok(Config::default())
        }
    }

    pub fn save(&self) -> Result<()> {
        let config_dir = crate::theme::Theme::config_dir();
        let config_path = crate::theme::Theme::config_path();

        fs::create_dir_all(&config_dir)?;
        let content = toml::to_string_pretty(&self)?;
        fs::write(&config_path, content)?;

        Ok(())
    }

    pub fn discover_apps() -> Result<Vec<App>> {
        let mut apps = Vec::new();
        let mut seen = HashMap::new();

        if let Ok(path_var) = std::env::var("PATH") {
            for path_dir in path_var.split(':') {
                if let Ok(entries) = fs::read_dir(path_dir) {
                    for entry in entries.flatten() {
                        if let Ok(metadata) = entry.metadata() {
                            if metadata.is_file() && is_executable(&metadata) {
                                if let Some(name) = entry.file_name().to_str() {
                                    if !seen.contains_key(name) {
                                        seen.insert(name.to_string(), true);
                                        apps.push(App {
                                            name: name.to_string(),
                                            command: name.to_string(),
                                            args: Vec::new(),
                                            kind: AppKind::Pty,
                                            source: "path".to_string(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        if let Ok(flatpak_output) = Command::new("flatpak")
            .args(&["list", "--app", "--columns=application"])
            .output()
        {
            if flatpak_output.status.success() {
                let output_str = String::from_utf8_lossy(&flatpak_output.stdout);
                for line in output_str.lines().skip(1) {
                    let app_id = line.trim();
                    if !app_id.is_empty() && !seen.contains_key(app_id) {
                        seen.insert(app_id.to_string(), true);
                        apps.push(App {
                            name: app_id.to_string(),
                            command: "flatpak".to_string(),
                            args: vec!["run".to_string(), app_id.to_string()],
                            kind: AppKind::Gui,
                            source: "flatpak".to_string(),
                        });
                    }
                }
            }
        }

        Ok(apps)
    }
}

#[cfg(unix)]
fn is_executable(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable(_metadata: &fs::Metadata) -> bool {
    false
}
