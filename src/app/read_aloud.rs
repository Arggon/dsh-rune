use rune::Tx;
use serde_json::Value;

use super::App;
use crate::voice::read_aloud::{
    ReadAloudStatusState, ReadingNotice, sample_failure_is_credential, should_dispatch_segment,
};

impl App {
    pub(crate) fn reading_message(&self, message_id: &str) -> bool {
        self.read_aloud
            .reading
            .as_ref()
            .is_some_and(|(_, current)| current == message_id)
    }

    pub(crate) fn toggle_read_aloud(&mut self, session_id: &str, message_id: &str, tx: &mut Tx) {
        let was_reading = self.reading_message(message_id);
        let kept_before = self.read_aloud.kept.clone();
        self.stop_read_aloud(tx);
        if was_reading {
            return;
        }
        if self.read_aloud.kept.is_none() {
            self.read_aloud.kept = kept_before;
        }
        if message_id.is_empty() {
            self.notify(crate::t!("notify.read_aloud.failed"), tx);
            return;
        }
        self.read_aloud.reading = Some((session_id.to_string(), message_id.to_string()));
        self.read_aloud.audible = false;
        self.read_aloud.closing = false;
        let kept = self
            .read_aloud
            .kept
            .take()
            .filter(|(kept_session, kept_message, _, _)| {
                kept_session == session_id && kept_message == message_id
            });
        if let Some((_, _, plan, next)) = kept {
            self.read_aloud.plan = Some(plan);
            self.read_aloud.next_segment = next;
            self.read_aloud.received_segment = Some(next);
            if let Err(error) = self.read_aloud.open_output() {
                self.finish_reading(Some(ReadingNotice::Failed), tx, error);
                return;
            }
            self.maybe_dispatch_segment(tx);
            tx.instant();
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.finish_reading(Some(ReadingNotice::Failed), tx, "no bridge".to_string());
            return;
        };
        self.read_aloud_plan_request = Some(bridge.read_aloud_plan(session_id, message_id));
        tx.instant();
    }

    pub(crate) fn stop_read_aloud(&mut self, tx: &mut Tx) {
        self.stop_read_aloud_sample(tx);
        if let Some(id) = self.read_aloud_segment_request.take()
            && let Some(bridge) = &self.bridge
        {
            self.read_aloud_cancel_request = Some(bridge.read_aloud_cancel(id));
        }
        self.read_aloud_plan_request = None;
        self.read_aloud.close();
        self.read_aloud.reading = None;
        self.read_aloud.plan = None;
        self.read_aloud.next_segment = 0;
        self.read_aloud.received_segment = None;
        self.read_aloud.kept = None;
        tx.instant();
    }

    pub(crate) fn configure_read_aloud_voice(&mut self, voice: &str, tx: &mut Tx) {
        if voice.is_empty()
            || voice == self.read_aloud.current_voice()
            || self.read_aloud.configure_request.is_some()
        {
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.read_aloud.configure_failed = true;
            tx.instant();
            return;
        };
        self.read_aloud.configure_pending = voice.to_string();
        self.read_aloud.configure_failed = false;
        self.read_aloud.configure_request = Some(bridge.read_aloud_configure(voice));
        tx.instant();
    }

