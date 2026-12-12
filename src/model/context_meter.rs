//! Context occupancy parsed from the Host token-meter projection.

use serde_json::Value;

/// Provider-reported context pressure for one Session, as the Host
/// token-meter projection reports it. Every field stays absent until its
/// source is recorded; the meter renders nothing until both a used figure
/// and a window exist (the Web contextOccupancy rule).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextPressure {
    /// Provider-reported prompt size of the most recent request.
    pub pressure_tokens: Option<u64>,
    /// Next-request estimate repricing surface movement since the sample.
    pub projected_tokens: Option<u64>,
    /// Newest recorded route context-window capacity.
    pub context_window: Option<u64>,
}

impl ContextPressure {
    /// Parse one session/context-pressure result value.
    pub fn parse(value: &Value) -> Option<Self> {
        if !value.is_object() {
            return None;
        }
        let field = |key: &str| value.get(key).and_then(Value::as_u64);
        Some(Self {
            pressure_tokens: field("pressureTokens"),
            projected_tokens: field("projectedTokens"),
            context_window: field("contextWindow"),
        })
    }

    /// Occupancy as (percent, used tokens, window), or None until both a
    /// used figure (projected preferred, mirroring Web) and a window exist.
    pub fn occupancy(&self) -> Option<(u64, u64, u64)> {
        let used = self.projected_tokens.or(self.pressure_tokens)?;
        let window = self.context_window.filter(|window| *window > 0)?;
        let percent = ((used as f64 / window as f64) * 100.0).round().min(100.0) as u64;
        Some((percent, used, window))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_full_projection() {
        let parsed = ContextPressure::parse(&json!({
            "pressureTokens": 32_000, "projectedTokens": 35_000, "contextWindow": 128_000,
        }));
        assert_eq!(
            parsed,
            Some(ContextPressure {
                pressure_tokens: Some(32_000),
                projected_tokens: Some(35_000),
                context_window: Some(128_000),
            })
        );
    }

    #[test]
    fn parse_empty_and_malformed() {
        assert_eq!(
            ContextPressure::parse(&json!({})),
            Some(ContextPressure::default())
        );
        assert_eq!(ContextPressure::parse(&json!([1, 2])), None);
        assert_eq!(ContextPressure::parse(&json!(null)), None);
    }

    #[test]
    fn occupancy_prefers_projected_and_requires_window() {
        let pressure = ContextPressure {
            pressure_tokens: Some(32_000),
            projected_tokens: Some(35_000),
            context_window: Some(128_000),
        };
        assert_eq!(pressure.occupancy(), Some((27, 35_000, 128_000)));
        let no_window = ContextPressure {
            context_window: None,
            ..pressure
        };
        assert_eq!(no_window.occupancy(), None);
        let no_used = ContextPressure {
            projected_tokens: None,
            pressure_tokens: None,
            ..pressure
        };
        assert_eq!(no_used.occupancy(), None);
    }

    #[test]
    fn occupancy_falls_back_to_pressure_and_clamps() {
        let pressure = ContextPressure {
            pressure_tokens: Some(200_000),
            projected_tokens: None,
            context_window: Some(128_000),
        };
        assert_eq!(pressure.occupancy(), Some((100, 200_000, 128_000)));
    }
}
