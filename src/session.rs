use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use crate::daemon;

#[derive(Debug, Clone, Serialize, Deserialize)]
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
        });
    }
    let json = fs::read_to_string(path)?;
    let session = serde_json::from_str(&json)?;
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
