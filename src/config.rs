use crate::theme::ThemeMode;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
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

fn merge_apps(apps_d: Vec<App>, config_apps: Vec<App>, path_apps: Vec<App>) -> Vec<App> {
    let mut result = Vec::new();
    let mut seen = HashMap::new();

    for app in apps_d {
        if !app.name.is_empty() && !app.command.is_empty() {
            seen.insert(app.name.clone(), true);
            let mut app = app;
            app.source = "apps.d".into();
            result.push(app);
        }
    }

    for app in config_apps {
        if !app.name.is_empty() && !app.command.is_empty() && !seen.contains_key(&app.name) {
            seen.insert(app.name.clone(), true);
            let mut app = app;
            app.source = "config".into();
            result.push(app);
        }
    }

    for app in path_apps {
        if !seen.contains_key(&app.name) {
            seen.insert(app.name.clone(), true);
            result.push(app);
        }
    }

    result
}

impl Config {
    fn load_apps_d(config_dir: &Path) -> Vec<App> {
        let apps_d_dir = config_dir.join("apps.d");
        let mut all_apps = Vec::new();

        if let Ok(entries) = fs::read_dir(&apps_d_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().map_or(false, |e| e == "toml") {
                    if let Ok(content) = fs::read_to_string(&path) {
                        #[derive(Deserialize)]
                        struct AppsList {
                            #[serde(default)]
                            apps: Vec<App>,
                        }
                        if let Ok(parsed) = toml::from_str::<AppsList>(&content) {
                            all_apps.extend(parsed.apps);
                        }
                    }
                }
            }
        }

        all_apps
    }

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
        let config = Config::load().unwrap_or_default();
        let apps_d = Config::load_apps_d(&crate::theme::Theme::config_dir());

        let mut path_apps = Vec::new();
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
                                        path_apps.push(App {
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
                        path_apps.push(App {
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

        let merged = merge_apps(apps_d, config.apps, path_apps);
        Ok(merged)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_apps() {
        let config_app = App {
            name: "hello".to_string(),
            command: "hello".to_string(),
            args: vec![],
            kind: AppKind::Pty,
            source: String::new(),
        };

        let path_hello = App {
            name: "hello".to_string(),
            command: "hello".to_string(),
            args: vec![],
            kind: AppKind::Pty,
            source: "path".to_string(),
        };

        let path_world = App {
            name: "world".to_string(),
            command: "world".to_string(),
            args: vec![],
            kind: AppKind::Pty,
            source: "path".to_string(),
        };

        let result = merge_apps(vec![], vec![config_app], vec![path_hello, path_world]);

        assert_eq!(result.len(), 2);
        assert_eq!(result[0].name, "hello");
        assert_eq!(result[0].source, "config");
        assert_eq!(result[1].name, "world");
        assert_eq!(result[1].source, "path");
    }

    #[test]
    fn test_merge_apps_skip_empty() {
        let empty_app = App {
            name: String::new(),
            command: "cmd".to_string(),
            args: vec![],
            kind: AppKind::Pty,
            source: String::new(),
        };

        let valid_app = App {
            name: "valid".to_string(),
            command: "valid".to_string(),
            args: vec![],
            kind: AppKind::Pty,
            source: String::new(),
        };

        let result = merge_apps(vec![], vec![empty_app, valid_app], vec![]);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "valid");
    }
}
