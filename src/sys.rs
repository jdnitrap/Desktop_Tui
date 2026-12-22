use anyhow::Result;
use fuzzy_matcher::skim::SkimMatcherV2;
use fuzzy_matcher::FuzzyMatcher;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub async fn find_binaries(query: &str) -> Result<Vec<String>> {
    let paths = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/local/bin".to_string());

    let mut binaries = HashSet::new();

    for path_str in paths.split(':') {
        if let Ok(entries) = std::fs::read_dir(path_str) {
            for entry in entries.flatten() {
                if let Ok(metadata) = entry.metadata() {
                    if metadata.is_file() && is_executable(&metadata) {
                        if let Some(name) = entry.file_name().to_str() {
                            binaries.insert(name.to_string());
                        }
                    }
                }
            }
        }
    }

    let mut results: Vec<String> = binaries.into_iter().collect();

    if !query.is_empty() {
        let matcher = SkimMatcherV2::default();
        results.sort_by(|a, b| {
            let score_a = matcher.fuzzy_match(a, query).unwrap_or(0);
            let score_b = matcher.fuzzy_match(b, query).unwrap_or(0);
            score_b.cmp(&score_a)
        });
        results.retain(|name| matcher.fuzzy_match(name, query).is_some());
    } else {
        results.sort();
    }

    Ok(results.into_iter().take(50).collect())
}

#[cfg(unix)]
fn is_executable(metadata: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let permissions = metadata.permissions();
    (permissions.mode() & 0o111) != 0
}

#[cfg(not(unix))]
fn is_executable(_metadata: &std::fs::Metadata) -> bool {
    true
}

/// Host name for the status bar (`/etc/hostname`, then env).
pub fn hostname() -> String {
    if let Ok(s) = fs::read_to_string("/etc/hostname") {
        let t = s.trim();
        if !t.is_empty() {
            return t.to_string();
        }
    }
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("HOST"))
        .unwrap_or_else(|_| "localhost".to_string())
}

/// 1-minute load average from `/proc/loadavg`.
pub fn loadavg_1() -> Option<f32> {
    let s = fs::read_to_string("/proc/loadavg").ok()?;
    s.split_whitespace().next()?.parse().ok()
}

/// Used / total memory in MiB (MemTotal − MemAvailable).
pub fn mem_used_total_mib() -> Option<(u64, u64)> {
    let s = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb: Option<u64> = None;
    let mut avail_kb: Option<u64> = None;
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next()?.parse().ok();
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next()?.parse().ok();
        }
    }
    let total = total_kb? / 1024;
    let avail = avail_kb? / 1024;
    let used = total.saturating_sub(avail);
    Some((used, total))
}

/// Recent system generation numbers, newest first (e.g. [169, 168, 167]).
pub fn list_nixos_generations(limit: usize) -> Vec<u64> {
    let dir = Path::new("/nix/var/nix/profiles");
    let mut gens = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return gens;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        // Match system-N-link
        let Some(rest) = name.strip_prefix("system-") else { continue };
        let Some(num) = rest.strip_suffix("-link") else { continue };
        if let Ok(n) = num.parse::<u64>() {
            gens.push(n);
        }
    }
    gens.sort_unstable_by(|a, b| b.cmp(a)); // newest first
    gens.truncate(limit);
    gens
}

