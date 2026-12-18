pub mod desktop_parser;
pub mod gui_launch;
pub mod gui_capture;

pub use desktop_parser::discover_desktop_apps;
pub use gui_capture::{grim_capture, parse_png_size, preview_from_png_size};
