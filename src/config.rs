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
pub struct DesktopIcon {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowRule {
    /// Substring match against command (case-sensitive)
    #[serde(default)]
    pub command: Option<String>,
    /// Substring match against app name
    #[serde(default)]
    pub name: Option<String>,
    /// 0-based workspace index 0..3
    #[serde(default)]
    pub workspace: Option<usize>,
    /// Custom window title
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub theme: ThemeMode,
    #[serde(default)]
    pub active_workspace: usize,
    #[serde(default)]
    pub apps: Vec<App>,
    #[serde(default)]
    pub rules: Vec<WindowRule>,
    #[serde(default = "default_hints")]
    pub hints: bool,
    #[serde(default = "default_hints_position")]
    pub hints_position: String,
    #[serde(default)]
    pub default_layout: Option<String>,
    #[serde(default)]
    pub web_token: Option<String>,
    #[serde(default)]
    pub rebuild_privileged: bool,
    #[serde(default = "default_wallpaper")]
    pub wallpaper: String,
    #[serde(default)]
    pub dock_icons: bool,
    #[serde(default)]
    pub wallpaper_path: Option<String>,
    #[serde(default)]
    pub dock_icon_paths: Vec<String>,
    #[serde(default)]
    pub desktop_icons: Vec<DesktopIcon>,
}

fn default_hints() -> bool {
    true
}

fn default_hints_position() -> String {
    "bottom".to_string()
}

fn default_wallpaper() -> String {
    "none".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Config {
            theme: ThemeMode::default(),
            active_workspace: 0,
            apps: Vec::new(),
            rules: Vec::new(),
            hints: true,
            hints_position: "bottom".to_string(),
            default_layout: None,
            web_token: None,
            rebuild_privileged: false,
            wallpaper: "none".to_string(),
            dock_icons: false,
            wallpaper_path: None,
            dock_icon_paths: Vec::new(),
            desktop_icons: Vec::new(),
        }
    }
}

fn merge_apps(apps_d: Vec<App>, config_apps: Vec<App>, path_apps: Vec<App>, desktop_apps: Vec<App>) -> Vec<App> {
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

    for app in desktop_apps {
        if !seen.contains_key(&app.name) {
            seen.insert(app.name.clone(), true);
            result.push(app);
        }
    }

    result
}

pub fn match_rule<'a>(rules: &'a [WindowRule], app_name: &str, command: &str) -> Option<&'a WindowRule> {
    for rule in rules {
        let command_matches = rule.command.as_ref().map_or(true, |cmd| command.contains(cmd.as_str()));
        let name_matches = rule.name.as_ref().map_or(true, |n| app_name.contains(n.as_str()));

        if command_matches && name_matches {
            return Some(rule);
        }
    }
    None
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

        // Discover .desktop file apps
        let desktop_apps = crate::apps::discover_desktop_apps().unwrap_or_default();

        let merged = merge_apps(apps_d, config.apps, path_apps, desktop_apps);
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

        let result = merge_apps(vec![], vec![config_app], vec![path_hello, path_world], vec![]);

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

        let result = merge_apps(vec![], vec![empty_app, valid_app], vec![], vec![]);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "valid");
    }

    #[test]
    fn test_match_rule_command_substring() {
        let rules = vec![WindowRule {
            command: Some("btop".to_string()),
            name: None,
            workspace: Some(2),
            title: Some("Monitor".to_string()),
        }];

        let matched = match_rule(&rules, "btop", "btop");
        assert!(matched.is_some());
        assert_eq!(matched.unwrap().workspace, Some(2));
    }

    #[test]
    fn test_match_rule_command_contains() {
        let rules = vec![WindowRule {
            command: Some("bash".to_string()),
            name: None,
            workspace: Some(1),
            title: None,
        }];

        let matched = match_rule(&rules, "bash", "/usr/bin/bash");
        assert!(matched.is_some());
        assert_eq!(matched.unwrap().workspace, Some(1));
    }

    #[test]
    fn test_match_rule_name_substring() {
        let rules = vec![WindowRule {
            command: None,
            name: Some("editor".to_string()),
            workspace: Some(0),
            title: None,
        }];

        let matched = match_rule(&rules, "my-editor", "editor");
        assert!(matched.is_some());
        assert_eq!(matched.unwrap().workspace, Some(0));
    }

    #[test]
    fn test_match_rule_no_match() {
        let rules = vec![WindowRule {
            command: Some("xyz".to_string()),
            name: None,
            workspace: Some(2),
            title: None,
        }];

        let matched = match_rule(&rules, "app", "cmd");
        assert!(matched.is_none());
    }

    #[test]
    fn test_match_rule_both_fields_must_match() {
        let rules = vec![WindowRule {
            command: Some("bash".to_string()),
            name: Some("shell".to_string()),
            workspace: Some(1),
            title: None,
        }];

        let matched = match_rule(&rules, "other", "/usr/bin/bash");
        assert!(matched.is_none());

        let matched = match_rule(&rules, "shell-app", "/bin/sh");
        assert!(matched.is_none());

        let matched = match_rule(&rules, "shell-app", "/usr/bin/bash");
        assert!(matched.is_some());
    }

    #[test]
    fn test_match_rule_first_matching() {
        let rules = vec![
            WindowRule {
                command: Some("bash".to_string()),
                name: None,
                workspace: Some(1),
                title: None,
            },
            WindowRule {
                command: Some("bash".to_string()),
                name: None,
                workspace: Some(2),
                title: None,
            },
        ];

        let matched = match_rule(&rules, "bash", "bash");
        assert!(matched.is_some());
        assert_eq!(matched.unwrap().workspace, Some(1));
    }

    #[test]
    fn test_merge_apps_dedup_desktop() {
        let config_app = App {
            name: "myapp".to_string(),
            command: "myapp".to_string(),
            args: vec![],
            kind: AppKind::Pty,
            source: "config".to_string(),
        };

        let desktop_app = App {
            name: "myapp".to_string(),
            command: "myapp-gui".to_string(),
            args: vec![],
            kind: AppKind::Gui,
            source: "desktop".to_string(),
        };

        let result = merge_apps(vec![], vec![config_app], vec![], vec![desktop_app]);

        // Should prefer config over desktop
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "myapp");
        assert_eq!(result[0].source, "config");
        assert_eq!(result[0].kind, AppKind::Pty);
    }

    #[test]
    fn test_merge_apps_desktop_adds_unique() {
        let path_app = App {
            name: "pathapp".to_string(),
            command: "pathapp".to_string(),
            args: vec![],
            kind: AppKind::Pty,
            source: "path".to_string(),
        };

        let desktop_app = App {
            name: "desktopapp".to_string(),
            command: "desktopapp".to_string(),
            args: vec![],
            kind: AppKind::Gui,
            source: "desktop".to_string(),
        };

        let result = merge_apps(vec![], vec![], vec![path_app], vec![desktop_app]);

        // Both should be included since they have different names
        assert_eq!(result.len(), 2);
        assert!(result.iter().any(|a| a.name == "pathapp"));
        assert!(result.iter().any(|a| a.name == "desktopapp"));
    }
}
