use serde_json::Value;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Request {
    pub host: String,
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

#[derive(Clone)]
pub struct Connection {
    pub host: String,
    pub alpn: Option<String>,
    pub client_hello: Vec<u8>,
    // received HTTP/2 bytes, in order
    pub http2: Vec<u8>,
}

#[derive(Clone)]
pub struct Websocket {
    pub host: String,
    pub request_lines: Vec<String>,
    pub messages: Vec<Value>,
}

#[derive(Clone, Default)]
pub struct Data {
    pub connections: Vec<Connection>,
    pub requests: Vec<Request>,
    pub websockets: Vec<Websocket>,
}

impl Data {
    pub fn gateway(&self) -> Option<&Websocket> {
        self.websockets
            .iter()
            .find(|w| w.host == "gateway.discord.gg")
    }

    pub fn identify(&self) -> Option<&Value> {
        self.gateway()?.messages.iter().find(|m| m["op"] == 2)
    }
}

#[derive(Default)]
pub struct Capture(Mutex<Data>);

#[derive(Clone, Copy)]
pub struct Slot(usize);

impl Capture {
    fn update<T>(&self, f: impl FnOnce(&mut Data) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    pub fn open(&self, connection: Connection) -> Slot {
        let mut data = self.0.lock().unwrap();
        data.connections.push(connection);
        Slot(data.connections.len() - 1)
    }

    pub fn http2_bytes(&self, slot: Slot, bytes: &[u8]) {
        self.update(|d| d.connections[slot.0].http2.extend_from_slice(bytes));
    }

    pub fn request(&self, request: Request) {
        self.update(|d| d.requests.push(request));
    }

    pub fn websocket(&self, websocket: Websocket) -> usize {
        self.update(|d| {
            d.websockets.push(websocket);
            d.websockets.len() - 1
        })
    }

    pub fn message(&self, websocket: usize, message: Value) {
        self.update(|d| d.websockets[websocket].messages.push(message));
    }

    pub fn snapshot(&self) -> Data {
        self.0.lock().unwrap().clone()
    }

    pub fn requests(&self) -> Vec<Request> {
        self.snapshot().requests
    }

    pub async fn wait(&self, limit: Duration, ready: impl Fn(&Data) -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < limit {
            if ready(&self.0.lock().unwrap()) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        false
    }
}
