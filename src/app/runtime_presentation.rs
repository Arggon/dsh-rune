//! Dot color and label for one runtime and session state.

use crate::model::RunStatus;
use crate::theme::Theme;

use super::types::RuntimePhase;

/// Dot color and label for one runtime and session state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimePresentation {
    /// Dot color token, or `None` when no dot is drawn.
    ///
    /// `None` occurs only for a phase-less idle session row; every
    /// presentation built with a phase carries a dot.
    pub dot: Option<rune::Color>,
    pub label: &'static str,
}

/// Map a runtime phase and session status to their shared dot and label.
///
/// `phase` is `None` for per-session rows, which carry a status but no
/// global runtime phase.
pub fn runtime_presentation(
    phase: Option<&RuntimePhase>,
    status: RunStatus,
    t: &Theme,
) -> RuntimePresentation {
    if matches!(phase, Some(RuntimePhase::Failed { .. })) || status == RunStatus::Failed {
        RuntimePresentation {
            dot: Some(t.danger),
            label: crate::t!("app.runtime.offline"),
        }
    } else if status == RunStatus::Running {
        RuntimePresentation {
            dot: Some(t.accent),
            label: crate::t!("app.runtime.working"),
        }
    } else if matches!(phase, Some(RuntimePhase::Starting)) || status == RunStatus::Starting {
        RuntimePresentation {
            dot: Some(t.warning),
            label: crate::t!("app.runtime.starting"),
        }
    } else if matches!(phase, Some(RuntimePhase::Idle)) {
        RuntimePresentation {
            dot: Some(t.success),
            label: crate::t!("app.runtime.preview"),
        }
    } else if matches!(phase, Some(RuntimePhase::Ready)) {
        RuntimePresentation {
            dot: Some(t.success),
            label: crate::t!("app.runtime.ready"),
        }
    } else {
        RuntimePresentation {
            dot: None,
            label: crate::t!("app.runtime.ready"),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::RuntimePresentation;
    use super::runtime_presentation;
    use crate::app::types::RuntimePhase;
    use crate::model::RunStatus;
    use crate::theme::Theme;

    #[test]
    fn failed_phase_or_status_is_offline() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let t = Theme::new(true);
        let failed = RuntimePhase::Failed {
            message: "boom".into(),
        };
        assert_eq!(
            runtime_presentation(Some(&failed), RunStatus::Running, &t),
            RuntimePresentation {
                dot: Some(t.danger),
                label: crate::t!("app.runtime.offline"),
            }
        );
        assert_eq!(
            runtime_presentation(Some(&RuntimePhase::Ready), RunStatus::Failed, &t).label,
            "Offline"
        );
        assert_eq!(
            runtime_presentation(None, RunStatus::Failed, &t).dot,
            Some(t.danger)
        );
    }

    #[test]
    fn running_status_is_working() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let t = Theme::new(true);
        for phase in [
            RuntimePhase::Ready,
            RuntimePhase::Starting,
            RuntimePhase::Idle,
        ] {
            assert_eq!(
                runtime_presentation(Some(&phase), RunStatus::Running, &t),
                RuntimePresentation {
                    dot: Some(t.accent),
                    label: crate::t!("app.runtime.working"),
                }
            );
        }
        assert_eq!(
            runtime_presentation(None, RunStatus::Running, &t).dot,
            Some(t.accent)
        );
    }

    #[test]
    fn starting_phase_or_status_is_starting() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let t = Theme::new(true);
        assert_eq!(
            runtime_presentation(Some(&RuntimePhase::Starting), RunStatus::Idle, &t),
            RuntimePresentation {
                dot: Some(t.warning),
                label: crate::t!("app.runtime.starting"),
            }
        );
        assert_eq!(
            runtime_presentation(None, RunStatus::Starting, &t).label,
            "Starting"
        );
    }

    #[test]
    fn idle_and_ready_phases_are_preview_and_ready() {
        let _guard = crate::i18n::TEST_LOCK.lock().expect("locale test lock");
        crate::i18n::set_locale("en");
        let t = Theme::new(true);
        assert_eq!(
            runtime_presentation(Some(&RuntimePhase::Idle), RunStatus::Idle, &t),
            RuntimePresentation {
                dot: Some(t.success),
                label: crate::t!("app.runtime.preview"),
            }
        );
        assert_eq!(
            runtime_presentation(Some(&RuntimePhase::Ready), RunStatus::Idle, &t),
            RuntimePresentation {
                dot: Some(t.success),
                label: crate::t!("app.runtime.ready"),
            }
        );
        crate::i18n::set_locale("");
    }

    #[test]
    fn phaseless_idle_session_row_has_no_dot() {
        let t = Theme::new(true);
        let presentation = runtime_presentation(None, RunStatus::Idle, &t);
        assert_eq!(presentation.dot, None);
    }
}
