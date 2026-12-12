//! Duration label formatting for the transcript timeline (extracted from timeline.rs).

pub(super) fn duration(secs: f64) -> String {
    if secs < 60.0 {
        crate::t!("timeline.duration_s", secs = secs.round() as u64)
    } else {
        crate::t!(
            "timeline.duration_m_s",
            mins = (secs / 60.0) as u64,
            secs = (secs % 60.0).round() as u64
        )
    }
}