/// NixOS system generation label, e.g. `gen 169`.
pub fn get_nixos_generation() -> Option<String> {
    if Path::new("/etc/os-release").exists() {
        if let Ok(content) = fs::read_to_string("/etc/os-release") {
            let is_nixos = content.lines().any(|l| {
                l == "ID=nixos" || l.starts_with("ID=nixos") || l.contains("NixOS")
            });
            if !is_nixos {
                return None;
            }
        }
    } else {
        return None;
    }

    // System profile: system-N-link (preferred).
    let system_profile = Path::new("/nix/var/nix/profiles/system");
    if let Ok(target) = fs::read_link(system_profile) {
        if let Some(name) = target.file_name().and_then(|n| n.to_str()) {
            if let Some(num) = name
                .strip_prefix("system-")
                .and_then(|s| s.strip_suffix("-link"))
            {
                return Some(format!("gen {}", num));
            }
            return Some(name.to_string());
        }
    }

    // Fallback: user HM / legacy links.
    let home = std::env::var("HOME").ok()?;
    for rel in [".local/state/nix/profiles/home-manager", ".local/profile"] {
        let link = Path::new(&home).join(rel);
        if let Ok(target) = fs::read_link(&link) {
            if let Some(name) = target.file_name().and_then(|n| n.to_str()) {
                return Some(name.to_string());
            }
        }
    }

    None
}

/// Parse `systemctl --user --failed --no-legend --no-pager` style lines.
/// Each non-empty line → unit name = first whitespace field.
pub fn parse_systemctl_failed_lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .filter_map(|line| line.split_whitespace().next().map(|s| s.to_string()))
        .collect()
}

/// Run `systemctl --user --failed --no-legend --no-pager`.
/// On error / missing systemctl → empty Vec.
pub fn list_failed_user_units() -> Vec<String> {
    let output = match std::process::Command::new("systemctl")
        .args(["--user", "--failed", "--no-legend", "--no-pager"])
        .output()
    {
        Ok(out) => out,
        Err(_) => return Vec::new(),
    };

    if !output.status.success() {
        return Vec::new();
    }

    let stdout = match String::from_utf8(output.stdout) {
        Ok(s) => s,
        Err(_) => return Vec::new(),
    };

    parse_systemctl_failed_lines(&stdout)
}

/// Current system profile generation number only (u64), from
/// `/nix/var/nix/profiles/system` symlink target basename like `system-169-link` → 169.
pub fn current_system_generation() -> Option<u64> {
    let system_profile = Path::new("/nix/var/nix/profiles/system");
    if let Ok(target) = fs::read_link(system_profile) {
        if let Some(name) = target.file_name().and_then(|n| n.to_str()) {
            if let Some(num_str) = name
                .strip_prefix("system-")
                .and_then(|s| s.strip_suffix("-link"))
            {
                return num_str.parse().ok();
            }
        }
    }
    None
}

/// Battery percent 0–100 and charging flag, from `/sys/class/power_supply/BAT*`.
/// Prefer first BAT* with `capacity`. `None` if no battery (desktop).
pub fn battery_status() -> Option<(u8, bool)> {
    let dir = Path::new("/sys/class/power_supply");
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };

    let mut bat_entries = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("BAT") {
            bat_entries.push(entry.path());
        }
    }

    for bat_path in bat_entries {
        let capacity_path = bat_path.join("capacity");
        let status_path = bat_path.join("status");

        if let Ok(capacity_str) = fs::read_to_string(&capacity_path) {
            if let Ok(capacity) = capacity_str.trim().parse::<u8>() {
                let charging = if let Ok(status) = fs::read_to_string(&status_path) {
                    let status = status.trim();
                    status.contains("Charging")
                } else {
                    false
                };
                return Some((capacity, charging));
            }
        }
    }

    None
}

/// Primary non-loopback net iface name that is `up` (operstate), else first non-lo.
/// Skip `lo`. Read `/sys/class/net/<iface>/operstate`. `None` if nothing usable.
pub fn primary_net_iface() -> Option<String> {
    let dir = Path::new("/sys/class/net");
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };

    let mut up_iface: Option<String> = None;
    let mut any_iface: Option<String> = None;

    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if name == "lo" {
            continue;
        }

        if any_iface.is_none() {
            any_iface = Some(name.to_string());
        }

        if up_iface.is_none() {
            let operstate_path = entry.path().join("operstate");
            if let Ok(operstate) = fs::read_to_string(&operstate_path) {
                if operstate.trim() == "up" {
                    up_iface = Some(name.to_string());
                }
            }
        }
    }

    up_iface.or(any_iface)
}

