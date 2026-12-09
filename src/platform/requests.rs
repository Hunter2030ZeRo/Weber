use anyhow::{Result, anyhow, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

type Completion = Result<Value, String>;
type Ticket = (u64, Arc<AtomicBool>, mpsc::SyncSender<Completion>);

struct Pending {
    owner: u64,
    ready: mpsc::Receiver<Completion>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

struct State {
    next: u64,
    pending: BTreeMap<u64, Pending>,
}

pub(super) struct Requests<const LIMIT: usize>(Mutex<State>);

impl<const LIMIT: usize> Requests<LIMIT> {
    pub const fn new() -> Self {
        Self(Mutex::new(State {
            next: 0,
            pending: BTreeMap::new(),
        }))
    }

    pub fn reserve(&self, owner: u64) -> Result<Ticket> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| anyhow!("Native request lock failed"))?;
        ensure!(state.pending.len() < LIMIT, "Native request limit reached");
        let (send, ready) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        state.next += 1;
        let id = state.next;
        state.pending.insert(
            id,
            Pending {
                owner,
                ready,
                cancelled: cancelled.clone(),
            },
        );
        Ok((id, cancelled, send))
    }

    fn add(
        &self,
        owner: u64,
        start: impl FnOnce(Arc<AtomicBool>, mpsc::SyncSender<Completion>) -> Result<()>,
    ) -> Result<Value> {
        let (id, cancelled, send) = self.reserve(owner)?;
        if let Err(error) = start(cancelled, send) {
            self.cancel(owner, &json!({"requestId": id}))?;
            return Err(error);
        }
        Ok(json!({"id": id}))
    }

    pub fn complete(&self, owner: u64, run: impl FnOnce() -> Result<Value>) -> Result<Value> {
        self.add(owner, |_, send| {
            send.send(run().map_err(|error| error.to_string()))?;
            Ok(())
        })
    }

    #[cfg(windows)]
    pub fn spawn(
        &self,
        owner: u64,
        thread: &str,
        run: impl FnOnce(Arc<AtomicBool>) -> Result<Value> + Send + 'static,
    ) -> Result<Value> {
        self.add(owner, |cancelled, send| {
            std::thread::Builder::new()
                .name(thread.into())
                .spawn(move || {
                    let _ = send.send(run(cancelled).map_err(|error| error.to_string()));
                })?;
            Ok(())
        })
    }

    fn id(request: &Value) -> Result<u64> {
        request["requestId"]
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or_else(|| anyhow!("Native request ID required"))
    }

    pub fn poll(&self, owner: u64, request: &Value) -> Result<Value> {
        let id = Self::id(request)?;
        let mut state = self
            .0
            .lock()
            .map_err(|_| anyhow!("Native request lock failed"))?;
        let ready = state
            .pending
            .get(&id)
            .filter(|pending| pending.owner == owner)
            .ok_or_else(|| anyhow!("Unknown native request"))?
            .ready
            .try_recv();
        if matches!(ready, Err(mpsc::TryRecvError::Empty)) {
            return Ok(json!({"pending": true}));
        }
        state.pending.remove(&id);
        match ready {
            Ok(Ok(value)) => Ok(json!({"pending": false, "value": value})),
            Ok(Err(message)) => Err(anyhow!(message)),
            Err(_) => Err(anyhow!("Native request worker stopped")),
        }
    }

    pub fn cancel(&self, owner: u64, request: &Value) -> Result<()> {
        let id = Self::id(request)?;
        let mut state = self
            .0
            .lock()
            .map_err(|_| anyhow!("Native request lock failed"))?;
        ensure!(
            state
                .pending
                .get(&id)
                .is_some_and(|pending| pending.owner == owner),
            "Unknown native request"
        );
        state.pending.remove(&id);
        Ok(())
    }

    pub fn close_window(&self, owner: u64) {
        if let Ok(mut state) = self.0.lock() {
            state.pending.retain(|_, pending| pending.owner != owner);
        }
    }

    pub fn shutdown(&self) {
        if let Ok(mut state) = self.0.lock() {
            state.pending.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_requests_to_their_owner_and_reuses_slots() -> Result<()> {
        let store = Requests::<1>::new();
        let accepted = store.complete(7, || Ok(json!("한글")))?;
        let request = json!({"requestId": accepted["id"]});
        assert!(store.poll(8, &request).is_err());
        assert!(store.cancel(8, &request).is_err());
        assert!(store.complete(7, || Ok(Value::Null)).is_err());
        assert_eq!(
            store.poll(7, &request)?,
            json!({"pending": false, "value": "한글"})
        );
        assert!(store.poll(7, &request).is_err());
        assert!(store.complete(7, || Ok(Value::Null)).is_ok());
        Ok(())
    }

    #[test]
    fn closing_an_owner_signals_cancellation() -> Result<()> {
        let store = Requests::<1>::new();
        let mut flag = None;
        store.add(7, |cancelled, _| {
            flag = Some(cancelled);
            Ok(())
        })?;
        let flag = flag.ok_or_else(|| anyhow!("Missing cancellation flag"))?;
        assert!(!flag.load(Ordering::Acquire));
        store.close_window(8);
        assert!(!flag.load(Ordering::Acquire));
        store.close_window(7);
        assert!(flag.load(Ordering::Acquire));
        Ok(())
    }
}
