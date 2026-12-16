use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWindow {
    pub title: String,
    pub command: String,
    pub cwd: Option<String>,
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
}

fn default_layout() -> String {
    "single".to_string()
}

pub fn session_dir() -> Result<PathBuf> {
    let state_home = std::env::var("XDG_STATE_HOME")
        .unwrap_or_else(|_| format!("{}/.local/state", std::env::var("HOME").unwrap_or_else(|_| ".".to_string())));
    let dir = PathBuf::from(state_home).join("desktop-tui");
    fs::create_dir_all(&dir)?;
    Ok(dir)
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
        };
        let json = serde_json::to_string(&window).unwrap();
        let back: SavedWindow = serde_json::from_str(&json).unwrap();
        assert_eq!(back.cwd.as_deref(), Some("/tmp"));
        assert_eq!(back.title, "bash");
    }
}
