use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, BufRead, Read, Write},
};

const MAX_REQUEST_BYTES: usize = 48 * 1024;
const MAX_REPLY_BYTES: usize = 1024 * 1024;
const MAX_SUBSCRIPTIONS: usize = 128;

#[derive(Default)]
struct Counter {
    value: u32,
    watchers: BTreeSet<u64>,
}

impl Counter {
    fn handle(&mut self, request: Value, out: &mut impl Write) -> io::Result<()> {
        let id = request["id"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Invalid request ID"))?;
        let method = request["method"].as_str().unwrap_or_default();
        match request["op"].as_str() {
            Some("call") => self.call(id, method, &request["params"], out),
            Some("subscribe") => self.watch(id, method, out),
            Some("cancel") => {
                self.watchers.remove(&id);
                Ok(())
            }
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Invalid request operation",
            )),
        }
    }

    fn call(
        &mut self,
        id: u64,
        method: &str,
        params: &Value,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let value = match method {
            "counter.read" => json!(self.value),
            "counter.increment" => {
                self.value = self.value.saturating_add(1);
                for watcher in &self.watchers {
                    send(
                        out,
                        json!({"id": watcher, "kind": "event", "value": self.value}),
                    )?;
                }
                json!(self.value)
            }
            "echo" => params.clone(),
            "info" => json!({"runtime": "rust", "pid": std::process::id()}),
            _ => {
                return send(
                    out,
                    json!({
                        "id": id, "ok": false,
                        "error": {"name": "MethodNotFound", "message": format!("Unknown backend method: {method}")}
                    }),
                );
            }
        };
        send(out, json!({"id": id, "ok": true, "result": value}))
    }

    fn watch(&mut self, id: u64, method: &str, out: &mut impl Write) -> io::Result<()> {
        if method != "counter.watch" || self.watchers.len() >= MAX_SUBSCRIPTIONS {
            return send(
                out,
                json!({
                    "id": id, "kind": "end", "ok": false,
                    "error": {"name": "SubscriptionError", "message": "Unsupported subscription or subscription limit reached"}
                }),
            );
        }
        self.watchers.insert(id);
        send(out, json!({"id": id, "kind": "event", "value": self.value}))
    }
}

fn send(out: &mut impl Write, packet: Value) -> io::Result<()> {
    let bytes = serde_json::to_vec(&packet)?;
    if bytes.len() + 1 > MAX_REPLY_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Backend reply is too large",
        ));
    }
    out.write_all(&bytes)?;
    out.write_all(b"\n")?;
    out.flush()
}

fn main() -> io::Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::BufWriter::new(io::stdout().lock());
    let mut counter = Counter::default();
    let mut line = Vec::new();
    // Stdout is reserved for protocol packets. Use eprintln! for logs.
    send(
        &mut output,
        json!({"protocol": 1, "ready": true, "runtime": "rust"}),
    )?;
    loop {
        line.clear();
        let size = (&mut input)
            .take((MAX_REQUEST_BYTES + 2) as u64)
            .read_until(b'\n', &mut line)?;
        if size == 0 {
            return Ok(());
        }
        if size > MAX_REQUEST_BYTES + 1 || line.last() != Some(&b'\n') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Incomplete or oversized request",
            ));
        }
        counter.handle(serde_json::from_slice(&line)?, &mut output)?;
    }
}
