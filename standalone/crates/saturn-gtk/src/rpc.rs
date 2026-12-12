//! One-shot JSON-RPC calls to the local Saturn core.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

#[derive(Clone)]
pub struct RpcClient {
    pub socket: PathBuf,
    next_id: Arc<AtomicI64>,
}

impl RpcClient {
    pub fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            next_id: Arc::new(AtomicI64::new(1)),
        }
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let stream = UnixStream::connect(&self.socket)
            .map_err(|error| format!("Core is not reachable: {error}"))?;
        stream
            .set_read_timeout(Some(Duration::from_secs(8)))
            .map_err(|error| error.to_string())?;
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });
        (&stream)
            .write_all(request.to_string().as_bytes())
            .and_then(|_| (&stream).write_all(b"\n"))
            .map_err(|error| error.to_string())?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?;
        let response: Value = serde_json::from_str(&line).map_err(|error| error.to_string())?;
        if let Some(error) = response.get("error") {
            return Err(error
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("The core returned an error")
                .to_string());
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }
}
