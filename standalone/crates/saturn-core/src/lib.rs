//! The standalone Saturn core: workspace persistence and a local JSON-RPC API.
//!
//! The Omarchy plugin and the standalone views are clients. Nothing in this
//! crate knows about GTK, Qt or the shell.

pub mod coach;
pub mod model;
pub mod rpc;
pub mod store;

pub use model::{Focus, Note, Task, Workspace, parse_due};
pub use rpc::{Outcome, Rpc};
pub use store::{
    CoreError, Store, assets_dir, data_dir, ensure_private_dir, runtime_dir, save_asset_to,
    socket_path,
};

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

type Subscribers = Arc<Mutex<Vec<(u64, Sender<String>)>>>;

pub fn serve(store: Store) -> Result<(), CoreError> {
    serve_at(store, socket_path())
}

pub fn serve_at(store: Store, socket: impl Into<std::path::PathBuf>) -> Result<(), CoreError> {
    let socket = socket.into();
    if let Some(parent) = socket.parent() {
        ensure_private_dir(parent)?;
    }
    if socket.exists() {
        match UnixStream::connect(&socket) {
            Ok(_) => {
                return Err(CoreError::app(format!(
                    "Another Saturn core is already listening on {}",
                    socket.display()
                )));
            }
            Err(_) => {
                std::fs::remove_file(&socket)?;
            }
        }
    }
    let listener = UnixListener::bind(&socket)?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600))?;
    eprintln!("saturn-core listening on {}", socket.display());
    let rpc = Arc::new(Rpc::new(store));
    let subscribers: Subscribers = Arc::new(Mutex::new(Vec::new()));
    let mut next_client = 0u64;
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) => {
                eprintln!("saturn-core accept: {error}");
                continue;
            }
        };
        next_client += 1;
        let client_id = next_client;
        let (sender, receiver) = mpsc::channel::<String>();
        subscribers
            .lock()
            .unwrap()
            .push((client_id, sender.clone()));
        let writer = match stream.try_clone() {
            Ok(writer) => writer,
            Err(error) => {
                eprintln!("saturn-core client {client_id}: {error}");
                continue;
            }
        };
        thread::spawn(move || write_client(writer, receiver));
        let rpc = Arc::clone(&rpc);
        let subscribers = Arc::clone(&subscribers);
        thread::spawn(move || read_client(client_id, stream, sender, rpc, subscribers));
    }
    Ok(())
}

fn write_client(stream: UnixStream, receiver: mpsc::Receiver<String>) {
    let mut writer = std::io::BufWriter::new(stream);
    for message in receiver {
        if writer.write_all(message.as_bytes()).is_err()
            || writer.write_all(b"\n").is_err()
            || writer.flush().is_err()
        {
            break;
        }
    }
}

fn read_client(
    client_id: u64,
    stream: UnixStream,
    sender: Sender<String>,
    rpc: Arc<Rpc>,
    subscribers: Subscribers,
) {
    let reader = BufReader::new(stream);
    for line in reader.lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        let outcome = rpc.handle_line(&line);
        if let Some(response) = outcome.response
            && sender.send(response.to_string()).is_err()
        {
            break;
        }
        for event in outcome.events {
            notify(&subscribers, event);
        }
    }
    subscribers
        .lock()
        .unwrap()
        .retain(|(id, _)| *id != client_id);
}

fn notify(subscribers: &Subscribers, method: &str) {
    let message = format!(r#"{{"jsonrpc":"2.0","method":"{method}","params":{{}}}}"#);
    subscribers
        .lock()
        .unwrap()
        .retain(|(_, sender)| sender.send(message.clone()).is_ok());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::time::{Duration, Instant};

    #[test]
    fn a_client_can_ping_over_the_socket() {
        let dir = std::env::temp_dir().join(format!("saturn-socket-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("core.sock");
        let store = Store::at(dir.join("data"));
        let serving = socket.clone();
        thread::spawn(move || {
            let _ = serve_at(store, serving);
        });

        let deadline = Instant::now() + Duration::from_secs(2);
        while UnixStream::connect(&socket).is_err() {
            if Instant::now() > deadline {
                panic!("the core did not start listening");
            }
            thread::sleep(Duration::from_millis(20));
        }
        let stream = UnixStream::connect(&socket).unwrap();
        (&stream)
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{}}\n")
            .unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        let response: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["result"]["pong"], true);
        assert_eq!(response["result"]["schema"], 2);
    }
}
