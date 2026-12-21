use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use crate::daemon;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedWindow {
    pub title: String,
    pub command: String,
    pub cwd: Option<String>,
    #[serde(default)]
    pub title_locked: bool,
    #[serde(default)]
    pub is_floating: bool,
    #[serde(default)]
    pub float_ox: Option<i16>,
    #[serde(default)]
    pub float_oy: Option<i16>,
    #[serde(default)]
    pub float_w: Option<u16>,
    #[serde(default)]
    pub float_h: Option<u16>,
    #[serde(default)]
    pub is_gui: bool,
    #[serde(default)]
    pub gui_pid: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWorkspace {
    pub windows: Vec<SavedWindow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub workspaces: Vec<SavedWorkspace>,
    pub active_workspace: usize,
    pub theme: String,
    #[serde(default = "default_layout")]
    pub layout: String,
    #[serde(default = "default_workspace_layouts")]
    pub workspace_layouts: Vec<String>,
    #[serde(default = "default_split_ratio")]
    pub split_ratio: u8,
    #[serde(default)]
    pub stack_weights: Vec<u8>,
    #[serde(default)]
    pub scratch: Option<SavedWindow>,
}

fn default_layout() -> String {
    "single".to_string()
}

fn default_workspace_layouts() -> Vec<String> {
    vec!["single".to_string(); 4]
}

fn default_split_ratio() -> u8 {
    5
}

pub fn session_dir() -> Result<PathBuf> {
    daemon::session_state_dir()
}

pub fn save_session(session: &SavedSession) -> Result<()> {
    let dir = session_dir()?;
    let path = dir.join("session.json");
    let json = serde_json::to_string_pretty(&session)?;
    fs::write(path, json)?;
    Ok(())
}

pub fn load_session() -> Result<SavedSession> {
    let dir = session_dir()?;
    let path = dir.join("session.json");
    if !path.exists() {
        return Ok(SavedSession {
            workspaces: vec![SavedWorkspace { windows: vec![] }; 4],
            active_workspace: 0,
            theme: "night".to_string(),
            layout: "single".to_string(),
            workspace_layouts: vec!["single".to_string(); 4],
            split_ratio: 5,
            stack_weights: Vec::new(),
            scratch: None,
        });
    }
    let json = fs::read_to_string(path)?;
    let session = serde_json::from_str(&json)?;
    Ok(session)
}

pub fn spawn_argv_for_saved(command: &str) -> (String, Vec<String>) {
    let trimmed = command.trim();

    if trimmed.is_empty() {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        return (shell, Vec::new());
    }

    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.is_empty() {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        return (shell, Vec::new());
    }

    let program = parts[0].to_string();
    let args: Vec<String> = parts.iter().skip(1).map(|s| s.to_string()).collect();

    (program, args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spawn_argv_for_saved_single_token() {
        let (program, args) = spawn_argv_for_saved("/bin/bash");
        assert_eq!(program, "/bin/bash");
        assert!(args.is_empty());
    }

    #[test]
    fn test_spawn_argv_for_saved_with_args() {
        let (program, args) = spawn_argv_for_saved("bash -l -i");
        assert_eq!(program, "bash");
        assert_eq!(args, vec!["-l", "-i"]);
    }

    #[test]
    fn test_spawn_argv_for_saved_empty() {
        let (program, args) = spawn_argv_for_saved("");
        assert!(!program.is_empty());
        assert!(args.is_empty());
    }

    #[test]
    fn test_spawn_argv_for_saved_whitespace_only() {
        let (program, args) = spawn_argv_for_saved("   ");
        assert!(!program.is_empty());
        assert!(args.is_empty());
    }

    #[test]
    fn saved_window_cwd_round_trip() {
        let window = SavedWindow {
            title: "bash".into(),
            command: "/bin/bash".into(),
            cwd: Some("/tmp".into()),
            title_locked: false,
            is_floating: false,
            float_ox: None,
            float_oy: None,
            float_w: None,
            float_h: None,
            is_gui: false,
            gui_pid: None,
        };
        let json = serde_json::to_string(&window).unwrap();
        let back: SavedWindow = serde_json::from_str(&json).unwrap();
        assert_eq!(back.cwd.as_deref(), Some("/tmp"));
        assert_eq!(back.title, "bash");
        assert_eq!(back.title_locked, false);
        assert_eq!(back.is_floating, false);
    }

    #[test]
    fn saved_window_title_locked_round_trip() {
        let window = SavedWindow {
            title: "custom".into(),
            command: "/bin/bash".into(),
            cwd: None,
            title_locked: true,
            is_floating: false,
            float_ox: None,
            float_oy: None,
            float_w: None,
            float_h: None,
            is_gui: false,
            gui_pid: None,
        };
        let json = serde_json::to_string(&window).unwrap();
        let back: SavedWindow = serde_json::from_str(&json).unwrap();
        assert_eq!(back.title, "custom");
        assert_eq!(back.title_locked, true);
        assert_eq!(back.is_floating, false);
    }

    #[test]
    fn saved_window_title_locked_default() {
        // Verify that old sessions without title_locked deserialize correctly
        let json = r#"{"title":"bash","command":"/bin/bash","cwd":"/tmp"}"#;
        let back: SavedWindow = serde_json::from_str(json).unwrap();
        assert_eq!(back.title, "bash");
        assert_eq!(back.title_locked, false); // defaults to false
        assert_eq!(back.is_floating, false); // defaults to false
    }

    #[test]
    fn saved_window_is_floating_round_trip() {
        let window = SavedWindow {
            title: "floating".into(),
            command: "/bin/bash".into(),
            cwd: None,
            title_locked: false,
            is_floating: true,
            float_ox: None,
            float_oy: None,
            float_w: None,
            float_h: None,
            is_gui: false,
            gui_pid: None,
        };
        let json = serde_json::to_string(&window).unwrap();
        let back: SavedWindow = serde_json::from_str(&json).unwrap();
        assert_eq!(back.title, "floating");
        assert_eq!(back.is_floating, true);
    }

    #[test]
    fn saved_window_is_floating_default() {
        // Verify that old sessions without is_floating deserialize correctly
        let json = r#"{"title":"bash","command":"/bin/bash","cwd":null,"title_locked":false}"#;
        let back: SavedWindow = serde_json::from_str(json).unwrap();
        assert_eq!(back.title, "bash");
        assert_eq!(back.is_floating, false); // defaults to false
    }

    #[test]
    fn saved_session_without_scratch_deserializes() {
        // Verify that old sessions without scratch field deserialize correctly
        let json = r#"{
            "workspaces": [{"windows": []}],
            "active_workspace": 0,
            "theme": "night",
            "layout": "single",
            "workspace_layouts": ["single"],
            "split_ratio": 5,
            "stack_weights": []
        }"#;
        let session: SavedSession = serde_json::from_str(json).unwrap();
        assert_eq!(session.theme, "night");
        assert_eq!(session.scratch, None); // defaults to None
    }

    #[test]
    fn saved_session_with_scratch_round_trip() {
        let scratch_window = SavedWindow {
            title: "scratch".into(),
            command: "/bin/bash".into(),
            cwd: Some("/home".into()),
            title_locked: false,
            is_floating: false,
            float_ox: None,
            float_oy: None,
            float_w: None,
            float_h: None,
            is_gui: false,
            gui_pid: None,
        };
        let session = SavedSession {
            workspaces: vec![SavedWorkspace { windows: vec![] }; 4],
            active_workspace: 0,
            theme: "night".to_string(),
            layout: "single".to_string(),
            workspace_layouts: vec!["single".to_string(); 4],
            split_ratio: 5,
            stack_weights: Vec::new(),
            scratch: Some(scratch_window.clone()),
        };
        let json = serde_json::to_string(&session).unwrap();
        let back: SavedSession = serde_json::from_str(&json).unwrap();
        assert!(back.scratch.is_some());
        let scratch = back.scratch.unwrap();
        assert_eq!(scratch.title, "scratch");
        assert_eq!(scratch.cwd.as_deref(), Some("/home"));
    }
}
