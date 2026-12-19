use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;

const MAX_PANES: usize = 6;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaneConfig {
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub layout: String,
    #[serde(default)]
    pub workspace: Option<u16>,
    #[serde(default)]
    pub panes: Vec<PaneConfig>,
}

impl LayoutConfig {
    /// Load `~/.config/desktop-tui/layouts/<name>.toml` (same config root as Theme).
    pub fn load(name: &str) -> Result<Self> {
        let layout_path = crate::theme::Theme::config_dir()
            .join("layouts")
            .join(format!("{}.toml", name));

        if !layout_path.exists() {
            anyhow::bail!("Layout file not found: {}", layout_path.display());
        }

        let content = fs::read_to_string(&layout_path)?;
        let mut config: LayoutConfig = toml::from_str(&content)?;
        validate_layout(&config.layout)?;

        // Cap panes at MAX_PANES
        if config.panes.len() > MAX_PANES {
            config.panes.truncate(MAX_PANES);
        }

        Ok(config)
    }
}

/// Validate that the layout name is one of the supported TileLayout variants
pub fn validate_layout(layout_name: &str) -> Result<()> {
    match layout_name {
        "single" | "vsplit" | "hsplit" | "monocle" | "master" | "vertical" | "horizontal" => {
            Ok(())
        }
        _ => anyhow::bail!(
            "Invalid layout '{}'. Supported layouts: single, vsplit, hsplit, monocle, master (aliases: vertical, horizontal)",
            layout_name
        ),
    }
}

/// Convert layout name string to TileLayout enum
pub fn layout_name_to_enum(name: &str) -> Result<crate::wm::TileLayout> {
    match name {
        "single" => Ok(crate::wm::TileLayout::Single),
        "vsplit" | "vertical" => Ok(crate::wm::TileLayout::VSplit),
        "hsplit" | "horizontal" => Ok(crate::wm::TileLayout::HSplit),
        "monocle" => Ok(crate::wm::TileLayout::Monocle),
        "master" => Ok(crate::wm::TileLayout::Master),
        _ => anyhow::bail!("Unknown layout: {}", name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_layout_without_panes() {
        let toml_str = r#"
layout = "vsplit"
workspace = 0
"#;
        let config: LayoutConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.layout, "vsplit");
        assert_eq!(config.workspace, Some(0));
        assert!(config.panes.is_empty());
    }

    #[test]
    fn test_parse_layout_with_panes() {
        let toml_str = r#"
layout = "vsplit"

[[panes]]
command = "bash"

[[panes]]
command = "bash"
title = "shell-2"
"#;
        let config: LayoutConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.layout, "vsplit");
        assert_eq!(config.panes.len(), 2);
        assert_eq!(config.panes[0].command, "bash");
        assert_eq!(config.panes[1].command, "bash");
        assert_eq!(config.panes[1].title, Some("shell-2".to_string()));
    }

    #[test]
    fn test_parse_layout_with_panes_and_args() {
        let toml_str = r#"
layout = "hsplit"

[[panes]]
command = "bash"
args = ["-lc", "htop"]
title = "htop"
"#;
        let config: LayoutConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.layout, "hsplit");
        assert_eq!(config.panes.len(), 1);
        assert_eq!(config.panes[0].command, "bash");
        assert_eq!(config.panes[0].args, vec!["-lc", "htop"]);
        assert_eq!(config.panes[0].title, Some("htop".to_string()));
    }
}
