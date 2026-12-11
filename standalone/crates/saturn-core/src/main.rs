use saturn_core::{Store, serve, socket_path};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("serve") => {
            if let Err(error) = serve(Store::default()) {
                eprintln!("saturn-core: {error}");
                std::process::exit(1);
            }
        }
        Some("socket") => println!("{}", socket_path().display()),
        Some("status") => call("ping", "{}"),
        Some("call") => {
            let method = match args.get(1) {
                Some(method) => method,
                None => {
                    eprintln!("usage: saturn-core call <method> [json]");
                    std::process::exit(2);
                }
            };
            let params = args.get(2).map(String::as_str).unwrap_or("{}");
            call(method, params);
        }
        Some("--help") | Some("-h") => {
            println!(
                "usage: saturn-core [serve|socket|status|call <method> [json]]\n\
                 \n\
                 serve   run the local JSON-RPC server (default)\n\
                 socket  print the socket path\n\
                 status  ping a running core"
            );
        }
        Some(other) => {
            eprintln!("saturn-core: unknown command {other}");
            std::process::exit(2);
        }
    }
}

fn call(method: &str, params: &str) {
    let result = (|| -> Result<(), String> {
        let path = socket_path();
        let stream = UnixStream::connect(&path)
            .map_err(|error| format!("cannot connect to {}: {error}", path.display()))?;
        let request = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"{}","params":{}}}"#,
            method, params
        );
        (&stream)
            .write_all(request.as_bytes())
            .and_then(|_| (&stream).write_all(b"\n"))
            .map_err(|error| error.to_string())?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?;
        let value: serde_json::Value =
            serde_json::from_str(&line).map_err(|error| error.to_string())?;
        if let Some(error) = value.get("error") {
            return Err(error.to_string());
        }
        println!(
            "{}",
            serde_json::to_string_pretty(value.get("result").unwrap_or(&value)).unwrap_or(line)
        );
        Ok(())
    })();
    if let Err(error) = result {
        eprintln!("saturn-core: {error}");
        std::process::exit(1);
    }
}
