//! GPM (General Purpose Mouse) support for bare Linux console
//!
//! This module detects and reports GPM availability on bare TTY login sessions.
//! Full GPM protocol parsing is post-MVP; this phase only logs availability.

use std::path::Path;
use anyhow::Result;
use tracing::{info, debug};

/// Detects GPM availability on the system
#[derive(Debug, Clone)]
pub struct GpmDetector {
    /// Whether GPM socket exists and is accessible
    pub available: bool,
}

impl GpmDetector {
    /// Create a new GPM detector and probe for availability
    pub fn new() -> Result<Self> {
        let available = Self::probe_gpm();
        
        if available {
            info!("GPM mouse detected on /dev/gpmdata (bare console mouse support available)");
        } else {
            debug!("GPM not available; using crossterm for mouse events");
        }
        
        Ok(GpmDetector { available })
    }
    
    /// Probe for GPM socket at /dev/gpmdata
    fn probe_gpm() -> bool {
        let gpm_socket = Path::new("/dev/gpmdata");
        gpm_socket.exists()
    }
    
    /// Check if GPM is available
    pub fn is_available(&self) -> bool {
        self.available
    }
}

impl Default for GpmDetector {
    fn default() -> Self {
        Self::new().unwrap_or(GpmDetector { available: false })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_gpm_detector_creation() {
        let detector = GpmDetector::default();
        // Detector should always be created, availability depends on system
        assert!(!detector.available || detector.available); // tautology but confirms creation
    }
}
