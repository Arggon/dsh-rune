//! Multiplexed WebSocket to /api/remote.mux (stream-protocol.ts).
//!
//! One physical socket carries every logical stream. The client opens a
//! stream with {type:open, streamId, endpoint, payload:{args}}, sends uplink
//! items with {type:item}, half-closes with {type:end}, and cancels with
//! {type:cancel}. The host answers {type:item, streamId, value},
//! {type:error, streamId, error:{code,message,details}}, or {type:end}.
//!
//! A dedicated thread owns the sync socket: it writes queued commands and
//! reads frames, answering host pings with pongs (tungstenite also handles
//! them internally; an explicit pong is harmless). Plain ws sockets get a
//! short read timeout so queued commands stay responsive; over TLS the
//! host heartbeat ping wakes the read at least every heartbeat interval.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

/// Read poll interval on plain ws sockets.
const READ_POLL: Duration = Duration::from_millis(200);

/// One server frame from the mux socket, already JSON-parsed.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ServerFrame {
    /// {type:item, streamId, value?} — a missing value parses as Null.
    Item {
        /// Logical stream the item belongs to.
        stream_id: String,
        /// Item payload (Null when the host sent no value).
        value: Value,
    },
    /// {type:error, streamId, error:{code,message,details}}.
    Error {
        /// Logical stream that failed.
        stream_id: String,
        /// Wire failure code.
        code: String,
        /// Wire failure message.
        message: String,
        /// Wire failure details.
        details: Value,
    },
    /// {type:end, streamId} — the host half-closed this stream.
    End {
        /// Logical stream that ended.
        stream_id: String,
    },
}

/// Mint one logical stream id.
pub(super) fn new_stream_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Client open frame for endpoint with wire args.
pub(super) fn open_frame(stream_id: &str, endpoint: &str, args: Value) -> Value {
    json!({ "type": "open", "streamId": stream_id, "endpoint": endpoint, "payload": { "args": args } })
}

/// Client uplink item frame. Wire parity: stream-protocol.ts uplink items
/// ({type:item}) are built here; no live stream sends payload items yet.
#[allow(dead_code)]
pub(super) fn item_frame(stream_id: &str, value: Value) -> Value {
    json!({ "type": "item", "streamId": stream_id, "value": value })
}

/// Client half-close frame. Wire parity: stream-protocol.ts half-close
/// ({type:end}) is built here; live streams currently end via cancel/close.
#[allow(dead_code)]
pub(super) fn end_frame(stream_id: &str) -> Value {
    json!({ "type": "end", "streamId": stream_id })
}

/// Client cancel frame.
pub(super) fn cancel_frame(stream_id: &str) -> Value {
    json!({ "type": "cancel", "streamId": stream_id })
}