/// Volume percent 0–100 via `wpctl get-volume` (PipeWire) if `wpctl` exists on PATH.
/// Parse a line containing `Volume: 0.40` → 40. `None` if wpctl missing/fails.
pub fn audio_volume_percent() -> Option<u8> {
    let output = std::process::Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8(output.stdout).ok()?;
    parse_wpctl_volume(&stdout)
}

fn parse_wpctl_volume(output: &str) -> Option<u8> {
    for line in output.lines() {
        if let Some(vol_part) = line.split("Volume:").nth(1) {
            let vol_part = vol_part.trim();
            if let Some(num_str) = vol_part.split_whitespace().next() {
                if let Ok(vol_f) = num_str.parse::<f32>() {
                    let percent = ((vol_f * 100.0).round() as u8).min(100);
                    return Some(percent);
                }
            }
        }
    }
    None
}

/// Parse an rfkill output line for Bluetooth soft-block state.
/// Supports:
/// - `rfkill -o TYPE,SOFT,HARD list` → `bluetooth unblocked unblocked`
/// - default `rfkill list` style → `0 bluetooth hci0 unblocked unblocked`
/// Returns Some(powered) when the line is a bluetooth row; None otherwise.
fn parse_rfkill_line(line: &str) -> Option<bool> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.is_empty() || parts[0].eq_ignore_ascii_case("TYPE") {
        return None;
    }
    // -o TYPE,SOFT,HARD
    if parts[0] == "bluetooth" && parts.len() >= 2 {
        return Some(parts[1] == "unblocked");
    }
    // default: ID TYPE DEVICE SOFT HARD
    if parts.len() >= 4 && parts[1] == "bluetooth" {
        return Some(parts[3] == "unblocked");
    }
    None
}

/// Bluetooth radio state from rfkill or sysfs.
/// Returns Some((powered, connected_hint)) where powered means soft-unblock
/// and connected_hint is true if any connected device is detected.
/// Returns None if no Bluetooth adapter found.
pub fn bluetooth_status() -> Option<(bool, /*connected*/ bool)> {
    // Try rfkill first
    if let Ok(output) = std::process::Command::new("rfkill")
        .args(["-o", "TYPE,SOFT,HARD", "list"])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8(output.stdout).ok()?;
            for line in stdout.lines() {
                if let Some(powered) = parse_rfkill_line(line) {
                    // For now, just return powered state; connected_hint is cheap (always false)
                    return Some((powered, false));
                }
            }
        }
    }

    // Fallback: check sysfs for any hci device
    let dir = Path::new("/sys/class/bluetooth");
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.starts_with("hci") {
                // Check rfkill subdirectory for state
                let rfkill_state = entry.path().join("rfkill");
                if let Ok(rfkill_entries) = fs::read_dir(&rfkill_state) {
                    for rfkill_entry in rfkill_entries.flatten() {
                        let rfkill_name = rfkill_entry.file_name();
                        let Some(rfkill_name) = rfkill_name.to_str() else { continue };
                        if rfkill_name.starts_with("rfkill") {
                            let state_path = rfkill_entry.path().join("state");
                            if let Ok(state_str) = fs::read_to_string(&state_path) {
                                let powered = state_str.trim() == "0"; // 0 = unblocked, 1 = blocked
                                return Some((powered, false));
                            }
                        }
                    }
                }
                return Some((false, false)); // hci device found but rfkill state not readable
            }
        }
    }

    None
}

/// Get the preferred NixOS rebuild command for the current system.
/// Prefers `nh` if available, falls back to `nixos-rebuild`.
pub fn get_rebuild_command() -> String {
    // Check if `nh` is available in PATH
    let path_env = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string());
    for path_dir in path_env.split(':') {
        let nh_path = Path::new(path_dir).join("nh");
        if nh_path.exists() {
            return "nh os switch --ask".to_string();
        }
    }

    // Fall back to nixos-rebuild
    "nixos-rebuild switch --ask".to_string()
}

