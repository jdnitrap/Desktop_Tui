use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutConfig {
    pub layout: String,
    #[serde(default)]
    pub workspace: Option<u16>,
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
        let config: LayoutConfig = toml::from_str(&content)?;
        validate_layout(&config.layout)?;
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