/// Parse one server frame text. Malformed frames are a typed error the
/// caller reports as a transport disconnect, never silently dropped.
pub(super) fn parse_server_frame(text: &str) -> Result<ServerFrame, String> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| format!("mux frame is not JSON: {error}"))?;
    let Some(object) = value.as_object() else {
        return Err("mux frame is not an object".to_owned());
    };
    let stream_id = object
        .get("streamId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "mux frame carries no streamId".to_owned())?
        .to_owned();
    match object.get("type").and_then(Value::as_str) {
        Some("item") => Ok(ServerFrame::Item {
            stream_id,
            value: object.get("value").cloned().unwrap_or(Value::Null),
        }),
        Some("end") => Ok(ServerFrame::End { stream_id }),
        Some("error") => {
            let error = object.get("error").and_then(Value::as_object);
            Ok(ServerFrame::Error {
                stream_id,
                code: error
                    .and_then(|fields| fields.get("code"))
                    .and_then(Value::as_str)
                    .unwrap_or("gateway/internal")
                    .to_owned(),
                message: error
                    .and_then(|fields| fields.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or("stream failed")
                    .to_owned(),
                details: error
                    .and_then(|fields| fields.get("details"))
                    .cloned()
                    .unwrap_or_else(|| json!({})),
            })
        }
        other => Err(format!("unknown mux frame type {other:?}")),
    }
}

/// Failure starting the mux socket. Messages never carry the cookie.
#[derive(Debug, thiserror::Error)]
pub(super) enum MuxError {
    /// The WebSocket upgrade or connection failed.
    #[error("mux connect failure: {0}")]
    Connect(String),
    /// The origin did not name an http/https base.
    #[error("mux origin is not an http(s) origin")]
    BadOrigin,
}

enum MuxCommand {
    Send(Value),
    Close,
}

type FrameSink = Arc<dyn Fn(String) + Send + Sync>;
type CloseSink = Arc<dyn Fn(String) + Send + Sync>;

/// Handle to the mux socket thread. Dropping the handle closes the socket.
pub(super) struct MuxHandle {
    commands: Mutex<Option<Sender<MuxCommand>>>,
}

impl MuxHandle {
    /// Connect to origin/api/remote.mux with the session cookie and origin
    /// headers, then spawn the reader/writer thread. Incoming text frames go
    /// to on_text; on_close fires once with a cookie-free reason when the
    /// socket ends for any reason after connect.
    ///
    /// # Errors
    /// MuxError::BadOrigin for a non-http(s) origin; MuxError::Connect when
    /// the upgrade fails (including a rejected cookie, surfaced as HTTP 401).
    pub(super) fn start(
        origin: &str,
        cookie_pair: &str,
        on_text: impl Fn(String) + Send + Sync + 'static,
        on_close: impl Fn(String) + Send + Sync + 'static,
    ) -> Result<Self, MuxError> {
        let origin = origin.trim_end_matches('/');
        let ws_origin = if let Some(rest) = origin.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = origin.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            return Err(MuxError::BadOrigin);
        };
        let url = format!("{ws_origin}/api/remote.mux");
        let uri: tungstenite::http::Uri =
            url.parse()
                .map_err(|error: tungstenite::http::uri::InvalidUri| {
                    MuxError::Connect(error.to_string())
                })?;
        let request = tungstenite::ClientRequestBuilder::new(uri)
            .with_header("Cookie", cookie_pair.to_owned())
            .with_header("Origin", origin.to_owned());
        let (socket, _response) = tungstenite::client::connect_with_config(request, None, 0)
            .map_err(|error| MuxError::Connect(sanitize_connect_error(&error)))?;
        if let tungstenite::stream::MaybeTlsStream::Plain(stream) = socket.get_ref() {
            let _ = stream.set_read_timeout(Some(READ_POLL));
        }
        let (command_tx, command_rx) = channel::<MuxCommand>();
        let on_text: FrameSink = Arc::new(on_text);
        let on_close: CloseSink = Arc::new(on_close);
        std::thread::Builder::new()
            .name("dsh-rune-mux".to_owned())
            .spawn(move || run_loop(socket, command_rx, on_text, on_close))
            .map_err(|error| MuxError::Connect(error.to_string()))?;
        Ok(Self {
            commands: Mutex::new(Some(command_tx)),
        })
    }

    /// Queue one client frame for the socket thread.
    ///
    /// # Errors
    /// Returns the frame summary text when the socket thread is gone.
    pub(super) fn send(&self, frame: Value) -> Result<(), String> {
        let guard = self
            .commands
            .lock()
            .map_err(|_| "mux handle lock poisoned".to_owned())?;
        let Some(sender) = guard.as_ref() else {
            return Err("mux socket is closed".to_owned());
        };
        sender
            .send(MuxCommand::Send(frame))
            .map_err(|_| "mux socket thread is gone".to_owned())
    }

    /// Close the socket: the thread sends a WebSocket close and exits,
    /// firing on_close. Safe to call more than once.
    pub(super) fn close(&self) {
        let Ok(mut guard) = self.commands.lock() else {
            return;
        };
        if let Some(sender) = guard.take() {
            let _ = sender.send(MuxCommand::Close);
        }
    }
}

