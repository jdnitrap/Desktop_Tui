//! GPM (General Purpose Mouse) repeater input from /dev/gpmdata
//!
//! Reads Mouse Systems protocol 5-byte packets from GPM repeater FIFO.
//! Tracks cursor, button state, and emits click/drag events for daemon.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use tracing::debug;

const O_NONBLOCK: i32 = 0x800;

pub struct GpmMouse {
    pub available: bool,
    file: Option<File>,
    cursor: (u16, u16),
    last_buttons: u8,
    buf: [u8; 5],
    buf_len: usize,
}

pub struct GpmClick {
    pub column: u16,
    pub row: u16,
    pub button: u8,
    pub kind: &'static str,
}

impl GpmMouse {
    pub fn open() -> Self {
        match std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(O_NONBLOCK)
            .open("/dev/gpmdata")
        {
            Ok(file) => {
                debug!("GPM repeater FIFO opened");
                GpmMouse {
                    available: true,
                    file: Some(file),
                    cursor: (40, 12),
                    last_buttons: 0, // no buttons pressed
                    buf: [0; 5],
                    buf_len: 0,
                }
            }
            Err(_) => {
                GpmMouse {
                    available: false,
                    file: None,
                    cursor: (40, 12),
                    last_buttons: 0,
                    buf: [0; 5],
                    buf_len: 0,
                }
            }
        }
    }

    pub fn poll_events(&mut self, term_cols: u16, term_rows: u16) -> Vec<GpmClick> {
        let mut events = Vec::new();

        if !self.available || self.file.is_none() {
            return events;
        }

        let file = self.file.as_mut().unwrap();
        let mut read_buf = [0u8; 64];

        loop {
            match file.read(&mut read_buf) {
                Ok(0) => break,
                Ok(n) => {
                    for &byte in &read_buf[..n] {
                        self.buf[self.buf_len] = byte;
                        self.buf_len += 1;

                        if self.buf_len == 5 {
                            if let Some((dx, dy, left, middle, right)) =
                                parse_packet(&self.buf)
                            {
                                let max_c = term_cols.saturating_sub(1);
                                let max_r = term_rows.saturating_sub(1);
                                self.cursor.0 = (self.cursor.0 as i32 + dx as i32)
                                    .max(0)
                                    .min(max_c as i32) as u16;
                                self.cursor.1 = (self.cursor.1 as i32 + dy as i32)
                                    .max(0)
                                    .min(max_r as i32) as u16;

                                // last_buttons bits: 0=left, 1=middle, 2=right (1 = pressed)
                                let prev_left = (self.last_buttons & 1) != 0;
                                let prev_middle = (self.last_buttons & 2) != 0;
                                let prev_right = (self.last_buttons & 4) != 0;

                                if left && !prev_left {
                                    events.push(GpmClick {
                                        column: self.cursor.0,
                                        row: self.cursor.1,
                                        button: 0,
                                        kind: "Down",
                                    });
                                } else if !left && prev_left {
                                    events.push(GpmClick {
                                        column: self.cursor.0,
                                        row: self.cursor.1,
                                        button: 0,
                                        kind: "Up",
                                    });
                                } else if left && (dx != 0 || dy != 0) {
                                    events.push(GpmClick {
                                        column: self.cursor.0,
                                        row: self.cursor.1,
                                        button: 0,
                                        kind: "Drag",
                                    });
                                }

                                if middle && !prev_middle {
                                    events.push(GpmClick {
                                        column: self.cursor.0,
                                        row: self.cursor.1,
                                        button: 1,
                                        kind: "Down",
                                    });
                                } else if !middle && prev_middle {
                                    events.push(GpmClick {
                                        column: self.cursor.0,
                                        row: self.cursor.1,
                                        button: 1,
                                        kind: "Up",
                                    });
                                }

                                if right && !prev_right {
                                    events.push(GpmClick {
                                        column: self.cursor.0,
                                        row: self.cursor.1,
                                        button: 2,
                                        kind: "Down",
                                    });
                                } else if !right && prev_right {
                                    events.push(GpmClick {
                                        column: self.cursor.0,
                                        row: self.cursor.1,
                                        button: 2,
                                        kind: "Up",
                                    });
                                }

                                self.last_buttons = u8::from(left)
                                    | (u8::from(middle) << 1)
                                    | (u8::from(right) << 2);
                                self.buf_len = 0;
                            } else {
                                // Bad sync: drop one byte and resync
                                self.buf.copy_within(1..5, 0);
                                self.buf_len = 4;
                            }
                        }
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.available = false;
                    self.file = None;
                    break;
                }
            }
        }

        events
    }
}

pub(crate) fn parse_packet(buf: &[u8; 5]) -> Option<(i8, i8, bool, bool, bool)> {
    if (buf[0] & 0xf8) != 0x80 {
        return None;
    }

    let left = (buf[0] & 4) == 0;
    let middle = (buf[0] & 2) == 0;
    let right = (buf[0] & 1) == 0;

    let dx = (buf[1] as i8) + (buf[3] as i8);
    let dy = (buf[2] as i8) + (buf[4] as i8);

    Some((dx, dy, left, middle, right))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_packet_sync_all_pressed() {
        let packet = [0x80, 0, 0, 0, 0];
        assert_eq!(
            parse_packet(&packet),
            Some((0, 0, true, true, true))
        );
    }

    #[test]
    fn test_parse_packet_left_button_pressed() {
        let packet = [0x83, 0, 0, 0, 0];
        assert_eq!(
            parse_packet(&packet),
            Some((0, 0, true, false, false))
        );
    }

    #[test]
    fn test_parse_packet_motion() {
        let packet = [0x80, 5, 10, 2, 3];
        assert_eq!(
            parse_packet(&packet),
            Some((7, 13, true, true, true))
        );
    }

    #[test]
    fn test_parse_packet_negative_motion() {
        let packet = [0x80, 0xf8, 0xf0, 0, 0];
        assert_eq!(
            parse_packet(&packet),
            Some((-8, -16, true, true, true))
        );
    }

    #[test]
    fn test_parse_packet_bad_sync() {
        let packet = [0x7f, 0, 0, 0, 0];
        assert_eq!(parse_packet(&packet), None);
        let packet = [0x88, 0, 0, 0, 0];
        assert_eq!(parse_packet(&packet), None);
    }

    #[test]
    fn test_parse_packet_all_released() {
        let packet = [0x87, 0, 0, 0, 0];
        assert_eq!(
            parse_packet(&packet),
            Some((0, 0, false, false, false))
        );
    }
}
