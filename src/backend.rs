use anyhow::{Context, Result, anyhow, ensure};
use bytes::Bytes;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

pub(crate) const PROTOCOL_VERSION: u64 = 1;

const MAX_REPLY: usize = 1024 * 1024;
const MAX_REQUEST: usize = 48 * 1024;
const MAX_PENDING: usize = 128;
const BLOB_TTL: Duration = Duration::from_secs(65);

struct Blob {
    id: u64,
    owner: u64,
    created: Instant,
    token: String,
    bytes: Option<Bytes>,
}
struct Pending {
    owner: u64,
    created: Instant,
    result: Option<Value>,
}
struct State {
    alive: bool,
    failure: String,
    pending: BTreeMap<u64, Pending>,
    subscriptions: BTreeMap<u64, u64>,
    events: VecDeque<(u64, Value)>,
    event_bytes: usize,
    delivering: BTreeMap<u64, (u64, bool)>,
    ended: BTreeSet<u64>,
    blob: Option<Blob>,
}
struct Bridge {
    child: Child,
    lifetime: crate::platform::process::BackendLifetime,
    writes: mpsc::SyncSender<String>,
    state: Arc<Mutex<State>>,
    capability: String,
    runtime: String,
    bulk: bool,
    next: u64,
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.lifetime.terminate();
        let _ = self.child.kill();
        let _ = self.child.wait();
        // Reader/writer threads own only pipes/shared state. They are not joined
        // on the UI thread: an app's grandchild may have inherited a pipe.
    }
}
static WAKE_PENDING: AtomicBool = AtomicBool::new(false);
type WakeCallback = Box<dyn Fn() + Send>;
static WAKER: Mutex<Option<WakeCallback>> = Mutex::new(None);
pub fn set_waker(waker: winit::event_loop::EventLoopProxy<crate::host::Wake>) {
    set_wake_callback(move || {
        let _ = waker.send_event(crate::host::Wake::Backend);
    });
}
pub fn set_wake_callback(waker: impl Fn() + Send + 'static) {
    if let Ok(mut slot) = WAKER.lock() {
        *slot = Some(Box::new(waker));
    }
}
fn notify() {
    if !WAKE_PENDING.swap(true, Ordering::AcqRel)
        && let Ok(slot) = WAKER.lock()
        && let Some(waker) = &*slot
    {
        waker();
    }
}
pub fn take_events() -> Vec<(u64, Value)> {
    if let Ok(slot) = BACKEND.lock()
        && let Some(bridge) = &*slot
        && let Ok(mut state) = bridge.state.lock()
    {
        WAKE_PENDING.store(false, Ordering::Release);
        let mut deliver = Vec::new();
        let mut retained = VecDeque::new();
        while let Some((owner, event)) = state.events.pop_front() {
            if let std::collections::btree_map::Entry::Vacant(entry) = state.delivering.entry(owner)
            {
                entry.insert((event["id"].as_u64().unwrap_or(0), event["kind"] == "end"));
                state.event_bytes = state.event_bytes.saturating_sub(event.to_string().len());
                deliver.push((owner, event));
            } else {
                retained.push_back((owner, event));
            }
        }
        state.events = retained;
        return deliver;
    }
    Vec::new()
}
pub fn acknowledge(owner: u64) {
    if let Ok(slot) = BACKEND.lock()
        && let Some(bridge) = &*slot
        && let Ok(mut state) = bridge.state.lock()
    {
        if let Some((id, terminal)) = state.delivering.remove(&owner)
            && terminal
        {
            state.subscriptions.remove(&id);
            state.ended.remove(&id);
        }
        if state
            .events
            .iter()
            .any(|(candidate, _)| *candidate == owner)
        {
            notify();
        }
    }
}
pub fn close_window(owner: u64) {
    if let Ok(mut slot) = BACKEND.lock()
        && let Some(bridge) = &mut *slot
        && let Ok(mut state) = bridge.state.lock()
    {
        let calls: Vec<_> = state
            .pending
            .iter()
            .filter_map(|(id, call)| (call.owner == owner).then_some(*id))
            .collect();
        for id in calls {
            state.pending.remove(&id);
            let _ = bridge
                .writes
                .try_send(json!({ "op": "cancel", "id": id }).to_string());
        }
        let ids: Vec<_> = state
            .subscriptions
            .iter()
            .filter_map(|(id, candidate)| (*candidate == owner).then_some(*id))
            .collect();
        for id in ids {
            state.subscriptions.remove(&id);
            state.ended.remove(&id);
            let _ = bridge
                .writes
                .try_send(json!({ "op": "cancel", "id": id }).to_string());
        }
        if state.blob.as_ref().is_some_and(|blob| blob.owner == owner) {
            state.blob.take();
        }
        state.delivering.remove(&owner);
        state.events.retain(|(candidate, _)| *candidate != owner);
        state.event_bytes = state
            .events
            .iter()
            .map(|(_, value)| value.to_string().len())
            .sum();
    }
}
static BACKEND: Mutex<Option<Bridge>> = Mutex::new(None);
pub struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut slot) = BACKEND.lock() {
            slot.take();
        }
    }
}
pub(crate) fn random_capability() -> Result<String> {
    let provider = rustls::crypto::CryptoProvider::get_default()
        .ok_or_else(|| anyhow!("TLS provider missing"))?;
    let mut bytes = [0; 32];
    provider
        .secure_random
        .fill(&mut bytes)
        .map_err(|_| anyhow!("Capability generation failed"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
pub fn start(path: &Path, cwd: &Path, supplied: Option<String>) -> Result<Guard> {
    let capability = supplied.map_or_else(random_capability, Ok)?;
    ensure!(
        capability.len() == 64 && capability.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid backend capability"
    );
    let mut slot = BACKEND.lock().map_err(|_| anyhow!("Backend lock failed"))?;
    ensure!(slot.is_none(), "Backend already started");
    let mut command = Command::new(path);
    command
        .current_dir(cwd)
        .env("WEBER_APP_DIR", cwd)
        .env("WEBER_HOST_EXECUTABLE", std::env::current_exe()?)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    let bulk_setup = weber_ipc::HostSetup::prepare(&mut command);
    let (mut child, lifetime) = crate::platform::process::start_backend(&mut command)
        .context("Starting application backend")?;
    let bulk_receiver = bulk_setup.connect(&child);
    let input = child
        .stdin
        .take()
        .ok_or_else(|| anyhow!("Backend stdin missing"))?;
    let output = child
        .stdout
        .take()
        .ok_or_else(|| anyhow!("Backend stdout missing"))?;
    let state = Arc::new(Mutex::new(State {
        alive: true,
        failure: String::new(),
        pending: BTreeMap::new(),
        subscriptions: BTreeMap::new(),
        events: VecDeque::new(),
        event_bytes: 0,
        delivering: BTreeMap::new(),
        ended: BTreeSet::new(),
        blob: None,
    }));
    let (writes, receive) = mpsc::sync_channel::<String>(MAX_PENDING);
    let (ready, hello) = mpsc::sync_channel::<Result<(String, bool), String>>(1);
    let writer_state = state.clone();
    std::thread::spawn(move || {
        let mut input = input;
        for line in receive {
            if let Err(error) = input
                .write_all(line.as_bytes())
                .and_then(|()| input.write_all(b"\n"))
            {
                fail(&writer_state, format!("Backend write failed: {error}"));
                break;
            }
        }
    });
    let reader_state = state.clone();
    let reader_writes = writes.clone();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(output);
        let result = (|| -> Result<()> {
            let first = packet(&mut reader)?;
            ensure!(
                first["protocol"] == PROTOCOL_VERSION && first["ready"] == true,
                "Backend startup failed: {first}"
            );
            let version = first["runtime"]
                .as_str()
                .ok_or_else(|| anyhow!("Backend runtime version missing"))?;
            let bulk = first["bulk"] == weber_ipc::VERSION;
            ready
                .send(Ok((version.to_owned(), bulk)))
                .map_err(|_| anyhow!("Backend startup abandoned"))?;
            loop {
                let reply = packet(&mut reader)?;
                let id = reply["id"]
                    .as_u64()
                    .ok_or_else(|| anyhow!("Backend response id missing"))?;
                if reply["kind"] == "blob" {
                    ensure!(bulk, "Backend did not negotiate bulk replies");
                    let frame: weber_ipc::Frame = serde_json::from_value(reply)?;
                    let transport = frame.transport;
                    let data = bulk_receiver.receive_bytes(frame, &mut reader);
                    // A truncated pipe payload leaves no safe frame boundary.
                    let data = if transport == weber_ipc::Transport::Pipe {
                        Ok(data?)
                    } else {
                        data
                    };
                    #[cfg(windows)]
                    if transport != weber_ipc::Transport::Pipe {
                        let _ = reader_writes
                            .try_send(json!({ "op": "blob.release", "id": id }).to_string());
                    }
                    accept_blob(&reader_state, id, transport, data)?;
                    continue;
                }
                if reply["kind"] == "event" || reply["kind"] == "end" {
                    ensure!(
                        if reply["kind"] == "event" {
                            reply.get("value").is_some()
                        } else {
                            reply["ok"].is_boolean()
                        },
                        "Invalid backend event"
                    );
                    let mut shared = reader_state
                        .lock()
                        .map_err(|_| anyhow!("Backend state poisoned"))?;
                    if let Some(owner) = shared.subscriptions.get(&id).copied() {
                        if shared.ended.contains(&id) {
                            continue;
                        }
                        let mut event = reply;
                        let bytes = event.to_string().len();
                        if bytes > 32768
                            || shared.events.len() >= 128
                            || shared.event_bytes + bytes > 2 * 1024 * 1024
                        {
                            shared.ended.insert(id);
                            let _ = reader_writes
                                .try_send(json!({ "op": "cancel", "id": id }).to_string());
                            shared
                                .events
                                .retain(|(_, value)| value["id"].as_u64() != Some(id));
                            shared.event_bytes = shared
                                .events
                                .iter()
                                .map(|(_, value)| value.to_string().len())
                                .sum();
                            event = json!({ "id": id, "kind": "end", "ok": false, "error": { "name": "BackendOverflowError", "message": "Backend event queue overflow" } });
                        } else if event["kind"] == "end" {
                            shared.ended.insert(id);
                        }
                        shared.event_bytes += event.to_string().len();
                        shared.events.push_back((owner, event));
                        let wake = !shared.delivering.contains_key(&owner);
                        drop(shared);
                        if wake {
                            notify();
                        }
                    }
                    continue;
                }
                ensure!(reply["ok"].is_boolean(), "Invalid backend response");
                ensure!(
                    if reply["ok"] == true {
                        reply.get("result").is_some()
                    } else {
                        reply["error"]["message"].is_string()
                    },
                    "Invalid backend response payload"
                );
                let mut shared = reader_state
                    .lock()
                    .map_err(|_| anyhow!("Backend state poisoned"))?;
                if shared
                    .blob
                    .as_ref()
                    .is_some_and(|blob| blob.id == id && blob.bytes.is_none())
                {
                    shared.blob.take();
                }
                if let Some(call) = shared.pending.get_mut(&id) {
                    call.result = Some(reply);
                }
            }
        })();
        if let Err(error) = result {
            let message = format!("Backend stopped: {error}");
            let _ = ready.try_send(Err(message.clone()));
            fail(&reader_state, message);
        }
    });
    let mut bridge = Bridge {
        child,
        lifetime,
        writes,
        state,
        capability,
        runtime: String::new(),
        bulk: false,
        next: 1,
    };
    (bridge.runtime, bridge.bulk) = hello
        .recv_timeout(Duration::from_secs(5))
        .context("Application backend startup timeout")?
        .map_err(anyhow::Error::msg)?;
    *slot = Some(bridge);
    Ok(Guard)
}
fn packet(reader: &mut BufReader<std::process::ChildStdout>) -> Result<Value> {
    let mut bytes = Vec::new();
    let length = reader
        .take(MAX_REPLY as u64 + 1)
        .read_until(b'\n', &mut bytes)?;
    ensure!(length > 0, "Backend stdout closed");
    ensure!(
        length <= MAX_REPLY && bytes.last() == Some(&b'\n'),
        "Backend response exceeds limit or is truncated"
    );
    Ok(serde_json::from_slice(&bytes)?)
}
fn fail(state: &Mutex<State>, message: String) {
    if let Ok(mut state) = state.lock() {
        state.alive = false;
        state.blob.take();
        state.failure = message.clone();
        let subscriptions = state.subscriptions.clone();
        for (id, owner) in subscriptions {
            if !state.ended.insert(id) {
                continue;
            }
            state.events.push_back((owner, json!({ "id": id, "kind": "end", "ok": false, "error": { "name": "BackendError", "message": message } })));
        }
        notify();
        for call in state.pending.values_mut() {
            if call.result.is_none() {
                call.result = Some(
                    json!({ "ok": false, "error": { "name": "BackendError", "message": message } }),
                );
            }
        }
    }
}
pub fn capability() -> Option<String> {
    BACKEND
        .lock()
        .ok()?
        .as_ref()
        .map(|bridge| bridge.capability.clone())
}
pub fn authorized(candidate: &str) -> bool {
    capability().is_some_and(|expected| expected == candidate)
}
pub fn exchange(payload: &str) -> String {
    let result = (|| -> Result<Value> {
        ensure!(
            payload.len() <= MAX_REQUEST,
            "Backend request exceeds 48KiB"
        );
        let request: Value = serde_json::from_str(payload)?;
        let mut slot = BACKEND.lock().map_err(|_| anyhow!("Backend lock failed"))?;
        let bridge = slot
            .as_mut()
            .ok_or_else(|| anyhow!("This application has no backend"))?;
        let mut state = bridge
            .state
            .lock()
            .map_err(|_| anyhow!("Backend state failed"))?;
        state
            .pending
            .retain(|_, call| call.created.elapsed() < Duration::from_secs(65));
        if state
            .blob
            .as_ref()
            .is_some_and(|blob| blob.created.elapsed() >= BLOB_TTL)
        {
            state.blob.take();
        }
        match request["op"].as_str() {
            Some("call" | "subscribe" | "blob") => {
                ensure!(state.alive, "{}", state.failure);
                let method = request["method"]
                    .as_str()
                    .ok_or_else(|| anyhow!("Backend method required"))?;
                ensure!(
                    !method.is_empty()
                        && method.len() <= 128
                        && method.as_bytes()[0].is_ascii_alphabetic()
                        && method
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)),
                    "Invalid backend method"
                );
                ensure!(
                    state.pending.len() + state.subscriptions.len() < MAX_PENDING,
                    "Too many pending backend calls"
                );
                ensure!(
                    bridge.next < 9_007_199_254_740_991,
                    "Backend request id exhausted"
                );
                let id = bridge.next;
                bridge.next += 1;
                let owner = crate::native::current_id();
                let created = Instant::now();
                let mut message = json!({ "op": request["op"], "id": id, "method": method, "params": request.get("params").unwrap_or(&Value::Null) });
                if request["op"] == "blob" {
                    ensure!(
                        bridge.bulk && crate::assets::application().is_some(),
                        "Backend bulk replies unavailable"
                    );
                    if state.blob.is_some() {
                        return Ok(json!({ "ok": false, "error": {
                            "name": "BackendBulkBusy", "message": "A bulk reply is already pending"
                        } }));
                    }
                    let transport: weber_ipc::Transport =
                        serde_json::from_value(request["transport"].clone())?;
                    message["op"] = "call".into();
                    message["blob"] = serde_json::to_value(transport)?;
                    state.blob = Some(Blob {
                        id,
                        owner,
                        created,
                        token: random_capability()?,
                        bytes: None,
                    });
                }
                let line = message.to_string();
                if request["op"] == "subscribe" {
                    ensure!(
                        state.subscriptions.len() < 64,
                        "Too many backend subscriptions"
                    );
                    state.subscriptions.insert(id, crate::native::current_id());
                } else {
                    state.pending.insert(
                        id,
                        Pending {
                            owner,
                            created,
                            result: None,
                        },
                    );
                }
                if let Err(error) = bridge.writes.try_send(line) {
                    state.pending.remove(&id);
                    state.subscriptions.remove(&id);
                    if state.blob.as_ref().is_some_and(|blob| blob.id == id) {
                        state.blob.take();
                    }
                    return Err(anyhow!("Backend write queue unavailable: {error}"));
                }
                Ok(json!({ "ok": true, "id": id }))
            }
            Some("poll") => {
                let id = request["id"]
                    .as_u64()
                    .ok_or_else(|| anyhow!("Backend request id required"))?;
                let call = state
                    .pending
                    .get_mut(&id)
                    .ok_or_else(|| anyhow!("Unknown backend request"))?;
                ensure!(
                    call.owner == crate::native::current_id(),
                    "Unknown backend request"
                );
                if let Some(result) = call.result.take() {
                    state.pending.remove(&id);
                    return Ok(result);
                }
                ensure!(state.alive, "{}", state.failure);
                Ok(json!({ "ok": true, "pending": true }))
            }
            Some("cancel") => {
                let id = request["id"]
                    .as_u64()
                    .ok_or_else(|| anyhow!("Backend request id required"))?;
                let owner = crate::native::current_id();
                ensure!(
                    !state
                        .pending
                        .get(&id)
                        .is_some_and(|call| call.owner != owner)
                        && !state
                            .subscriptions
                            .get(&id)
                            .is_some_and(|&window| window != owner)
                        && !state
                            .blob
                            .as_ref()
                            .is_some_and(|blob| blob.id == id && blob.owner != owner),
                    "Unknown backend request"
                );
                state.pending.remove(&id);
                if state.blob.as_ref().is_some_and(|blob| blob.id == id) {
                    state.blob.take();
                }
                state.subscriptions.remove(&id);
                state.ended.remove(&id);
                state
                    .events
                    .retain(|(_, value)| value["id"].as_u64() != Some(id));
                state.event_bytes = state
                    .events
                    .iter()
                    .map(|(_, value)| value.to_string().len())
                    .sum();
                let _ = bridge
                    .writes
                    .try_send(serde_json::to_string(&json!({ "op": "cancel", "id": id }))?);
                Ok(json!({ "ok": true }))
            }
            Some("status") => Ok(
                json!({ "ok": true, "alive": state.alive, "pid": bridge.child.id(), "runtime": bridge.runtime, "pending": state.pending.len(), "bulk": if bridge.bulk && crate::assets::application().is_some() { weber_ipc::VERSION } else { 0 } }),
            ),
            _ => Err(anyhow!("Unknown backend operation")),
        }
    })();
    let reply = match result {
        Ok(value) => value,
        Err(error) => {
            json!({ "ok": false, "error": { "name": "BackendError", "message": error.to_string() } })
        }
    };
    reply.to_string()
}

