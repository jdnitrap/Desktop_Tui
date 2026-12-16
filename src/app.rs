use crate::config::Config;
use crate::theme::ThemeMode;
use crate::ui::AppMode;
use crate::wm::WindowManager;
use anyhow::Result;
use ratatui::prelude::*;

pub struct App {
    pub running: bool,
    pub mode: AppMode,
    pub wm: WindowManager,
    pub theme: ThemeMode,
    pub config: Config,
}

impl App {
    pub async fn new() -> Result<Self> {
        let config = Config::load().unwrap_or_default();
        let theme = config.theme;
        let wm = WindowManager::new();

        Ok(App {
            running: true,
            mode: AppMode::Normal,
            wm,
            theme,
            config,
        })
    }

    pub async fn run<B: Backend>(&mut self, _terminal: &mut Terminal<B>) -> Result<()> {
        Ok(())
    }

    fn ui(&self, _f: &mut Frame) {}
}
