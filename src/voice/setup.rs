use super::*;

#[derive(Clone, Debug, PartialEq)]
pub struct MicDeviceRow {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub selected: bool,
}

pub fn mic_device_rows(
    devices: &[rune_media::AudioInputDevice],
    stored_id: Option<&str>,
) -> Vec<MicDeviceRow> {
    let mut seen = std::collections::HashSet::new();
    let mut rows: Vec<MicDeviceRow> = devices
        .iter()
        .filter(|device| !device.id.is_empty() && seen.insert(device.id.clone()))
        .map(|device| MicDeviceRow {
            id: device.id.clone(),
            name: device.name.clone(),
            is_default: device.is_default,
            selected: false,
        })
        .collect();
    let mut seen_default = false;
    for row in &mut rows {
        if row.is_default {
            if seen_default {
                row.is_default = false;
            } else {
                seen_default = true;
            }
        }
    }
    let stored = stored_id.filter(|id| !id.is_empty());
    let selected_index = stored
        .and_then(|id| rows.iter().position(|row| row.id == id))
        .unwrap_or(usize::MAX);
    rows.insert(
        0,
        MicDeviceRow {
            id: String::new(),
            name: String::new(),
            is_default: true,
            selected: false,
        },
    );
    if selected_index == usize::MAX {
        rows[0].selected = true;
    } else {
        rows[selected_index + 1].selected = true;
    }
    rows
}

pub fn effective_mic_device_id(rows: &[MicDeviceRow]) -> Option<String> {
    rows.iter()
        .find(|row| row.selected)
        .and_then(|row| (!row.id.is_empty()).then(|| row.id.clone()))
}

pub fn level_bars(amplitude: f32) -> usize {
    let decibels = 20.0 * amplitude.max(1e-5).log10();
    let fraction = ((decibels + 60.0) / 60.0).clamp(0.0, 1.0);
    (fraction * 8.0).ceil() as usize
}

pub struct VoiceSetupRow {
    pub id: String,
    pub name: String,
    pub languages: Vec<String>,
    pub selected: bool,
    pub phase: String,
    pub reason: Option<String>,
    pub message: Option<String>,
    pub resource: Option<String>,
    pub completed_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub step: Option<String>,
    pub steps: Vec<SpeechPreparationStep>,
    pub can_prepare: bool,
    pub can_cancel: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceSetupGate {
    Unavailable,
    Loading,
    Empty,
    Ready,
}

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
