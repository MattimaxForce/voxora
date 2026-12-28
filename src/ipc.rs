use crate::config::socket_path;
use anyhow::Result;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub fn send_command(payload: &Value) -> Result<Value> {
    let path = socket_path();
    let mut stream = UnixStream::connect(&path)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;

    let mut line = serde_json::to_string(payload)?;
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut resp = String::new();
    let n = reader.read_line(&mut resp)?;
    if n == 0 {
        anyhow::bail!("Risposta vuota dal daemon");
    }
    let val: Value = serde_json::from_str(resp.trim())?;
    Ok(val)
}

pub fn is_daemon_running() -> bool {
    send_command(&serde_json::json!({"cmd": "ping"}))
        .map(|v| v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false))
        .unwrap_or(false)
}