fn accept_blob(
    state: &Mutex<State>,
    id: u64,
    transport: weber_ipc::Transport,
    data: std::io::Result<Bytes>,
) -> Result<()> {
    let mut state = state
        .lock()
        .map_err(|_| anyhow!("Backend state poisoned"))?;
    let Some(blob) = state
        .blob
        .as_mut()
        .filter(|blob| blob.id == id && blob.bytes.is_none())
    else {
        return Ok(());
    };
    let reply = match data {
        Ok(bytes) => {
            let length = bytes.len();
            blob.bytes = Some(bytes);
            json!({ "id": id, "ok": true, "result": {
                "token": blob.token, "length": length, "transport": transport,
                "ipcMicros": blob.created.elapsed().as_micros() as u64
            } })
        }
        Err(error) => {
            state.blob.take();
            json!({ "id": id, "ok": false, "error": {
                "name": "BackendMappingError", "message": error.to_string()
            } })
        }
    };
    if let Some(call) = state.pending.get_mut(&id) {
        call.result = Some(reply);
    }
    Ok(())
}

pub(crate) fn take_blob(token: &str) -> Option<Bytes> {
    let slot = BACKEND.lock().ok()?;
    let mut state = slot.as_ref()?.state.lock().ok()?;
    let blob = state.blob.as_ref()?;
    if blob.created.elapsed() >= BLOB_TTL {
        state.blob.take();
        return None;
    }
    if blob.token != token || blob.bytes.is_none() {
        return None;
    }
    state.blob.take()?.bytes
}
