use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Serialize, Deserialize)]
pub struct PluginHello {
    pub abi: String,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PluginHelloMessage {
    #[serde(rename = "PluginHello")]
    pub hello: PluginHello,
}

pub fn create_hello_fifo() -> Result<PathBuf> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .unwrap_or_else(|_| "/tmp".to_string());

    let fifo_path = PathBuf::from(format!(
        "{}/dtui-hello-{}.fifo",
        runtime_dir,
        std::process::id()
    ));

    if fifo_path.exists() {
        let _ = fs::remove_file(&fifo_path);
    }

    let status = std::process::Command::new("mkfifo")
        .arg(&fifo_path)
        .status()?;

    if !status.success() {
        anyhow::bail!("failed to create FIFO: mkfifo exited with {}", status);
    }

    Ok(fifo_path)
}

pub fn read_plugin_hello(fifo_path: &PathBuf, timeout_secs: u64) -> Result<PluginHello> {
    let fifo_path_clone = fifo_path.clone();

    let handle = std::thread::spawn(move || {
        match fs::OpenOptions::new()
            .read(true)
            .open(&fifo_path_clone)
        {
            Ok(mut file) => {
                let mut buf = String::new();
                file.read_to_string(&mut buf)?;

                let trimmed = buf.trim();
                if trimmed.is_empty() {
                    anyhow::bail!("empty hello message");
                }

                let wrapper: PluginHelloMessage = serde_json::from_str(trimmed)?;

                if wrapper.hello.abi != "plugin-abi-v0" {
                    anyhow::bail!("invalid plugin abi: {}", wrapper.hello.abi);
                }

                Ok(wrapper.hello)
            }
            Err(e) => Err(anyhow::anyhow!("failed to open FIFO: {}", e)),
        }
    });

    let timeout = Duration::from_secs(timeout_secs);
    let start = std::time::Instant::now();

    loop {
        if handle.is_finished() {
            return handle.join().map_err(|_| anyhow::anyhow!("hello thread panicked"))?;
        }

        if start.elapsed() > timeout {
            anyhow::bail!("plugin hello timeout");
        }

        std::thread::sleep(Duration::from_millis(10));
    }
}

pub fn cleanup_fifo(fifo_path: &PathBuf) {
    let _ = fs::remove_file(fifo_path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_plugin_hello_valid() {
        let json = r#"{"PluginHello":{"abi":"plugin-abi-v0","name":"test-plugin"}}"#;
        let msg: PluginHelloMessage = serde_json::from_str(json).unwrap();
        assert_eq!(msg.hello.abi, "plugin-abi-v0");
        assert_eq!(msg.hello.name, "test-plugin");
    }

    #[test]
    fn test_parse_plugin_hello_invalid_abi() {
        let json = r#"{"PluginHello":{"abi":"invalid","name":"test"}}"#;
        let msg: PluginHelloMessage = serde_json::from_str(json).unwrap();
        assert_ne!(msg.hello.abi, "plugin-abi-v0");
    }

    #[test]
    fn test_parse_plugin_hello_missing_fields() {
        let json = r#"{"PluginHello":{"abi":"plugin-abi-v0"}}"#;
        let result: Result<PluginHelloMessage, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }
}