    pub(crate) fn request_read_aloud_follow(&mut self, tx: &mut Tx) {
        if self.read_aloud_status_request.is_some() {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        self.read_aloud_status_request = Some(bridge.read_aloud_follow());
        tx.instant();
    }

    pub(crate) fn toggle_read_aloud_sample(&mut self, tx: &mut Tx) {
        let active_voice = self
            .read_aloud
            .sample
            .as_ref()
            .map(|(voice, _)| voice.clone());
        let voice = self.read_aloud.current_voice().to_string();
        let rate = self.read_aloud.current_sample_rate();
        let kept_before = self.read_aloud.kept.clone();
        self.stop_read_aloud(tx);
        self.read_aloud.kept = kept_before;
        if active_voice.as_deref() == Some(voice.as_str()) && !voice.is_empty() {
            return;
        }
        if voice.is_empty() || rate == 0 {
            self.notify(crate::t!("notify.read_aloud.failed"), tx);
            return;
        }
        if self.read_aloud.status_known
            && self.read_aloud.status_state != ReadAloudStatusState::Ready
        {
            if self.read_aloud.status_state == ReadAloudStatusState::SignInRequired {
                self.notify(crate::t!("notify.read_aloud.sign_in_required"), tx);
            } else {
                self.notify(crate::t!("notify.read_aloud.service_unavailable"), tx);
            }
            return;
        }
        let Some(bridge) = &self.bridge else {
            self.notify(crate::t!("notify.read_aloud.failed"), tx);
            return;
        };
        self.read_aloud.sample = Some((voice.clone(), false));
        self.read_aloud.sample_closing = false;
        if let Err(error) = self.read_aloud.open_sample_output(rate) {
            self.finish_sample(Some(ReadingNotice::Failed), tx, error);
            return;
        }
        let language = sample_language();
        self.read_aloud.sample_request = Some(bridge.read_aloud_sample(&voice, &language));
        tx.instant();
    }

    pub(crate) fn stop_read_aloud_sample(&mut self, tx: &mut Tx) {
        if let Some(id) = self.read_aloud.sample_request.take()
            && let Some(bridge) = &self.bridge
        {
            self.read_aloud.sample_cancel_request = Some(bridge.read_aloud_cancel(id));
        }
        if self.read_aloud.sample.is_some() {
            self.read_aloud.close();
        }
        tx.instant();
    }

    fn finish_sample(&mut self, notice: Option<ReadingNotice>, tx: &mut Tx, _error: String) {
        if self.read_aloud.sample.is_none() && self.read_aloud.sample_request.is_none() {
            return;
        }
        self.read_aloud.sample_request = None;
        self.read_aloud.close();
        if let Some(notice) = notice {
            self.notify(sample_notice_copy(&notice), tx);
        }
    }

    fn maybe_dispatch_segment(&mut self, tx: &mut Tx) {
        let index = self.read_aloud.next_segment;
        let (plan, reading) = match (&self.read_aloud.plan, &self.read_aloud.reading) {
            (Some(plan), Some(reading)) => (plan.clone(), reading.clone()),
            _ => return,
        };
        if index >= plan.segments.len() {
            return;
        }
        if self.read_aloud_segment_request.is_some() {
            return;
        }
        if !should_dispatch_segment(index, self.read_aloud.buffered_ms(), plan.dispatch_below_ms) {
            return;
        }
        let Some(bridge) = &self.bridge else {
            return;
        };
        let segment = plan.segments[index];
        let id = bridge.read_aloud_synthesize(
            &reading.0,
            &reading.1,
            plan.seq,
            &plan.voice,
            segment.start,
            segment.end,
        );
        self.read_aloud_segment_request = Some(id);
        tx.instant();
    }

    pub(crate) fn fold_read_aloud_response(
        &mut self,
        id: u64,
        result: Result<Value, crate::runtime::RpcError>,
        tx: &mut Tx,
    ) -> Result<(), Result<Value, crate::runtime::RpcError>> {
        if Some(id) == self.read_aloud_cancel_request {
            self.read_aloud_cancel_request = None;
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.read_aloud.sample_cancel_request {
            self.read_aloud.sample_cancel_request = None;
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.read_aloud.configure_request {
            self.read_aloud.configure_request = None;
            match result {
                Ok(_) => {
                    if !self.read_aloud.configure_pending.is_empty() {
                        self.read_aloud.voice =
                            std::mem::take(&mut self.read_aloud.configure_pending);
                    }
                }
                Err(_) => {
                    self.read_aloud.configure_pending.clear();
                    self.read_aloud.configure_failed = true;
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.read_aloud.sample_request {
            match result {
                Ok(value) => {
                    if value.get("streamEnded").and_then(Value::as_bool) == Some(true) {
                        self.read_aloud.sample_request = None;
                        self.read_aloud.sample_closing = true;
                    } else if let Some(samples) =
                        crate::voice::read_aloud::parse_audio_frame(&value)
                    {
                        self.read_aloud.enqueue_sample(&samples);
                    }
                }
                Err(error) => {
                    let notice = notice_of(&error);
                    self.finish_sample(Some(notice), tx, error.message);
                    return Ok(());
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.read_aloud_plan_request {
            self.read_aloud_plan_request = None;
            match result {
                Ok(value) => match crate::voice::read_aloud::parse_reading_plan(&value) {
                    Some(plan) => {
                        if plan.segments.is_empty() {
                            self.finish_reading(Some(ReadingNotice::NoText), tx, String::new());
                            return Ok(());
                        }
                        self.read_aloud.plan = Some(plan);
                        self.read_aloud.next_segment = 0;
                        self.read_aloud.received_segment = Some(0);
                        if let Err(error) = self.read_aloud.open_output() {
                            self.finish_reading(Some(ReadingNotice::Failed), tx, error);
                            return Ok(());
                        }
                        self.maybe_dispatch_segment(tx);
                    }
                    None => {
                        self.finish_reading(Some(ReadingNotice::Failed), tx, String::new());
                    }
                },
                Err(error) => {
                    let notice = notice_of(&error);
                    self.finish_reading(Some(notice), tx, error.message);
                }
            }
            tx.instant();
            return Ok(());
        }
        if Some(id) == self.read_aloud_segment_request {
            match result {
                Ok(value) => {
                    if value.get("streamEnded").and_then(Value::as_bool) == Some(true) {
                        self.on_segment_stream_ended(tx);
                    } else if let Some(samples) =
                        crate::voice::read_aloud::parse_audio_frame(&value)
                    {
                        self.read_aloud.enqueue(&samples);
                    }
                }
                Err(error) => {
                    let notice = notice_of(&error);
                    self.read_aloud_segment_request = None;
                    self.finish_reading(Some(notice), tx, error.message);
                    return Ok(());
                }
            }
            tx.instant();
            return Ok(());
        }
        Err(result)
    }

    fn on_segment_stream_ended(&mut self, tx: &mut Tx) {
        self.read_aloud_segment_request = None;
        let index = self.read_aloud.next_segment;
        let done = self
            .read_aloud
            .plan
            .as_ref()
            .is_some_and(|plan| index + 1 >= plan.segments.len());
        self.read_aloud.next_segment = index + 1;
        self.read_aloud.received_segment = Some(index + 1);
        if done {
            self.read_aloud.closing = true;
        } else {
            self.maybe_dispatch_segment(tx);
        }
    }

    fn finish_reading(&mut self, notice: Option<ReadingNotice>, tx: &mut Tx, _error: String) {
        let (session_id, message_id) = self
            .read_aloud
            .reading
            .clone()
            .unwrap_or_else(|| (self.session.id.clone(), String::new()));
        let keep = notice.as_ref().is_some_and(ReadingNotice::passing)
            && self.read_aloud.plan.is_some()
            && !message_id.is_empty();
        if keep {
            let plan = self.read_aloud.plan.clone().expect("kept plan checked");
            let next = self.read_aloud.next_segment;
            self.read_aloud.kept = Some((session_id, message_id, plan, next));
        }
        self.read_aloud_plan_request = None;
        self.read_aloud_segment_request = None;
        self.read_aloud.reading = None;
        self.read_aloud.plan = None;
        self.read_aloud.next_segment = 0;
        self.read_aloud.received_segment = None;
        self.read_aloud.closing = false;
        self.read_aloud.close();
        if let Some(notice) = notice {
            self.notify(notice_copy(&notice), tx);
        }
    }

    pub(crate) fn drain_read_aloud(&mut self, tx: &mut Tx) -> bool {
        if self.read_aloud.reading.is_none()
            && self.read_aloud.plan.is_none()
            && self.read_aloud.sample.is_none()
        {
            return false;
        }
        let mut changed = false;
        if self.read_aloud.drain() {
            changed = true;
        }
        if self.read_aloud_segment_request.is_none()
            && !self.read_aloud.closing
            && self.read_aloud.plan.is_some()
        {
            let before = self.read_aloud_segment_request;
            self.maybe_dispatch_segment(tx);
            changed |= before != self.read_aloud_segment_request;
        }
        if self.read_aloud.closing && self.read_aloud.drained() {
            self.finish_reading(None, tx, String::new());
            changed = true;
        }
        if self.read_aloud.sample_closing
            && self.read_aloud.sample.is_some()
            && self.read_aloud.drained()
        {
            self.finish_sample(None, tx, String::new());
            changed = true;
        }
        if self.read_aloud.reading.is_some() || self.read_aloud.sample.is_some() {
            tx.wake_after(std::time::Duration::from_millis(250));
        }
        changed
    }
}

fn notice_of(error: &crate::runtime::RpcError) -> ReadingNotice {
    let remote_code = error
        .data
        .as_ref()
        .and_then(|data| data.get("remoteCode"))
        .and_then(Value::as_str);
    let synthesis_code = error.data.as_ref().and_then(|data| {
        data.get("code").and_then(Value::as_str).or_else(|| {
            data.get("details")
                .and_then(|details| details.get("code"))
                .and_then(Value::as_str)
        })
    });
    crate::voice::read_aloud::reading_notice_of(remote_code, synthesis_code)
}

fn notice_copy(notice: &ReadingNotice) -> String {
    match notice {
        ReadingNotice::NoText => crate::t!("notify.read_aloud.no_text").to_string(),
        ReadingNotice::MessageNotFound => {
            crate::t!("notify.read_aloud.message_not_found").to_string()
        }
        ReadingNotice::StalePlan => crate::t!("notify.read_aloud.stale_plan").to_string(),
        ReadingNotice::Synthesis(code) => match code.as_str() {
            "sign-in-required" => crate::t!("notify.read_aloud.sign_in_required").to_string(),
            "api-key-invalid" => crate::t!("notify.read_aloud.api_key_invalid").to_string(),
            "quota-exceeded" => crate::t!("notify.read_aloud.quota_exceeded").to_string(),
            "rate-limited" => crate::t!("notify.read_aloud.rate_limited").to_string(),
            "service-unavailable" => crate::t!("notify.read_aloud.service_unavailable").to_string(),
            "timeout" => crate::t!("notify.read_aloud.timeout").to_string(),
            "text-rejected" => crate::t!("notify.read_aloud.text_rejected").to_string(),
            _ => crate::t!("notify.read_aloud.failed").to_string(),
        },
        ReadingNotice::Failed => crate::t!("notify.read_aloud.failed").to_string(),
    }
}

fn sample_notice_copy(notice: &ReadingNotice) -> String {
    if sample_failure_is_credential(notice) {
        crate::t!("notify.read_aloud.sample_credential").to_string()
    } else {
        crate::t!("notify.read_aloud.sample_unavailable").to_string()
    }
}

fn sample_language() -> String {
    let id = crate::i18n::current_locale_id();
    if id == "zh" || id.starts_with("zh-") {
        "zh".to_string()
    } else {
        "en".to_string()
    }
}

#[cfg(test)]
mod tests;
