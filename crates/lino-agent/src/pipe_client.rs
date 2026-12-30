use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use lino_core::agent::AGENT_PIPE_NAME;
use serde_json::Value;

pub struct PipeClient {
    pipe_name: String,
}

impl Default for PipeClient {
    fn default() -> Self {
        Self::new(AGENT_PIPE_NAME)
    }
}

impl PipeClient {
    pub fn new(pipe_name: impl Into<String>) -> Self {
        Self {
            pipe_name: pipe_name.into(),
        }
    }

    pub fn send(&self, payload: &Value, auto_launch: bool) -> Result<Value> {
        let mut encoded = serde_json::to_vec(payload)?;
        encoded.push(b'\n');

        let mut last_err = None;
        for attempt in 0..2 {
            match self.try_roundtrip(&encoded) {
                Ok(resp) => return Ok(resp),
                Err(err) => {
                    last_err = Some(err);
                    if attempt == 0 && auto_launch {
                        self.launch_lino_if_installed();
                        for _ in 0..25 {
                            thread::sleep(Duration::from_millis(200));
                            if let Ok(resp) = self.try_roundtrip(&encoded) {
                                return Ok(resp);
                            }
                        }
                    }
                }
            }
        }
        Err(last_err.unwrap_or_else(|| anyhow!("Unable to connect to Lino Browser at {}", self.pipe_name)))
    }

    fn try_roundtrip(&self, encoded: &[u8]) -> Result<Value> {
        let mut pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&self.pipe_name)
            .with_context(|| format!("Failed to open Lino IPC pipe {}", self.pipe_name))?;
        pipe.write_all(encoded)?;
        pipe.flush()?;

        let mut reader = BufReader::new(pipe);
        let mut line = String::new();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            return Err(anyhow!("Connection closed by Lino Browser"));
        }
        let parsed: Value = serde_json::from_str(line.trim_end())
            .context("Invalid NDJSON response from Lino Browser")?;
        Ok(parsed)
    }

    fn launch_lino_if_installed(&self) {
        let candidates = Self::lino_exe_candidates();
        for exe in candidates {
            if exe.is_file() {
                let mut cmd = Command::new(exe);
                cmd.stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                let _ = cmd.spawn();
                return;
            }
        }
    }

    fn lino_exe_candidates() -> Vec<PathBuf> {
        let mut list = Vec::new();
        if let Ok(cur) = std::env::current_exe() {
            if let Some(dir) = cur.parent() {
                list.push(dir.join("Lino.exe"));
                if let Some(parent) = dir.parent() {
                    list.push(parent.join("Lino.exe"));
                }
            }
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            list.push(PathBuf::from(local).join("Lino").join("Lino.exe"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            list.push(PathBuf::from(pf).join("Lino Browser").join("Lino.exe"));
        }
        list
    }
}