/// Env var that turns the confirmed privileged rebuild into a dry run (`pkexec true` only).
pub const REBUILD_DRY_RUN_ENV: &str = "DTUI_REBUILD_DRY_RUN";

/// Dry-run is on when the env var is set to anything other than empty or `0`.
pub fn rebuild_dry_run_from_value(value: Option<&str>) -> bool {
    matches!(value, Some(v) if !v.is_empty() && v != "0")
}

pub fn rebuild_dry_run_enabled() -> bool {
    rebuild_dry_run_from_value(std::env::var(REBUILD_DRY_RUN_ENV).ok().as_deref())
}

/// What a confirmed (`y`) privileged rebuild will do. `cmd` is the exact string the
/// SystemInfo panel copies via OSC52 (`get_rebuild_command()`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RebuildAction {
    /// Only `pkexec true` is spawned; the rebuild command is never executed.
    DryRun { cmd: String },
    /// `pkexec sh -c <cmd>` is spawned.
    Run { cmd: String },
}

impl RebuildAction {
    pub fn plan(cmd: String, dry_run: bool) -> Self {
        if dry_run {
            RebuildAction::DryRun { cmd }
        } else {
            RebuildAction::Run { cmd }
        }
    }

    /// argv handed to `std::process::Command`.
    pub fn argv(&self) -> Vec<String> {
        match self {
            RebuildAction::DryRun { .. } => vec!["pkexec".into(), "true".into()],
            RebuildAction::Run { cmd } => vec!["pkexec".into(), "sh".into(), "-c".into(), cmd.clone()],
        }
    }

    /// Toast for the spawn result (`Ok(pid)` or the spawn error).
    pub fn start_toast(&self, spawned: &std::io::Result<u32>) -> String {
        match (self, spawned) {
            (RebuildAction::DryRun { cmd }, Ok(_)) => {
                format!("Dry-run privileged rebuild: would run pkexec sh -c '{}'", cmd)
            }
            (RebuildAction::DryRun { cmd }, Err(e)) => {
                format!("Dry-run privileged rebuild ('{}'): pkexec true failed: {}", cmd, e)
            }
            (RebuildAction::Run { cmd }, Ok(pid)) => {
                format!("Privileged rebuild started (pid {}): {}", pid, cmd)
            }
            (RebuildAction::Run { cmd }, Err(e)) => {
                format!("Privileged rebuild failed to start ({}): {}", cmd, e)
            }
        }
    }

    /// Toast once the spawned process exits.
    pub fn exit_toast(&self, status: &std::io::Result<std::process::ExitStatus>, log: &Path) -> String {
        let what = match self {
            RebuildAction::DryRun { .. } => "Dry-run pkexec true",
            RebuildAction::Run { .. } => "Privileged rebuild",
        };
        match status {
            Ok(st) if st.success() => format!("{} succeeded (log {})", what, log.display()),
            Ok(st) => format!("{} failed: {} (log {})", what, st, log.display()),
            Err(e) => format!("{} wait failed: {}", what, e),
        }
    }
}

/// Check if privileged rebuild is available (pkexec or polkit agent detected).
pub fn can_privileged_rebuild() -> bool {
    let path_env = std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/sbin:/sbin".to_string());

    for path_dir in path_env.split(':') {
        if Path::new(path_dir).join("pkexec").exists() {
            return true;
        }
    }

    // Check common polkit agent paths
    for common_path in &["/usr/lib/polkit-1", "/usr/libexec/polkit-1"] {
        if Path::new(common_path).exists() {
            return true;
        }
    }

    false
}

