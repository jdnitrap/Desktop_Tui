use crate::config::DesktopIcon;
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Paragraph};

const ICON_GRID_COLS: u16 = 4;
const ICON_GRID_ROWS: u16 = 3;
const ICON_WIDTH: u16 = 12;
const ICON_HEIGHT: u16 = 4;
const ICON_H_GAP: u16 = 2;
const ICON_V_GAP: u16 = 1;

#[derive(Debug, Clone, Copy)]
pub struct IconCell {
    pub idx: usize,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

pub fn layout_icons(workspace_area: Rect, icons: &[DesktopIcon]) -> Vec<IconCell> {
    let mut cells = Vec::new();
    let max_icons = (ICON_GRID_COLS * ICON_GRID_ROWS) as usize;
    let show_count = icons.len().min(max_icons);

    let start_x = workspace_area.x + 2;
    let start_y = workspace_area.y + 2;

    for idx in 0..show_count {
        let col = (idx as u16) % ICON_GRID_COLS;
        let row = (idx as u16) / ICON_GRID_COLS;

        let x = start_x + col * (ICON_WIDTH + ICON_H_GAP);
        let y = start_y + row * (ICON_HEIGHT + ICON_V_GAP);

        cells.push(IconCell {
            idx,
            x,
            y,
            width: ICON_WIDTH,
            height: ICON_HEIGHT,
        });
    }

    cells
}

pub fn hit_test(cells: &[IconCell], col: u16, row: u16) -> Option<usize> {
    for cell in cells {
        if col >= cell.x && col < cell.x + cell.width && row >= cell.y && row < cell.y + cell.height {
            return Some(cell.idx);
        }
    }
    None
}

pub fn draw_desktop_icons(
    f: &mut Frame,
    workspace_area: Rect,
    icons: &[DesktopIcon],
    theme: crate::theme::ThemeMode,
) {
    if icons.is_empty() {
        return;
    }

    let cells = layout_icons(workspace_area, icons);

    for cell in cells {
        if cell.idx >= icons.len() {
            break;
        }

        let icon = &icons[cell.idx];
        let icon_area = Rect {
            x: cell.x,
            y: cell.y,
            width: cell.width,
            height: cell.height,
        };

        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(crate::theme::Theme::style_border(theme))
            .style(crate::theme::Theme::style_panel(theme));

        f.render_widget(block.clone(), icon_area);

        let inner = block.inner(icon_area);
        if inner.height > 0 {
            let glyph = if icon.icon.is_some() {
                "🖼".to_string()
            } else {
                icon.name
                    .chars()
                    .next()
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "◇".to_string())
            };

            let text = if inner.height >= 3 {
                format!("{}\n{}", glyph, icon.name)
            } else {
                glyph
            };

            let para = Paragraph::new(text)
                .style(crate::theme::Theme::style_text(theme))
                .alignment(Alignment::Center);

            f.render_widget(para, inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layout_icons_12_max() {
        let icons: Vec<DesktopIcon> = (0..15)
            .map(|i| DesktopIcon {
                name: format!("Icon {}", i),
                command: "echo".to_string(),
                icon: None,
            })
            .collect();

        let area = Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
        };

        let cells = layout_icons(area, &icons);
        assert_eq!(cells.len(), 12);
    }

    #[test]
    fn test_hit_test_grid() {
        let area = Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
        };

        let icons: Vec<DesktopIcon> = (0..4)
            .map(|i| DesktopIcon {
                name: format!("Icon {}", i),
                command: "echo".to_string(),
                icon: None,
            })
            .collect();

        let cells = layout_icons(area, &icons);

        let hit_idx = hit_test(&cells, cells[0].x + 1, cells[0].y + 1);
        assert!(hit_idx.is_some());
        assert_eq!(hit_idx.unwrap(), 0);
    }

    #[test]
    fn test_hit_test_misses() {
        let area = Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
        };

        let icons: Vec<DesktopIcon> = (0..1)
            .map(|i| DesktopIcon {
                name: format!("Icon {}", i),
                command: "echo".to_string(),
                icon: None,
            })
            .collect();

        let cells = layout_icons(area, &icons);
        let hit_idx = hit_test(&cells, 0, 0);
        assert!(hit_idx.is_none());
    }
}
