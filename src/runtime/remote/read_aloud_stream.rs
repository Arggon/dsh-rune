use std::sync::mpsc::Sender;

use serde_json::Value;

use super::backend::RemoteInner;
use super::mux::{cancel_frame, new_stream_id, open_frame};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum StreamOutcome {
    Item(Value),
    End,
    Error {
        code: String,
        message: String,
        details: Value,
    },
}

impl RemoteInner {
    pub(super) fn open_read_aloud_stream(
        &self,
        endpoint: &str,
        args: Value,
        sink: Sender<StreamOutcome>,
    ) -> Result<String, String> {
        let stream_id = new_stream_id();
        if let Ok(mut streams) = self.read_aloud_streams.lock() {
            streams.insert(stream_id.clone(), sink);
        }
        if let Err(error) = self.send_mux(open_frame(&stream_id, endpoint, args)) {
            if let Ok(mut streams) = self.read_aloud_streams.lock() {
                streams.remove(&stream_id);
            }
            return Err(error);
        }
        Ok(stream_id)
    }

    pub(super) fn cancel_read_aloud_stream(&self, stream_id: &str) {
        if let Ok(mut streams) = self.read_aloud_streams.lock() {
            streams.remove(stream_id);
        }
        let _ = self.send_mux(cancel_frame(stream_id));
    }

    pub(super) fn read_aloud_sink(&self, stream_id: &str) -> Option<Sender<StreamOutcome>> {
        self.read_aloud_streams
            .lock()
            .ok()
            .and_then(|streams| streams.get(stream_id).cloned())
    }

    pub(super) fn remove_read_aloud_sink(&self, stream_id: &str) {
        if let Ok(mut streams) = self.read_aloud_streams.lock() {
            streams.remove(stream_id);
        }
    }
}