impl Drop for MuxHandle {
    fn drop(&mut self) {
        self.close();
    }
}

/// Keep connect errors free of request headers: tungstenite errors can echo
/// the handshake failure; only HTTP statuses and io causes are surfaced.
fn sanitize_connect_error(error: &tungstenite::Error) -> String {
    match error {
        tungstenite::Error::Http(response) => format!("HTTP {}", response.status()),
        tungstenite::Error::Io(inner) => inner.to_string(),
        _ => "websocket upgrade failed".to_owned(),
    }
}

fn run_loop(
    mut socket: tungstenite::WebSocket<tungstenite::stream::MaybeTlsStream<TcpStream>>,
    commands: Receiver<MuxCommand>,
    on_text: FrameSink,
    on_close: CloseSink,
) {
    let mut reason: Option<String> = None;
    'outer: loop {
        match commands.try_recv() {
            Ok(MuxCommand::Send(frame)) => {
                let text = frame.to_string();
                if let Err(error) = socket.write(tungstenite::Message::Text(text.into())) {
                    reason = Some(format!("mux write failed: {error}"));
                    break 'outer;
                }
                if let Err(error) = socket.flush() {
                    reason = Some(format!("mux flush failed: {error}"));
                    break 'outer;
                }
            }
            Ok(MuxCommand::Close) => break 'outer,
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break 'outer,
        }
        match socket.read() {
            Ok(tungstenite::Message::Text(text)) => on_text(text.to_string()),
            Ok(tungstenite::Message::Ping(payload)) => {
                let _ = socket.write(tungstenite::Message::Pong(payload));
                let _ = socket.flush();
            }
            Ok(tungstenite::Message::Close(_)) => {
                reason = Some("host closed the mux socket".to_owned());
                break 'outer;
            }
            Ok(_) => {}
            Err(tungstenite::Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                continue 'outer;
            }
            Err(tungstenite::Error::ConnectionClosed) | Err(tungstenite::Error::AlreadyClosed) => {
                reason = Some("mux socket closed".to_owned());
                break 'outer;
            }
            Err(error) => {
                reason = Some(format!("mux read failed: {error}"));
                break 'outer;
            }
        }
    }
    let _ = socket.close(None);
    let _ = socket.flush();
    on_close(reason.unwrap_or_else(|| "mux socket closed by client".to_owned()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_client_frames() {
        assert_eq!(
            open_frame("s1", "$events", json!({})),
            json!({ "type": "open", "streamId": "s1", "endpoint": "$events", "payload": { "args": {} } })
        );
        assert_eq!(
            item_frame("s1", json!(1)),
            json!({ "type": "item", "streamId": "s1", "value": 1 })
        );
        assert_eq!(end_frame("s1"), json!({ "type": "end", "streamId": "s1" }));
        assert_eq!(
            cancel_frame("s1"),
            json!({ "type": "cancel", "streamId": "s1" })
        );
    }

    #[test]
    fn parses_item_end_and_error_frames() {
        assert_eq!(
            parse_server_frame("{\"type\":\"item\",\"streamId\":\"s1\",\"value\":{\"a\":1}}")
                .unwrap(),
            ServerFrame::Item {
                stream_id: "s1".to_owned(),
                value: json!({ "a": 1 })
            }
        );
        assert_eq!(
            parse_server_frame("{\"type\":\"item\",\"streamId\":\"s1\"}").unwrap(),
            ServerFrame::Item {
                stream_id: "s1".to_owned(),
                value: Value::Null
            }
        );
        assert_eq!(
            parse_server_frame("{\"type\":\"end\",\"streamId\":\"s1\"}").unwrap(),
            ServerFrame::End {
                stream_id: "s1".to_owned()
            }
        );
        match parse_server_frame("{\"type\":\"error\",\"streamId\":\"s1\",\"error\":{\"code\":\"gateway/interactions-forbidden\",\"message\":\"no\",\"details\":{}}}").unwrap() {
            ServerFrame::Error { stream_id, code, .. } => {
                assert_eq!(stream_id, "s1");
                assert_eq!(code, "gateway/interactions-forbidden");
            }
            other => panic!("expected error frame, got {other:?}"),
        }
    }

    #[test]
    fn rejects_malformed_frames() {
        assert!(parse_server_frame("not json").is_err());
        assert!(parse_server_frame("{\"type\":\"item\"}").is_err());
        assert!(parse_server_frame("{\"type\":\"mystery\",\"streamId\":\"s1\"}").is_err());
    }

    #[test]
    fn stream_ids_are_unique() {
        assert_ne!(new_stream_id(), new_stream_id());
    }
}

#[cfg(test)]
mod fixture_tests {
    use super::*;
    use crate::runtime::remote::connect::{Interactions, exchange};
    use crate::runtime::remote::events::{DownlinkFrame, parse_downlink};
    use crate::runtime::remote::rpc::{agent, post_unary};
    use std::sync::mpsc::channel;
    use std::time::{Duration, Instant};

    /// Live-fixture proof: token exchange -> session/list -> $events ready.
    ///
    /// Ignored by default. Start a local host first, for example with a
    /// temporary DSH_HOME: `pnpm dsh web --port 0 --no-open`, copy the token
    /// from the printed dsh web URL, then run with
    /// DSH_RUNE_TEST_WEB_ORIGIN=http://127.0.0.1:<port> and
    /// DSH_RUNE_TEST_WEB_TOKEN=<token> set: `cargo test -- --ignored`.
    #[test]
    #[ignore = "requires a manually started local dsh web fixture (see test docs)"]
    fn gateway_exchange_list_and_events_ready() {
        let (Ok(origin), Ok(token)) = (
            std::env::var("DSH_RUNE_TEST_WEB_ORIGIN"),
            std::env::var("DSH_RUNE_TEST_WEB_TOKEN"),
        ) else {
            eprintln!("skipping: DSH_RUNE_TEST_WEB_ORIGIN/DSH_RUNE_TEST_WEB_TOKEN unset");
            return;
        };
        let cookie = exchange(&origin, &token, Interactions::Answer).expect("connect exchange");
        assert!(cookie.contains('='), "cookie pair carries a name and value");
        let listed = post_unary(
            &agent(Duration::from_secs(15)),
            &origin,
            &cookie,
            "session/list",
            json!({ "_request": {} }),
        )
        .expect("session/list");
        assert!(
            listed.get("items").is_some_and(Value::is_array),
            "session/list returns items: {listed}"
        );

        let (frame_tx, frame_rx) = channel::<String>();
        let (close_tx, _close_rx) = channel::<String>();
        let mux = MuxHandle::start(
            &origin,
            &cookie,
            move |text| {
                let _ = frame_tx.send(text);
            },
            move |reason| {
                let _ = close_tx.send(reason);
            },
        )
        .expect("mux connect");
        let stream_id = new_stream_id();
        mux.send(open_frame(&stream_id, "$events", json!({})))
            .expect("open $events");
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut ready_client_id = String::new();
        while Instant::now() < deadline {
            let text = frame_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("mux frame before deadline");
            match parse_server_frame(&text).expect("server frame") {
                ServerFrame::Item {
                    stream_id: got,
                    value,
                } if got == stream_id => match parse_downlink(&value).expect("downlink frame") {
                    DownlinkFrame::Ready { client_id, .. } => {
                        ready_client_id = client_id;
                        break;
                    }
                    other => panic!("expected ready, got {other:?}"),
                },
                ServerFrame::Error { code, message, .. } => {
                    panic!("mux stream failed: {code}: {message}")
                }
                _ => {}
            }
        }
        mux.close();
        assert!(
            !ready_client_id.is_empty(),
            "$events ready carries a clientId"
        );
    }
}
