use super::*;

pub struct VoiceSetupRow {
    /// Registered provider identity.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Where recognition runs (`host-local` or `cloud`).
    #[allow(dead_code)] // Catalog-reported; retained for row parity, not yet rendered.
    pub location: String,
    /// Accepted language hints; always includes `auto`.
    pub languages: Vec<String>,
    /// The resolved selection points at this provider.
    pub selected: bool,
    /// Readiness phase as reported (`ready`, `unprepared`, peers).
    pub phase: String,
    /// Why an `unavailable` provider cannot record yet.
    pub reason: Option<String>,
    /// Failure message for a `failed` provider.
    pub message: Option<String>,
    /// Resource being downloaded for a `downloading` provider.
    pub resource: Option<String>,
    /// Downloaded bytes so far for a `downloading` provider.
    pub completed_bytes: Option<u64>,
    /// Total resource bytes for a `downloading` provider, when known.
    pub total_bytes: Option<u64>,
    /// Current ordered step kind for in-progress phases.
    pub step: Option<String>,
    /// Ordered preparation steps for in-progress phases.
    pub steps: Vec<SpeechPreparationStep>,
    /// Explicit preparation may be dispatched for this provider now:
    /// it still needs preparation (or failed / was cancelled) and no
    /// prepare dispatch owns the wire slot.
    pub can_prepare: bool,
    /// An explicit cancellation may be dispatched for this provider:
    /// its preparation is in progress or was triggered from here.
    pub can_cancel: bool,
}

/// Which surface state the voice-setup dialog shows for one snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceSetupGate {
    /// No bridge, or the catalog fetch already failed typed-unavailable.
    Unavailable,
    /// No catalog snapshot has landed yet and none has failed.
    Loading,
    /// A catalog landed with an empty provider roster.
    Empty,
    /// Provider rows are available.
    Ready,
}

/// Resolve the dialog surface from bridge presence, the last catalog,
/// whether its fetch is pending, and whether the fetch failed.
pub fn voice_setup_gate(
    has_bridge: bool,
    catalog: Option<&SpeechCatalog>,
    catalog_pending: bool,
    catalog_failed: bool,
) -> VoiceSetupGate {
    if !has_bridge {
        return VoiceSetupGate::Unavailable;
    }
    match catalog {
        Some(catalog) if !catalog.providers.is_empty() => VoiceSetupGate::Ready,
        Some(_) => VoiceSetupGate::Empty,
        None if catalog_pending => VoiceSetupGate::Loading,
        None if catalog_failed => VoiceSetupGate::Unavailable,
        None => VoiceSetupGate::Loading,
    }
}

/// Derive the dialog rows from a catalog snapshot. `preparing_provider`
/// is the triggered prepare marker and `prepare_pending` whether a
/// `speech/prepare` request owns the wire slot.
pub fn voice_setup_rows(
    catalog: &SpeechCatalog,
    preparing_provider: Option<&str>,
    prepare_pending: bool,
) -> Vec<VoiceSetupRow> {
    catalog
        .providers
        .iter()
        .map(|provider| {
            let preparation = &provider.preparation;
            let triggered = preparing_provider == Some(provider.id.as_str());
            VoiceSetupRow {
                id: provider.id.clone(),
                name: provider.name.clone(),
                location: provider.location.clone(),
                languages: provider.languages.clone(),
                selected: provider.id == catalog.selection_provider_id,
                phase: preparation.phase.clone(),
                reason: preparation.reason.clone(),
                message: preparation.message.clone(),
                resource: preparation.resource.clone(),
                completed_bytes: preparation.completed_bytes,
                total_bytes: preparation.total_bytes,
                step: preparation.step.clone(),
                steps: preparation.steps.clone(),
                can_prepare: !prepare_pending
                    && !triggered
                    && matches!(
                        preparation.phase.as_str(),
                        "unprepared" | "cancelled" | "failed"
                    ),
                can_cancel: triggered
                    || preparation.is_in_progress()
                    || matches!(
                        preparation.phase.as_str(),
                        "checking" | "waking" | "downloading" | "loading"
                    ),
            }
        })
        .collect()
}

fn opt_text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn parse_preparation_step(value: &Value) -> SpeechPreparationStep {
    SpeechPreparationStep {
        kind: opt_text(value, "kind").unwrap_or_default(),
        status: opt_text(value, "status").unwrap_or_default(),
        started_at: value.get("startedAt").and_then(Value::as_u64),
    }
}

fn parse_preparation(value: &Value) -> SpeechPreparation {
    SpeechPreparation {
        phase: opt_text(value, "phase").unwrap_or_default(),
        reason: opt_text(value, "reason"),
        message: opt_text(value, "message"),
        resource: opt_text(value, "resource"),
        completed_bytes: value.get("completedBytes").and_then(Value::as_u64),
        total_bytes: value.get("totalBytes").and_then(Value::as_u64),
        started_at: value.get("startedAt").and_then(Value::as_u64),
        step: opt_text(value, "step"),
        steps: value
            .get("steps")
            .and_then(Value::as_array)
            .map(|steps| steps.iter().map(parse_preparation_step).collect())
            .unwrap_or_default(),
    }
}

fn parse_speech_provider(value: &Value) -> Option<SpeechProvider> {
    let id = value.get("id")?.as_str()?.to_string();
    let preparation = value.get("preparation")?;
    Some(SpeechProvider {
        id,
        name: opt_text(value, "name").unwrap_or_default(),
        location: opt_text(value, "location").unwrap_or_default(),
        languages: value
            .get("languages")
            .and_then(Value::as_array)
            .map(|langs| {
                langs
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        preparation: parse_preparation(preparation),
    })
}

/// Parse a `speech/catalog` result. Returns `None` when the roster or the
/// resolved-selection provider is missing (the two fields the mic trigger
/// reads); every other field defaults like the rest of the client parsers.
pub fn parse_speech_catalog(value: &Value) -> Option<SpeechCatalog> {
    let providers = value
        .get("providers")?
        .as_array()?
        .iter()
        .filter_map(parse_speech_provider)
        .collect();
    let selection = value.get("selection")?;
    Some(SpeechCatalog {
        providers,
        selection_mode: opt_text(selection, "mode").unwrap_or_default(),
        selection_provider_id: selection.get("providerId")?.as_str()?.to_string(),
        selection_language: opt_text(selection, "language").unwrap_or_default(),
        max_audio_bytes: value
            .get("maxAudioBytes")
            .and_then(Value::as_u64)
            .unwrap_or(0),
        max_duration_seconds: value
            .get("maxDurationSeconds")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
    })
}
