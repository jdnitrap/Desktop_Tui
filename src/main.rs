mod app;
mod apps;
mod client;
mod clipboard_history;
mod copy_mode;
mod config;
mod daemon;
mod desktop_icons;
mod gbm_probe;
mod ipc;
mod layouts;
mod pty;
mod session;
mod sys;
mod theme;
mod ui;
mod wm;
mod terminal;
mod alacritty_vt;
mod input;
mod vt_graphics;
mod wallpaper;
mod plugin_hello;
mod runner;

#[cfg(feature = "web")]
mod web;

use anyhow::Result;
use std::env;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

#[cfg(feature = "web")]
use futures_util::{stream::StreamExt, SinkExt};
#[tokio::main]
async fn main() -> Result<()> {
    let mut args: Vec<String> = env::args().collect();

    let mut session_name = "default".to_string();
    if args.len() > 2 && args[1] == "--session" {
        session_name = args[2].clone();
        args.remove(2);
        args.remove(1);
    } else if let Ok(env_session) = env::var("DTUI_SESSION") {
        session_name = env_session;
    }
    daemon::set_session_name(session_name);

    match args.get(1).map(|s| s.as_str()) {
        Some("daemon") => {
            daemon_command().await?;
        }
        Some("attach") => {
            let mut client = client::Client::new().await?;
            client.run().await?;
        }
        Some("kill") => {
            kill_command().await?;
        }
        Some("ps") => {
            ps_command().await?;
        }
        Some("clients") => {
            clients_command().await?;
        }
        Some("dump-grid") => {
            dump_grid_command().await?;
        }
        Some("launch") => {
            if args.len() < 3 {
                eprintln!("usage: desktop-tui launch <command> [args...]");
                std::process::exit(2);
            }
            launch_command(args[2..].to_vec()).await?;
        }
        Some("msg") => {
            let text = args[2..].join(" ");
            if text.is_empty() {
                eprintln!("usage: desktop-tui msg <text...>");
                std::process::exit(2);
            }
            msg_command(text).await?;
        }
        Some("reload") => {
            reload_command().await?;
        }
        Some("scratch") => {
            scratch_command().await?;
        }
        Some("broadcast") => {
            broadcast_command().await?;
        }
        Some("ls") | Some("list-sessions") => {
            ls_command().await?;
        }
        Some("layout") => {
            if args.len() < 3 {
                eprintln!("usage: desktop-tui layout apply <name> [--workspace N]");
                std::process::exit(2);
            }
            match args[2].as_str() {
                "apply" => {
                    if args.len() < 4 {
                        eprintln!("usage: desktop-tui layout apply <name> [--workspace N]");
                        std::process::exit(2);
                    }
                    let name = args[3].clone();
                    let mut workspace = None;
                    if args.len() >= 6 && args[4] == "--workspace" {
                        if let Ok(ws) = args[5].parse::<u16>() {
                            workspace = Some(ws);
                        } else {
                            eprintln!("Invalid workspace number: {}", args[5]);
                            std::process::exit(2);
                        }
                    }
                    layout_apply_command(name, workspace).await?;
                }
                _ => {
                    eprintln!("Unknown layout subcommand: {}", args[2]);
                    std::process::exit(2);
                }
            }
        }
        Some("gui-backend") => {
            gui_backend_command()?;
        }
        Some("gui-launch") => {
            if args.len() < 3 {
                eprintln!("usage: desktop-tui gui-launch [--dry-run] <command> [args...]");
                std::process::exit(2);
            }
            if args[2] == "--dry-run" {
                if args.len() < 4 {
                    eprintln!("usage: desktop-tui gui-launch --dry-run <command> [args...]");
                    std::process::exit(2);
                }
                gui_launch_dry_run(&args[3..].to_vec())?;
            } else {
                eprintln!("usage: desktop-tui gui-launch [--dry-run] <command> [args...]");
                std::process::exit(2);
            }
        }
        Some("scan-graphics") => {
            scan_graphics_command().await?;
        }
        Some("blit-test") => {
            blit_test_command().await?;
        }
        Some("kitty-pane-test") => {
            kitty_pane_test_command().await?;
        }
        Some("sixel-pane-test") => {
            sixel_pane_test_command().await?;
        }
        Some("pty-gfx-test") => {
            pty_gfx_test_command()?;
        }
        Some("png-wall-test") => {
            png_wall_test_command(args)?;
        }
        Some("dock-png-test") => {
            dock_png_test_command(args)?;
        }
        Some("desktop-icons-test") => {
            desktop_icons_test_command()?;
        }
        Some("drm-probe") => {
            drm_probe_command()?;
        }
        Some("drm-embed-probe") => {
            drm_embed_probe_command()?;
        }
        Some("state") => {
            state_command().await?;
        }
        Some("plugin-run") => {
            plugin_run_command(args).await?
        }
        Some("plugin-load") => {
            plugin_load_command(args).await?
        }
        #[cfg(feature = "wasm-plugins")]
        Some("plugin-load-wasm") => {
            plugin_load_wasm_command(args).await?
        }
        #[cfg(feature = "web")]
        Some("web-inject") => {
            web_inject_command(args).await?
        }
        #[cfg(feature = "web")]
        Some("web") => {
            web_command(args).await?;
        }
        _ => {
            ensure_daemon_process().await?;
            let mut client = client::Client::new().await?;
            client.run().await?;
        }
    }

    Ok(())
}

