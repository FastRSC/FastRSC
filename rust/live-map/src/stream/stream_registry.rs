//! `StreamRegistry`: every open stream client, and broadcasts of one event to them as `{"e": event, "d": data}`.
//! Broadcasts and the `has*` checks count only clients taking live frames.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use fastrsc_map::json::write_string;

use crate::obj::Obj;
use crate::stream::session::Message;
use crate::stream::stream_client::StreamClient;

/// Java keys its sets by the clients' identities, whose order nothing depends on.
type Clients = HashMap<u64, Arc<StreamClient>>;

#[derive(Default)]
pub struct StreamRegistry {
    clients: Mutex<Clients>,
    anonymous: Mutex<Clients>,
    shutting_down: Mutex<bool>,
}

/// `{"e": event, "d": data}` written. Java writes `Map.of("e", …, "d", …)`, an immutable map whose two keys come in an
/// order its JVM draws at start; this writes `e` first.
pub fn envelope_json(event: &str, payload: &Obj) -> String {
    let mut out = String::from("{\"e\":");
    write_string(event, &mut out);
    out.push_str(",\"d\":");
    payload.write(&mut out);
    out.push('}');
    out
}

impl StreamRegistry {
    pub fn new() -> StreamRegistry {
        StreamRegistry::default()
    }

    pub fn envelope(&self, event: &str, payload: &Obj) -> Message {
        Message::text(envelope_json(event, payload))
    }

    /// Adds the client, or closes it once [`StreamRegistry::close_all`] has run.
    pub fn register(&self, client: &Arc<StreamClient>) {
        let shutting_down = self.shutting_down.lock().unwrap();
        if *shutting_down {
            client.close();
            return;
        }
        // Anonymous first: a broadcast that sees the client in clients must already see it as anonymous.
        if !client.authed() {
            self.anonymous.lock().unwrap().insert(client.serial(), Arc::clone(client));
        }
        self.clients.lock().unwrap().insert(client.serial(), Arc::clone(client));
    }

    pub fn forget(&self, client: &StreamClient) {
        self.clients.lock().unwrap().remove(&client.serial());
        self.anonymous.lock().unwrap().remove(&client.serial());
    }

    fn clients(&self) -> Vec<Arc<StreamClient>> {
        self.clients.lock().unwrap().values().cloned().collect()
    }

    fn is_anonymous(&self, client: &StreamClient) -> bool {
        self.anonymous.lock().unwrap().contains_key(&client.serial())
    }

    pub fn has_anonymous_subscribers(&self) -> bool {
        let anonymous: Vec<Arc<StreamClient>> = self.anonymous.lock().unwrap().values().cloned().collect();
        anonymous.iter().any(|c| c.live_frames())
    }

    pub fn has_subscribers(&self) -> bool {
        self.clients().iter().any(|c| c.live_frames())
    }

    pub fn close_all(&self) {
        *self.shutting_down.lock().unwrap() = true;
        for client in self.clients() {
            self.forget(&client);
            client.close();
        }
    }

    pub fn broadcast(&self, event: &str, data: &Obj) {
        if !self.has_subscribers() {
            return;
        }
        let msg = self.envelope(event, data);
        for client in self.clients() {
            if client.live_frames() && !client.offer(msg.clone()) {
                self.forget(&client);
            }
        }
    }

    pub fn has_authed_subscribers(&self) -> bool {
        self.clients().iter().any(|c| c.live_frames() && c.authed())
    }

    pub fn broadcast_authed(&self, event: &str, data: &Obj) {
        if !self.has_authed_subscribers() {
            return;
        }
        let msg = self.envelope(event, data);
        for client in self.clients() {
            if client.live_frames() && client.authed() && !client.offer(msg.clone()) {
                self.forget(&client);
            }
        }
    }

    /// Sends `authed_data` to logged-in viewers and `anon_data` to the others.
    pub fn broadcast_scoped(&self, event: &str, authed_data: &Obj, anon_data: &Obj) {
        if !self.has_subscribers() {
            return;
        }
        let authed_msg = self.envelope(event, authed_data);
        let anon_msg = self.has_anonymous_subscribers().then(|| self.envelope(event, anon_data));
        for client in self.clients() {
            if !client.live_frames() {
                continue;
            }
            let msg = if self.is_anonymous(&client) { anon_msg.as_ref() } else { Some(&authed_msg) };
            if let Some(msg) = msg
                && !client.offer(msg.clone())
            {
                self.forget(&client);
            }
        }
    }
}
