use crate::terminal::TerminalGrid;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedKeyEvent {
    pub key_code: String,
    pub modifiers: u8,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializedMouseEvent {
    pub column: u16,
    pub row: u16,
    pub button: u8,
    pub kind: String,
    /// Terminal size from the attach client (for pane hit-testing).
    #[serde(default)]
    pub cols: u16,
    #[serde(default)]
    pub rows: u16,
    /// Chrome offset: workspace_y (1 or 2).
    #[serde(default)]
    pub chrome_top: u16,
    /// Chrome bottom rows: dock + hints if bottom (1 or 2).
    #[serde(default)]
    pub chrome_bottom: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Key(SerializedKeyEvent),
    Mouse(SerializedMouseEvent),
    Detach,
    /// Stop the daemon process: save session, drop listeners, remove socket.
    Shutdown,
    /// Spawn a new window running `command` with `args`. Optional workspace and title from rules.
    Launch {
        command: String,
        args: Vec<String>,
        #[serde(default)]
        workspace: Option<usize>,
        #[serde(default)]
        title: Option<String>,
    },
    QueryPs,
    QueryClients,
    Resize { cols: u16, rows: u16 },
    DumpGrid,
    /// Ask the daemon for a StateUpdate (UI clients). CLI tools skip this.
    Sync,
    /// Paste UTF-8 text into the focused PTY (middle-click / clipboard).
    Paste { text: String },
    /// Focus a window: switch workspace then focus index within that workspace.
    FocusWindow {
        workspace_idx: usize,
        window_idx: usize,
    },
    /// Send a notification toast to all attach clients.
    Notify { text: String },
    /// Toggle scratch pane.
    ToggleScratch,
    /// Focus scratch pane.
    FocusScratch,
    /// Focus tiles (unfocus scratch).
    FocusTiles,
    /// Set theme: "night" or "print"
    SetTheme { theme: String },
    /// Toggle broadcast mode
    ToggleBroadcast,
    /// Set the focused window's title
    SetWindowTitle { title: String },
    /// Request scrollback history for copy mode
    GetScrollback,
    /// Apply a layout from a TOML file: layout apply <name>
    ApplyLayout {
        name: String,
        #[serde(default)]
        workspace: Option<u16>,
    },
    /// Toggle floating state for a window
    ToggleFloat { window_id: String },
    /// Grow the primary split ratio
    GrowSplit,
    /// Shrink the primary split ratio
    ShrinkSplit,
    /// Switch active workspace (0-based index).
    SwitchWorkspace(usize),
    /// Create a GUI placeholder window (for testing/remote launch)
    SpawnGuiPlaceholder {
        title: String,
        pid: u32,
        #[serde(default)]
        workspace: Option<usize>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientEntry {
    pub id: u64,
    pub pid: Option<u32>,
    pub started_at_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PsEntry {
    pub workspace_idx: usize,
    pub window_id: String,
    pub title: String,
    pub focused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowSnapshot {
    pub id: String,
    pub title: String,
    pub focused: bool,
    pub attention: bool,
    pub screen_buffer: Option<String>,
    pub grid: Option<TerminalGrid>,
    #[serde(default)]
    pub is_floating: bool,
    #[serde(default)]
    pub graphics_seen: bool,
    #[serde(default)]
    pub graphics_payload: Option<Vec<u8>>,
    #[serde(default)]
    pub is_gui: bool,
    #[serde(default)]
    pub float_ox: Option<i16>,
    #[serde(default)]
    pub float_oy: Option<i16>,
    #[serde(default)]
    pub float_w: Option<u16>,
    #[serde(default)]
    pub float_h: Option<u16>,
    #[serde(default)]
    pub gui_preview: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceSnapshot {
    pub windows: Vec<WindowSnapshot>,
}

fn default_split_ratio() -> u8 {
    5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DaemonState {
    pub workspaces: Vec<WorkspaceSnapshot>,
    pub active_workspace: usize,
    pub theme: String,
    pub layout: String,
    #[serde(default)]
    pub workspace_layouts: Vec<String>,
    #[serde(default)]
    pub scratch: Option<WindowSnapshot>,
    #[serde(default)]
    pub broadcast: bool,
    #[serde(default = "default_split_ratio")]
    pub split_ratio: u8,
    #[serde(default)]
    pub stack_weights: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DaemonMessage {
    StateUpdate(DaemonState),
    Attached,
    PsResponse(Vec<PsEntry>),
    ClientsResponse(Vec<ClientEntry>),
    Error(String),
    GridDump(Vec<GridCell>),
    Clipboard { text: String },
    Notification { text: String },
    NotifyAck,
    Scrollback { lines: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridCell {
    pub x: usize,
    pub y: usize,
    pub c: char,
    pub fg: u32,
    pub bg: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}