/// Start `desktop-tui daemon` as a separate process if the socket is missing.
async fn ensure_daemon_process() -> Result<()> {
    if daemon::is_daemon_running() {
        return Ok(());
    }

    let exe = env::current_exe()?;
    std::process::Command::new(exe)
        .arg("daemon")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;

    let socket_path = daemon::socket_path()?;
    for _ in 0..50 {
        if socket_path.exists() {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    anyhow::bail!("timed out waiting for desktop-tui daemon socket");
}

async fn daemon_command() -> Result<()> {
    let daemon = daemon::Daemon::new().await?;
    daemon.run().await?;
    Ok(())
}

async fn ps_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    let mut line = String::new();
    reader.read_line(&mut line).await?; // Attached

    let msg = ipc::ClientMessage::QueryPs;
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    reader.read_line(&mut line).await?;

    if let Ok(ipc::DaemonMessage::PsResponse(entries)) = serde_json::from_str::<ipc::DaemonMessage>(&line) {
        if entries.is_empty() {
            println!("No windows running");
        } else {
            let session = daemon::get_session_name();
            if session != "default" {
                println!("Session: {}", session);
                println!();
            }
            println!("Workspace | Title                            | Focused");
            println!("-----------|----------------------------------|--------");
            for entry in entries {
                let focus_mark = if entry.focused { "✓" } else { " " };
                let title = if entry.title.len() > 32 {
                    format!("{}...", &entry.title[..29])
                } else {
                    entry.title.clone()
                };
                println!("    {}     | {:<32} | {}",
                    entry.workspace_idx,
                    title,
                    focus_mark
                );
            }
        }
        Ok(())
    } else {
        eprintln!("Invalid response from daemon");
        std::process::exit(1);
    }
}

async fn kill_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        println!("Daemon not running");
        return Ok(());
    }

    match UnixStream::connect(&socket_path).await {
        Ok(socket) => {
            let (reader, mut writer) = socket.into_split();
            let mut reader = BufReader::new(reader);

            // Drain greeting: Attached
            let mut line = String::new();
            let _ = reader.read_line(&mut line).await;

            let msg = ipc::ClientMessage::Shutdown;
            let mut json = serde_json::to_string(&msg)?;
            json.push('\n');
            writer.write_all(json.as_bytes()).await?;
            writer.flush().await?;
        }
        Err(_) => {
            // Stale socket
            let _ = std::fs::remove_file(&socket_path);
            println!("Removed stale socket (daemon was not reachable)");
            return Ok(());
        }
    }

    for _ in 0..40 {
        // Socket removal is the source of truth for *this* daemon. A broad
        // `pgrep -f 'desktop-tui daemon'` also matches nspawn/lab copies.
        if !socket_path.exists() {
            println!("Daemon killed");
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }

    if socket_path.exists() {
        anyhow::bail!("daemon did not exit after Shutdown (socket still present)");
    }

    println!("Daemon killed");
    Ok(())
}

async fn clients_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    let mut line = String::new();
    reader.read_line(&mut line).await?; // Attached

    let msg = ipc::ClientMessage::QueryClients;
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    reader.read_line(&mut line).await?;

    if let Ok(ipc::DaemonMessage::ClientsResponse(entries)) = serde_json::from_str::<ipc::DaemonMessage>(&line) {
        if entries.is_empty() {
            println!("No clients connected");
        } else {
            for entry in entries {
                let pid_str = entry.pid.map(|p| p.to_string()).unwrap_or_else(|| "none".to_string());
                println!("id={} pid={}", entry.id, pid_str);
            }
        }
        Ok(())
    } else {
        eprintln!("Invalid response from daemon");
        std::process::exit(1);
    }
}

async fn launch_command(cmd_args: Vec<String>) -> Result<()> {
    ensure_daemon_process().await?;

    let socket_path = daemon::socket_path()?;
    let socket = UnixStream::connect(&socket_path).await?;
    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    // Drain greeting: Attached
    let mut line = String::new();
    reader.read_line(&mut line).await?;

    let command = cmd_args[0].clone();
    let args = cmd_args[1..].to_vec();
    let config = crate::config::Config::load().unwrap_or_default();
    let matched_rule = crate::config::match_rule(&config.rules, &command, &command);
    let (workspace, title) = matched_rule
        .map(|rule| (rule.workspace, rule.title.clone()))
        .unwrap_or((None, None));

    let msg = ipc::ClientMessage::Launch {
        command: command.clone(),
        args: args.clone(),
        workspace,
        title,
    };
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    reader.read_line(&mut line).await?;

    match serde_json::from_str::<ipc::DaemonMessage>(&line) {
        Ok(ipc::DaemonMessage::PsResponse(entries)) => {
            if entries.is_empty() {
                anyhow::bail!("launch acknowledged but ps list is empty");
            }
            let label = if args.is_empty() {
                command
            } else {
                format!("{} {}", command, args.join(" "))
            };
            println!("Launched: {} ({} window(s))", label, entries.len());
            for entry in entries {
                let focus = if entry.focused { "*" } else { " " };
                println!(
                    "  [{}] ws{} {} {}",
                    focus, entry.workspace_idx, entry.window_id, entry.title
                );
            }
            Ok(())
        }
        Ok(ipc::DaemonMessage::Error(e)) => anyhow::bail!("launch failed: {}", e),
        Ok(other) => anyhow::bail!("unexpected daemon reply: {:?}", other),
        Err(e) => anyhow::bail!("invalid daemon reply: {} ({:?})", line.trim(), e),
    }
}