/// Generate an OSC 52 escape sequence to copy text to clipboard.
/// Format: OSC 52 ; c ; base64(text) BEL
/// OSC = \x1b]
/// BEL = \x07
pub fn generate_osc52_copy_sequence(text: &str) -> String {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let encoded = engine.encode(text);
    format!("\x1b]52;c;{}\x07", encoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hostname_nonempty() {
        assert!(!hostname().is_empty());
    }

    #[test]
    fn loadavg_parses_on_linux() {
        assert!(loadavg_1().is_some());
    }

    #[test]
    fn meminfo_parses_on_linux() {
        let (used, total) = mem_used_total_mib().expect("meminfo");
        assert!(total > 0);
        assert!(used <= total);
    }

    #[test]
    fn list_nixos_generations_sorted() {
        if !Path::new("/nix/var/nix/profiles").exists() {
            return;
        }
        let gens = list_nixos_generations(5);
        // Check sorted descending (newest first)
        for window in gens.windows(2) {
            assert!(window[0] >= window[1], "generations not sorted descending");
        }
        // Check uniqueness
        let mut seen = std::collections::HashSet::new();
        for &gen in &gens {
            assert!(seen.insert(gen), "duplicate generation");
        }
    }

    #[test]
    fn parse_wpctl_volume_simple() {
        let output = "Volume: 0.40\n";
        assert_eq!(parse_wpctl_volume(output), Some(40));
    }

    #[test]
    fn parse_wpctl_volume_max() {
        let output = "Volume: 1.00\n";
        assert_eq!(parse_wpctl_volume(output), Some(100));
    }

    #[test]
    fn parse_wpctl_volume_zero() {
        let output = "Volume: 0.00\n";
        assert_eq!(parse_wpctl_volume(output), Some(0));
    }

    #[test]
    fn battery_status_probes() {
        battery_status();
    }

    #[test]
    fn primary_net_iface_probes() {
        primary_net_iface();
    }

    #[test]
    fn audio_volume_percent_probes() {
        audio_volume_percent();
    }

    #[test]
    fn parse_rfkill_line_bluetooth_unblocked() {
        let line = "0 bluetooth hci0  unblocked  unblocked";
        assert_eq!(parse_rfkill_line(line), Some(true));
    }

    #[test]
    fn parse_rfkill_line_o_format_unblocked() {
        assert_eq!(
            parse_rfkill_line("bluetooth unblocked unblocked"),
            Some(true)
        );
    }

    #[test]
    fn parse_rfkill_line_bluetooth_blocked() {
        let line = "0 bluetooth hci0  blocked  unblocked";
        assert_eq!(parse_rfkill_line(line), Some(false));
    }

    #[test]
    fn parse_rfkill_line_non_bluetooth() {
        let line = "1 wlan wlan0  unblocked  unblocked";
        assert_eq!(parse_rfkill_line(line), None);
    }

    #[test]
    fn parse_rfkill_line_malformed() {
        let line = "incomplete";
        assert_eq!(parse_rfkill_line(line), None);
    }

    #[test]
    fn bluetooth_status_probes() {
        bluetooth_status();
    }

    #[test]
    fn parse_systemctl_failed_lines_two_units() {
        let text = "unit1.service  failed  failed\nunit2.service  failed  failed\n";
        let result = parse_systemctl_failed_lines(text);
        assert_eq!(result.len(), 2);
        assert!(result.contains(&"unit1.service".to_string()));
        assert!(result.contains(&"unit2.service".to_string()));
    }

    #[test]
    fn parse_systemctl_failed_lines_empty() {
        let text = "";
        let result = parse_systemctl_failed_lines(text);
        assert_eq!(result, Vec::<String>::new());
    }

    #[test]
    fn parse_systemctl_failed_lines_whitespace_only() {
        let text = "   \n\n  \n";
        let result = parse_systemctl_failed_lines(text);
        assert_eq!(result, Vec::<String>::new());
    }

    #[test]
    fn current_system_generation_parses() {
        if Path::new("/nix/var/nix/profiles/system").exists() {
            let gen = current_system_generation();
            if let Some(g) = gen {
                assert!(g > 0);
            }
        }
    }

    #[test]
    fn rebuild_dry_run_env_values() {
        assert!(!rebuild_dry_run_from_value(None));
        assert!(!rebuild_dry_run_from_value(Some("")));
        assert!(!rebuild_dry_run_from_value(Some("0")));
        assert!(rebuild_dry_run_from_value(Some("1")));
        assert!(rebuild_dry_run_from_value(Some("yes")));
    }

    #[test]
    fn rebuild_dry_run_never_executes_rebuild_cmd() {
        let cmd = get_rebuild_command();
        let a = RebuildAction::plan(cmd.clone(), true);
        assert_eq!(a, RebuildAction::DryRun { cmd: cmd.clone() });
        let argv = a.argv();
        assert_eq!(argv, vec!["pkexec".to_string(), "true".to_string()]);
        assert!(!argv.iter().any(|x| x.contains("rebuild") || x.contains("switch")));
        let toast = a.start_toast(&Ok(42));
        assert!(toast.starts_with("Dry-run privileged rebuild"), "{}", toast);
        assert!(toast.contains(&cmd), "{}", toast);
        let err = a.start_toast(&Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no pkexec")));
        assert!(err.starts_with("Dry-run privileged rebuild"), "{}", err);
    }

    #[test]
    fn rebuild_run_uses_panel_copy_string() {
        let cmd = get_rebuild_command();
        let a = RebuildAction::plan(cmd.clone(), false);
        assert_eq!(a.argv(), vec!["pkexec".to_string(), "sh".into(), "-c".into(), cmd.clone()]);
        assert_eq!(a.start_toast(&Ok(7)), format!("Privileged rebuild started (pid 7): {}", cmd));
        let err = a.start_toast(&Err(std::io::Error::new(std::io::ErrorKind::NotFound, "nope")));
        assert!(err.starts_with("Privileged rebuild failed to start"), "{}", err);
        let st = std::process::Command::new("false").status();
        let log = Path::new("/tmp/x.log");
        assert!(a.exit_toast(&st, log).starts_with("Privileged rebuild failed"));
        let st = std::process::Command::new("true").status();
        assert!(a.exit_toast(&st, log).starts_with("Privileged rebuild succeeded"));
    }

    #[test]
    fn get_rebuild_command_returns_string() {
        let cmd = get_rebuild_command();
        assert!(!cmd.is_empty());
        assert!(cmd.contains("switch") && cmd.contains("--ask"));
    }

    #[test]
    fn generate_osc52_copy_sequence_formats_correctly() {
        let cmd = "test command";
        let seq = generate_osc52_copy_sequence(cmd);

        // Should start with OSC and end with BEL
        assert!(seq.starts_with("\x1b]52;c;"));
        assert!(seq.ends_with("\x07"));

        // Should contain base64 encoded text
        assert!(seq.contains("dGVzdCBjb21tYW5k")); // base64 of "test command"
    }

    #[test]
    fn generate_osc52_copy_sequence_empty_string() {
        let seq = generate_osc52_copy_sequence("");

        // Should format correctly even for empty string
        assert!(seq.starts_with("\x1b]52;c;"));
        assert!(seq.ends_with("\x07"));
    }

    #[test]
    fn generate_osc52_copy_sequence_rebuild_command() {
        let cmd = "nh os switch --ask";
        let seq = generate_osc52_copy_sequence(cmd);

        // Should contain properly formatted escape sequence
        assert!(seq.starts_with("\x1b]52;c;"));
        assert!(seq.ends_with("\x07"));

        // Verify it contains the base64 of the rebuild command
        use base64::Engine;
        let engine = base64::engine::general_purpose::STANDARD;
        let expected = engine.encode(cmd);
        assert!(seq.contains(&expected));
    }
}