async fn dump_grid_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    let mut line = String::new();
    reader.read_line(&mut line).await?; // Attached

    let msg = ipc::ClientMessage::DumpGrid;
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    reader.read_line(&mut line).await?;

    if let Ok(ipc::DaemonMessage::GridDump(cells)) = serde_json::from_str::<ipc::DaemonMessage>(&line) {
        if cells.is_empty() {
            std::process::exit(1);
        }
        for cell in cells {
            println!("{}", serde_json::to_string(&cell)?);
        }
        Ok(())
    } else {
        eprintln!("Invalid dump-grid response");
        std::process::exit(1);
    }
}

async fn state_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    let mut line = String::new();
    reader.read_line(&mut line).await?; // Attached

    let msg = ipc::ClientMessage::Sync;
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    // Drain Clipboard/Notification until StateUpdate (plugin-abi helper rule).
    for _ in 0..16 {
        line.clear();
        reader.read_line(&mut line).await?;
        match serde_json::from_str::<ipc::DaemonMessage>(&line) {
            Ok(ipc::DaemonMessage::StateUpdate(state)) => {
                println!("{}", serde_json::to_string_pretty(&state)?);
                return Ok(());
            }
            Ok(ipc::DaemonMessage::Clipboard { .. })
            | Ok(ipc::DaemonMessage::Notification { .. }) => {
                continue;
            }
            Ok(_) => continue,
            Err(_) => {
                eprintln!("Invalid state response: {}", line.trim());
                std::process::exit(1);
            }
        }
    }
    eprintln!("No StateUpdate from daemon");
    std::process::exit(1);
}

async fn msg_command(text: String) -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    // Drain Attached
    let mut line = String::new();
    reader.read_line(&mut line).await?;

    // Plugin ABI: if `text` parses as ClientMessage JSON, send it; else Notify.
    let msg = match serde_json::from_str::<ipc::ClientMessage>(&text) {
        Ok(m) => m,
        Err(_) => ipc::ClientMessage::Notify { text },
    };
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    match reader.read_line(&mut line).await {
        Ok(0) => {
            eprintln!("Daemon connection closed");
            std::process::exit(1);
        }
        Ok(_) => {
            // Notify → NotifyAck; other ClientMessages often StateUpdate / PsResponse / etc.
            if serde_json::from_str::<ipc::DaemonMessage>(&line).is_ok()
                || line.trim() == "\"Attached\""
            {
                return Ok(());
            }
            eprintln!("Invalid response from daemon: {}", line.trim());
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("Error reading daemon response: {}", e);
            std::process::exit(1);
        }
    }
}

async fn scratch_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    // Drain Attached
    let mut line = String::new();
    reader.read_line(&mut line).await?;

    let msg = ipc::ClientMessage::ToggleScratch;
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    match reader.read_line(&mut line).await {
        Ok(0) => {
            eprintln!("Daemon connection closed");
            std::process::exit(1);
        }
        Ok(_) => {
            println!("SCRATCH_OK");
        }
        Err(e) => {
            eprintln!("Read error: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

async fn reload_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    // Drain Attached
    let mut line = String::new();
    reader.read_line(&mut line).await?;

    // Load config to get theme
    let config = config::Config::load().unwrap_or_default();
    let theme_str = match config.theme {
        crate::theme::ThemeMode::Night => "night",
        crate::theme::ThemeMode::Print => "print",
    }.to_string();

    let msg = ipc::ClientMessage::SetTheme { theme: theme_str };
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    match reader.read_line(&mut line).await {
        Ok(0) => {
            eprintln!("Daemon connection closed");
            std::process::exit(1);
        }
        Ok(_) => {
            println!("RELOAD_OK");
        }
        Err(e) => {
            eprintln!("Read error: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

async fn broadcast_command() -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    // Drain Attached
    let mut line = String::new();
    reader.read_line(&mut line).await?;

    let msg = ipc::ClientMessage::ToggleBroadcast;
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    match reader.read_line(&mut line).await {
        Ok(0) => {
            eprintln!("Daemon connection closed");
            std::process::exit(1);
        }
        Ok(_) => {
            println!("BROADCAST_OK");
        }
        Err(e) => {
            eprintln!("Read error: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

async fn ls_command() -> Result<()> {
    let sessions = daemon::discover_sessions()?;

    println!("NAME      STATUS");
    println!("--------  ------");
    for (name, is_up) in sessions {
        let status = if is_up { "up" } else { "down" };
        println!("{:<8}  {}", name, status);
    }

    Ok(())
}

async fn layout_apply_command(name: String, workspace: Option<u16>) -> Result<()> {
    let socket_path = daemon::socket_path()?;

    if !socket_path.exists() {
        eprintln!("Daemon not running");
        std::process::exit(1);
    }

    let socket = match UnixStream::connect(&socket_path).await {
        Ok(s) => s,
        Err(_) => {
            eprintln!("Could not connect to daemon");
            std::process::exit(1);
        }
    };

    let (reader, mut writer) = socket.into_split();
    let mut reader = BufReader::new(reader);

    // Drain Attached
    let mut line = String::new();
    reader.read_line(&mut line).await?;

    let msg = ipc::ClientMessage::ApplyLayout {
        name: name.clone(),
        workspace,
    };
    let mut json = serde_json::to_string(&msg)?;
    json.push('\n');
    writer.write_all(json.as_bytes()).await?;
    writer.flush().await?;

    line.clear();
    match reader.read_line(&mut line).await {
        Ok(0) => {
            eprintln!("Daemon connection closed");
            std::process::exit(1);
        }
        Ok(_) => {
            if let Ok(ipc::DaemonMessage::Error(e)) = serde_json::from_str::<ipc::DaemonMessage>(&line) {
                eprintln!("Layout apply failed: {}", e);
                std::process::exit(1);
            }
            println!("Applied layout: {}", name);
        }
        Err(e) => {
            eprintln!("Read error: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

fn gui_backend_command() -> Result<()> {
    let backend = apps::gui_launch::detect_backend();
    let output = match backend {
        apps::gui_launch::GuiBackend::ReuseDisplay => "reuse",
        apps::gui_launch::GuiBackend::Nested { ref compositor } => {
            match compositor.as_str() {
                "cage" => "cage",
                "labwc" => "labwc",
                "weston" => "weston",
                _ => "none",
            }
        }
        apps::gui_launch::GuiBackend::Unavailable => "none",
    };
    println!("{}", output);
    Ok(())
}

fn gui_launch_dry_run(args: &[String]) -> Result<()> {
    if args.is_empty() {
        eprintln!("usage: desktop-tui gui-launch --dry-run <command> [args...]");
        std::process::exit(2);
    }

    let command = &args[0];
    let launch_args = &args[1..];

    let backend = apps::gui_launch::detect_backend();
    match backend {
        apps::gui_launch::GuiBackend::ReuseDisplay => {
            println!("{}", command);
            for arg in launch_args {
                println!("{}", arg);
            }
        }
        apps::gui_launch::GuiBackend::Nested { ref compositor } if compositor == "cage" => {
            let argv = apps::gui_launch::cage_command_line(command, &launch_args.to_vec());
            for part in argv {
                print!("{} ", part);
            }
            println!();
        }
        apps::gui_launch::GuiBackend::Nested { ref compositor } if compositor == "labwc" => {
            let argv = apps::gui_launch::labwc_command_line(command, &launch_args.to_vec());
            for part in argv {
                print!("{} ", part);
            }
            println!();
        }
        apps::gui_launch::GuiBackend::Nested { .. } => {
            println!("unavailable");
        }
        apps::gui_launch::GuiBackend::Unavailable => {
            println!("unavailable");
        }
    }
    Ok(())
}

async fn scan_graphics_command() -> Result<()> {
    use std::io::Read;
    let mut buf = vec![0u8; 65536];
    let mut stdin = std::io::stdin();
    let n = stdin.read(&mut buf)?;

    let graphics = vt_graphics::scan_graphics(&buf[..n]);

    if graphics.is_empty() {
        println!("none");
    } else {
        for kind in &graphics {
            match kind {
                vt_graphics::GraphicsKind::Kitty => {
                    println!("kitty");
                    if let Some((_, lines)) = vt_graphics::preview_graphics(&buf[..n]) {
                        println!("preview:");
                        for line in lines {
                            println!("{}", line);
                        }
                    }
                }
                vt_graphics::GraphicsKind::Sixel => {
                    println!("sixel");
                    if let Some((_, lines)) = vt_graphics::preview_graphics(&buf[..n]) {
                        println!("preview:");
                        for line in lines {
                            println!("{}", line);
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
async fn blit_test_command() -> Result<()> {
    // Generate a minimal Kitty graphics sequence and output it to stdout
    let seq = crate::vt_graphics::kitty_place_rgb();
    use std::io::Write;
    std::io::stdout().write_all(&seq)?;
    std::io::stdout().flush()?;
    Ok(())
}

async fn kitty_pane_test_command() -> Result<()> {
    // Place a Kitty graphic at screen position 0,0 (top-left)
    let seq = crate::vt_graphics::kitty_place_rgb_at(0, 0);
    use std::io::Write;
    std::io::stdout().write_all(&seq)?;
    std::io::stdout().flush()?;
    Ok(())
}

async fn sixel_pane_test_command() -> Result<()> {
    // Place a Sixel graphic at screen position 0,0 (top-left)
    let seq = crate::vt_graphics::sixel_place_rgb_at(0, 0);
    use std::io::Write;
    std::io::stdout().write_all(&seq)?;
    std::io::stdout().flush()?;
    Ok(())
}

fn png_wall_test_command(args: Vec<String>) -> Result<()> {
    // Usage: desktop-tui png-wall-test [--sixel] [path.png]
    // Decodes PNG (or a generated 2×2 red fallback) and writes Kitty or Sixel place bytes.
    use std::io::Write;

    let mut use_sixel = std::env::var("DTUI_SIXEL")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let mut path_arg: Option<String> = None;
    for a in args.iter().skip(2) {
        if a == "--sixel" {
            use_sixel = true;
        } else if !a.starts_with('-') {
            path_arg = Some(a.clone());
        }
    }

    let path = if let Some(p) = path_arg {
        p
    } else {
        let p = std::env::temp_dir().join("dtui_png_wall_test.png");
        #[cfg(feature = "wallpaper-png")]
        {
            let mut img = image::RgbImage::new(2, 2);
            for px in img.pixels_mut() {
                *px = image::Rgb([255, 0, 0]);
            }
            img.save(&p)?;
        }
        #[cfg(not(feature = "wallpaper-png"))]
        {
            anyhow::bail!("wallpaper-png feature disabled");
        }
        p.to_string_lossy().into_owned()
    };

    let (w, h, rgb) = crate::wallpaper::decode_png_wallpaper(&path, 80, 24)
        .ok_or_else(|| anyhow::anyhow!("decode_png_wallpaper failed for {path}"))?;
    let seq = if use_sixel {
        crate::vt_graphics::sixel_place_rgb_sized(0, 1, &rgb, w, h)
    } else {
        crate::wallpaper::kitty_place_png_at(0, 1, &rgb, w, h)
    };
    std::io::stdout().write_all(&seq)?;
    std::io::stdout().flush()?;
    Ok(())
}
fn dock_png_test_command(args: Vec<String>) -> Result<()> {
    // Usage: desktop-tui dock-png-test [path.png]
    // Decodes PNG (or a generated 2×2 red fallback) and writes Kitty place bytes at C=17,R=1.
    use std::io::Write;

    let path_arg: Option<String> = args.iter().skip(2).find(|a| !a.starts_with('-')).cloned();

    let path = if let Some(p) = path_arg {
        p
    } else {
        let p = std::env::temp_dir().join("dtui_dock_png_test.png");
        #[cfg(feature = "wallpaper-png")]
        {
            let mut img = image::RgbImage::new(2, 2);
            for px in img.pixels_mut() {
                *px = image::Rgb([255, 0, 0]);
            }
            img.save(&p)?;
        }
        #[cfg(not(feature = "wallpaper-png"))]
        {
            anyhow::bail!("wallpaper-png feature disabled");
        }
        p.to_string_lossy().into_owned()
    };

    let (w, h, rgb) = crate::wallpaper::decode_png_wallpaper(&path, 16, 16)
        .ok_or_else(|| anyhow::anyhow!("decode_png_wallpaper failed for {path}"))?;
    let seq = crate::wallpaper::kitty_place_png_at(17, 1, &rgb, w, h);
    std::io::stdout().write_all(&seq)?;
    std::io::stdout().flush()?;
    Ok(())
}

fn pty_gfx_test_command() -> Result<()> {
    // Generate a tiny Kitty graphics sequence and emit it with CUP positioning
    // This tests that emit_graphics_with_cup correctly places real graphics sequences
    use std::io::Write;

    // Create a tiny Kitty graphics blob
    let kitty_blob = b"\x1b_Ga=T,f=100,s=2,v=2,m=0;AAA=\x1b\\";
    let (col, row) = crate::vt_graphics::window_content_origin(0, 1, 1);
    let seq = crate::vt_graphics::emit_graphics_with_cup(col, row, kitty_blob);

    std::io::stdout().write_all(&seq)?;
    std::io::stdout().flush()?;

    Ok(())
}

fn desktop_icons_test_command() -> Result<()> {
    let config = config::Config::load().unwrap_or_default();
    println!("Desktop icons count: {}", config.desktop_icons.len());
    for (idx, icon) in config.desktop_icons.iter().enumerate() {
        let icon_type = if icon.icon.is_some() { "image" } else { "text" };
        println!("  [{}] {} (command={}, icon_type={})", idx, icon.name, icon.command, icon_type);
    }

    let cells = crate::desktop_icons::layout_icons(
        ratatui::prelude::Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
        },
        &config.desktop_icons,
    );

    println!("Grid cells:");
    for cell in cells {
        println!("  Cell {} at ({},{}), size {}x{}", cell.idx, cell.x, cell.y, cell.width, cell.height);
    }

    Ok(())
}

#[cfg(feature = "web")]
async fn web_command(args: Vec<String>) -> Result<()> {
    let mut port: u16 = 7700;
    let mut token_cli: Option<String> = None;
    let mut i = 2;

    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                if i + 1 >= args.len() {
                    eprintln!("usage: desktop-tui web [--port PORT] [--token TOKEN]");
                    std::process::exit(2);
                }
                port = args[i + 1].parse()?;
                i += 2;
            }
            "--token" => {
                if i + 1 >= args.len() {
                    eprintln!("usage: desktop-tui web [--port PORT] [--token TOKEN]");
                    std::process::exit(2);
                }
                token_cli = Some(args[i + 1].clone());
                i += 2;
            }
            _ => {
                eprintln!("usage: desktop-tui web [--port PORT] [--token TOKEN]");
                std::process::exit(2);
            }
        }
    }

    let config_token = config::Config::load().ok().and_then(|c| c.web_token);

    let token = token_cli
        .or_else(|| env::var("DTUI_WEB_TOKEN").ok())
        .or(config_token);

    web::serve(port, token).await?;
    Ok(())
}

#[cfg(feature = "web")]
async fn web_inject_command(args: Vec<String>) -> Result<()> {
    let mut port: u16 = 7700;
    let mut json_msg: Option<String> = None;
    let mut token_cli: Option<String> = None;
    let mut i = 2;

    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                if i + 1 >= args.len() {
                    eprintln!("usage: desktop-tui web-inject --port PORT [--token TOKEN] --json '<JSON>'");
                    std::process::exit(2);
                }
                port = args[i + 1].parse()?;
                i += 2;
            }
            "--json" => {
                if i + 1 >= args.len() {
                    eprintln!("usage: desktop-tui web-inject --port PORT [--token TOKEN] --json '<JSON>'");
                    std::process::exit(2);
                }
                json_msg = Some(args[i + 1].clone());
                i += 2;
            }
            "--token" => {
                if i + 1 >= args.len() {
                    eprintln!("usage: desktop-tui web-inject --port PORT [--token TOKEN] --json '<JSON>'");
                    std::process::exit(2);
                }
                token_cli = Some(args[i + 1].clone());
                i += 2;
            }
            _ => {
                eprintln!("usage: desktop-tui web-inject --port PORT [--token TOKEN] --json '<JSON>'");
                std::process::exit(2);
            }
        }
    }

    let json_msg = json_msg.ok_or_else(|| anyhow::anyhow!("--json argument required"))?;

    let token = token_cli
        .or_else(|| env::var("DTUI_WEB_TOKEN").ok());

    let mut url = format!("ws://127.0.0.1:{}/ws", port);
    if let Some(ref tok) = token {
        let encoded_token = tok.chars().map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '~' {
                c.to_string()
            } else {
                format!("%{:02X}", c as u8)
            }
        }).collect::<String>();
        url.push_str(&format!("?token={}", encoded_token));
    }

    let (ws_stream, _) = tokio_tungstenite::connect_async(&url).await?;
    let (mut sender, mut receiver) = ws_stream.split();

    sender.send(tokio_tungstenite::tungstenite::Message::Text(json_msg)).await?;

    if let Some(msg) = receiver.next().await {
        if let Ok(tokio_tungstenite::tungstenite::Message::Text(text)) = msg {
            println!("{}", text);
        }
    }

    Ok(())
}

async fn plugin_run_command(args: Vec<String>) -> Result<()> {
    if args.len() < 2 {
        eprintln!("usage: desktop-tui plugin-run [--timeout SECS] [--no-hello] [--] <command> [args...]");
        std::process::exit(2);
    }

    let mut timeout_secs: Option<u64> = None;
    let mut no_hello = false;
    let mut cmd_start = 2;

    // Parse optional --timeout
    if args.len() > 2 && args[2] == "--timeout" {
        if args.len() < 4 {
            eprintln!("usage: desktop-tui plugin-run [--timeout SECS] [--no-hello] [--] <command> [args...]");
            std::process::exit(2);
        }
        timeout_secs = Some(args[3].parse()?);
        cmd_start = 4;
    }

    // Parse optional --no-hello
    if cmd_start < args.len() && args[cmd_start] == "--no-hello" {
        no_hello = true;
        cmd_start += 1;
    }

    // Skip optional --
    if cmd_start < args.len() && args[cmd_start] == "--" {
        cmd_start += 1;
    }

    if cmd_start >= args.len() {
        eprintln!("usage: desktop-tui plugin-run [--timeout SECS] [--no-hello] [--] <command> [args...]");
        std::process::exit(2);
    }

    // Check daemon is reachable
    let socket_path = daemon::socket_path()?;
    if !socket_path.exists() {
        eprintln!("error: daemon not running");
        std::process::exit(1);
    }

    // Build child environment
    let exe = env::current_exe()?;
    let socket_str = socket_path.to_string_lossy().to_string();
    let session_name = env::var("DTUI_SESSION").unwrap_or_else(|_| "default".to_string());

    // Create FIFO for hello handshake (unless --no-hello)
    let fifo_path = if !no_hello {
        match plugin_hello::create_hello_fifo() {
            Ok(path) => Some(path),
            Err(e) => {
                eprintln!("error: failed to create hello FIFO: {}", e);
                std::process::exit(71);
            }
        }
    } else {
        None
    };

    let mut cmd = std::process::Command::new(&args[cmd_start]);
    cmd.args(&args[cmd_start + 1..])
        .env("DTUI_BIN", exe.to_string_lossy().to_string())
        .env("DTUI_SOCKET", socket_str)
        .env("DTUI_SESSION", session_name)
        .env("DTUI_PLUGIN_ABI", "plugin-abi-v0");

    if let Some(ref path) = fifo_path {
        cmd.env("DTUI_PLUGIN_HELLO_FIFO", path.to_string_lossy().to_string());
    }

    let mut child = cmd.spawn()?;

    // Wait for hello handshake if enabled
    if let Some(ref path) = fifo_path {
        match plugin_hello::read_plugin_hello(path, 2) {
            Ok(_) => {
                // Hello successful, continue
            }
            Err(_) => {
                // Hello failed
                let _ = child.kill();
                let _ = child.wait();
                plugin_hello::cleanup_fifo(path);
                std::process::exit(71); // Hello failure exit code
            }
        }
        plugin_hello::cleanup_fifo(path);
    }

    // Wait for child with optional timeout
    let exit_status = if let Some(timeout) = timeout_secs {
        let start = std::time::Instant::now();
        loop {
            match child.try_wait()? {
                Some(status) => break status,
                None => {
                    if start.elapsed().as_secs() >= timeout {
                        child.kill()?;
                        child.wait()?;
                        std::process::exit(124); // Timeout exit code
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
            }
        }
    } else {
        child.wait()?
    };

    if let Some(code) = exit_status.code() {
        std::process::exit(code);
    } else {
        std::process::exit(1);
    }
}

fn drm_embed_probe_command() -> Result<()> {
    use std::fs;
    use std::os::unix::io::AsRawFd;
    use std::path::Path;

    let dri_path = Path::new("/dev/dri");
    let mut render_nodes = Vec::new();

    // List render nodes
    if dri_path.exists() {
        if let Ok(entries) = fs::read_dir(dri_path) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.starts_with("renderD") {
                        render_nodes.push(entry.path());
                    }
                }
            }
        }
    }

    println!("drm_render_nodes: {}", render_nodes.len());
    for node in &render_nodes {
        println!("  {:?}", node);
    }

    let mut render_accessible = false;
    let mut held_file: Option<fs::File> = None;

    if let Some(node) = render_nodes.first() {
        // Try read-write first, fall back to read-only
        let file_result = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(node)
            .or_else(|_| fs::OpenOptions::new().read(true).open(node));

        match file_result {
            Ok(f) => {
                render_accessible = true;
                held_file = Some(f);
                println!("render_node_opened: ok");
            }
            Err(e) => {
                println!("render_node_opened: err({})", e);
            }
        }
    }

    println!(
        "embed_status: {}",
        if render_accessible {
            "not_implemented"
        } else {
            "unavailable"
        }
    );

    // Probe GBM if file is held (keep fd alive during probe)
    let gbm_status = if let Some(ref file) = held_file {
        gbm_probe::gbm::probe_gbm(file.as_raw_fd())
    } else {
        gbm_probe::gbm::probe_gbm(-1)
    };
    println!("gbm_status: {}", gbm_status.gbm_status);
    if let Some(device) = gbm_status.gbm_device {
        println!("gbm_device: {}", device);
    }
    println!("gbm_bo_status: {}", gbm_status.gbm_bo_status);
    if let Some(bo) = gbm_status.gbm_bo {
        println!("gbm_bo: {}", bo);
    }

    // Probe EGL
    let egl_status = gbm_probe::gbm::probe_egl();
    println!("egl_status: {}", egl_status.egl_status);
    if let Some(extensions) = egl_status.egl_extensions {
        println!("egl_extensions_snip: {}", extensions);
    }

    Ok(())
}

async fn plugin_load_command(args: Vec<String>) -> Result<()> {
    if args.len() < 3 {
        eprintln!("usage: desktop-tui plugin-load <path.so>");
        std::process::exit(2);
    }

    let so_path = &args[2];

    unsafe {
        let lib = match libloading::Library::new(so_path) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("error: failed to load {}: {}", so_path, e);
                std::process::exit(1);
            }
        };

        let hello_fn: libloading::Symbol<extern "C" fn() -> *const std::os::raw::c_char> = match lib.get(b"dtui_plugin_hello") {
            Ok(f) => f,
            Err(e) => {
                eprintln!("error: symbol dtui_plugin_hello not found: {}", e);
                std::process::exit(1);
            }
        };

        let result_ptr = hello_fn();
        if result_ptr.is_null() {
            eprintln!("error: dtui_plugin_hello returned null");
            std::process::exit(1);
        }

        let result = std::ffi::CStr::from_ptr(result_ptr)
            .to_string_lossy()
            .to_string();

        if !result.starts_with("plugin-abi-v0:") {
            eprintln!("error: invalid ABI prefix in returned string: {}", result);
            std::process::exit(1);
        }

        println!("{}", result);
    }

    Ok(())
}

#[cfg(feature = "wasm-plugins")]
async fn plugin_load_wasm_command(args: Vec<String>) -> Result<()> {
    use wasmtime::*;

    if args.len() < 3 {
        eprintln!("usage: desktop-tui plugin-load-wasm <file.wasm>");
        std::process::exit(2);
    }

    let wasm_path = &args[2];

    let engine = Engine::default();
    let mut linker = Linker::new(&engine);

    linker.func_wrap("env", "dtui_host_abi_version", || -> i32 { 1 }).expect("failed to wrap host function");

    let module = match Module::from_file(&engine, wasm_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: failed to load wasm module {}: {}", wasm_path, e);
            std::process::exit(1);
        }
    };

    let mut store = Store::new(&engine, ());
    let instance = match linker.instantiate(&mut store, &module) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("error: failed to instantiate wasm module: {}", e);
            std::process::exit(1);
        }
    };
    
    // Get memory export
    let memory = match instance.get_memory(&mut store, "memory") {
        Some(mem) => mem,
        None => {
            eprintln!("error: wasm module does not export 'memory'");
            std::process::exit(1);
        }
    };
    
    // Call dtui_plugin_hello to get pointer
    let ptr_fn = match instance.get_typed_func::<(), i32>(&mut store, "dtui_plugin_hello") {
        Ok(f) => f,
        Err(_) => {
            eprintln!("error: dtui_plugin_hello export not found");
            std::process::exit(1);
        }
    };
    
    let ptr = match ptr_fn.call(&mut store, ()) {
        Ok(p) => p as usize,
        Err(e) => {
            eprintln!("error: failed to call dtui_plugin_hello: {}", e);
            std::process::exit(1);
        }
    };
    
    // Call dtui_plugin_hello_len to get length
    let len_fn = match instance.get_typed_func::<(), i32>(&mut store, "dtui_plugin_hello_len") {
        Ok(f) => f,
        Err(_) => {
            eprintln!("error: dtui_plugin_hello_len export not found");
            std::process::exit(1);
        }
    };
    
    let len = match len_fn.call(&mut store, ()) {
        Ok(l) => l as usize,
        Err(e) => {
            eprintln!("error: failed to call dtui_plugin_hello_len: {}", e);
            std::process::exit(1);
        }
    };
    
    // Read string from wasm memory
    let data = memory.data(&store);
    if ptr + len > data.len() {
        eprintln!("error: string pointer+length out of bounds");
        std::process::exit(1);
    }
    
    let result = match std::str::from_utf8(&data[ptr..ptr + len]) {
        Ok(s) => s.to_string(),
        Err(_) => {
            eprintln!("error: wasm memory does not contain valid UTF-8");
            std::process::exit(1);
        }
    };
    
    if !result.starts_with("plugin-abi-v0:") {
        eprintln!("error: invalid ABI prefix: {}", result);
        std::process::exit(1);
    }

    println!("{}", result);

    // Call dtui_plugin_add(2, 3)
    let add_fn = match instance.get_typed_func::<(i32, i32), i32>(&mut store, "dtui_plugin_add") {
        Ok(f) => f,
        Err(_) => {
            eprintln!("error: dtui_plugin_add export not found");
            std::process::exit(1);
        }
    };

    let sum = match add_fn.call(&mut store, (2, 3)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: failed to call dtui_plugin_add: {}", e);
            std::process::exit(1);
        }
    };

    println!("add={}", sum);

    // Call dtui_plugin_host_abi (requires WASM with import and export)
    let host_abi_fn = match instance.get_typed_func::<(), i32>(&mut store, "dtui_plugin_host_abi") {
        Ok(f) => f,
        Err(_) => {
            eprintln!("error: dtui_plugin_host_abi export not found");
            std::process::exit(1);
        }
    };

    let host_abi = match host_abi_fn.call(&mut store, ()) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("error: failed to call dtui_plugin_host_abi: {}", e);
            std::process::exit(1);
        }
    };

    println!("host_abi={}", host_abi);
    Ok(())
}

fn drm_probe_command() -> Result<()> {
    use std::path::Path;

    let mut findings = vec![];

    // Check /dev/dri/card* devices
    let card_exists = if let Ok(entries) = std::fs::read_dir("/dev/dri") {
        entries
            .filter_map(|e| e.ok())
            .any(|entry| entry.file_name().to_string_lossy().starts_with("card"))
    } else {
        false
    };
    findings.push(format!("drm_card_devices: {}", card_exists));

    // Check /dev/dri/renderD* devices
    let render_exists = if let Ok(entries) = std::fs::read_dir("/dev/dri") {
        entries
            .filter_map(|e| e.ok())
            .any(|entry| entry.file_name().to_string_lossy().starts_with("renderD"))
    } else {
        false
    };
    findings.push(format!("drm_render_devices: {}", render_exists));

    // Check if any DRM device is accessible
    let drm_accessible = card_exists
        || render_exists
        || (Path::new("/dev/dri/card0").exists()
            && std::fs::OpenOptions::new()
                .read(true)
                .open("/dev/dri/card0")
                .is_ok());
    findings.push(format!("drm_accessible: {}", drm_accessible));

    // Check WAYLAND_DISPLAY env var (indicates nested/existing backend)
    let wayland_set = std::env::var("WAYLAND_DISPLAY").is_ok();
    findings.push(format!("wayland_display_set: {}", wayland_set));

    // Check DISPLAY for X11
    let display_set = std::env::var("DISPLAY").is_ok();
    findings.push(format!("display_set: {}", display_set));

    // Print findings
    for finding in findings {
        println!("{}", finding);
    }

    println!(
        "drm_status: {}",
        if drm_accessible {
            "available"
        } else {
            "unavailable"
        }
    );

    Ok(())
}
