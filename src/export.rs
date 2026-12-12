//! Markdown export for one in-memory session transcript.

use std::path::{Path, PathBuf};

use crate::model::{Item, Session, Turn};

/// Render one session as a printable Markdown transcript.
pub fn markdown(session: &Session) -> String {
    let title = if session.title.trim().is_empty() {
        "Untitled session"
    } else {
        session.title.trim()
    };
    let mut out = format!("# {title}\n\n");
    out.push_str(&format!("- Session: `{}`\n", session.id));
    out.push_str(&format!("- Workspace: `{}`\n\n", session.workspace));
    for turn in &session.turns {
        render_turn(turn, &mut out);
    }
    out
}

fn render_turn(turn: &Turn, out: &mut String) {
    out.push_str(&format!("## Turn {}\n\n", turn.index));
    for item in &turn.items {
        match item {
            Item::User { text, .. } => {
                out.push_str(&format!("### User\n\n{}\n\n", text.trim()));
            }
            Item::Assistant {
                text, reasoning, ..
            } => {
                if let Some(reasoning) = reasoning
                    && !reasoning.trim().is_empty()
                {
                    out.push_str("<details><summary>Reasoning</summary>\n\n");
                    out.push_str(reasoning.trim());
                    out.push_str("\n\n</details>\n\n");
                }
                if !text.trim().is_empty() {
                    out.push_str(&format!("### Assistant\n\n{}\n\n", text.trim()));
                }
            }
            Item::Tool {
                name,
                status,
                arguments,
                result,
                error,
                ..
            } => {
                let label = match status {
                    crate::model::ToolStatus::Running => "running",
                    crate::model::ToolStatus::Ok => "ok",
                    crate::model::ToolStatus::Error => "error",
                };
                out.push_str(&format!("#### Tool `{name}` ({label})\n\n"));
                if !arguments.trim().is_empty() && arguments.trim() != "{}" {
                    out.push_str("```json\n");
                    out.push_str(arguments.trim());
                    out.push_str("\n```\n\n");
                }
                if let Some(result) = result {
                    out.push_str("```\n");
                    out.push_str(result.trim());
                    out.push_str("\n```\n\n");
                }
                if let Some(error) = error {
                    out.push_str(&format!("**Error:** {error}\n\n"));
                }
            }
            Item::WorkflowRun { run } => {
                out.push_str(&format!(
                    "#### Workflow `{}` ({})\n\n",
                    run.name,
                    run.status.label()
                ));
                for member in &run.members {
                    let phase = member.phase.as_deref().unwrap_or("-");
                    out.push_str(&format!(
                        "- {} · {} · {} · {}\n",
                        member.label,
                        phase,
                        member.child_id,
                        member.status.label()
                    ));
                }
                out.push('\n');
            }
            Item::Compaction {
                status,
                summary,
                shadowed_messages,
                shadowed_tokens,
                ..
            } => {
                out.push_str(&format!("#### Compaction ({status})\n\n"));
                out.push_str(&format!(
                    "{shadowed_messages} messages · {shadowed_tokens} tokens shadowed\n\n"
                ));
                if let Some(summary) = summary {
                    out.push_str(summary.trim());
                    out.push_str("\n\n");
                }
            }
            Item::Notice { text, .. } | Item::Attempt { text } => {
                out.push_str(&format!("> {}\n\n", text.trim()));
            }
        }
    }
}

/// Write a session export below `$DSH_HOME/rune/exports`.
pub fn write(session: &Session) -> Result<PathBuf, String> {
    let home = crate::history::home().ok_or("DSH_HOME is not configured")?;
    write_in(&home.join("rune").join("exports"), session)
}

/// Copy one persisted session log into the export directory.
pub fn archive(session_id: &str) -> Result<PathBuf, String> {
    let home = crate::history::home().ok_or("DSH_HOME is not configured")?;
    let summary = crate::history::scan(&home)
        .into_iter()
        .find(|summary| summary.id == session_id)
        .ok_or("This session has not been persisted yet")?;
    copy_archive(
        &summary.path,
        &home.join("rune").join("exports"),
        session_id,
    )
}

fn copy_archive(source: &Path, directory: &Path, session_id: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let path = directory.join(format!("{session_id}.jsonl.zstd"));
    std::fs::copy(source, &path).map_err(|error| error.to_string())?;
    Ok(path)
}

fn write_in(directory: &Path, session: &Session) -> Result<PathBuf, String> {
    std::fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let name = if session.id.is_empty() {
        "session.md".to_string()
    } else {
        format!("{}.md", session.id)
    };
    let path = directory.join(name);
    std::fs::write(&path, markdown(session)).map_err(|error| error.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Item, Session, ToolStatus, Turn};

    #[test]
    fn renders_users_assistants_and_tools() {
        let mut session = Session {
            id: "session-1".into(),
            title: "Fix the stream".into(),
            workspace: "/work/lumen".into(),
            ..Session::default()
        };
        session.turns.push(Turn {
            index: 1,
            end_seq: None,
            prompt: None,
            items: vec![
                Item::User {
                    id: "u".into(),
                    text: "Please fix it".into(),
                },
                Item::Assistant {
                    id: "a".into(),
                    text: "Done".into(),
                    reasoning: Some("Checked the retry path.".into()),
                    interrupted: false,
                    at_ms: 1,
                },
                Item::Tool {
                    call_id: "c".into(),
                    name: "shell".into(),
                    arguments: "{\"command\":\"ls\"}".into(),
                    status: ToolStatus::Ok,
                    result: Some("file.rs".into()),
                    error: None,
                    started_ms: None,
                    finished_ms: None,
                    sub_calls: Vec::new(),
                },
            ],
            ..Turn::default()
        });
        let text = markdown(&session);
        assert!(text.starts_with("# Fix the stream"));
        assert!(text.contains("Please fix it"));
        assert!(text.contains("### Assistant"));
        assert!(text.contains("Checked the retry path."));
        assert!(text.contains("#### Tool `shell`"));
        assert!(text.contains("file.rs"));
    }

    #[test]
    fn writes_one_file_per_session() {
        let dir = std::env::temp_dir().join(format!("dsh-rune-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let session = Session {
            id: "abc".into(),
            ..Session::default()
        };
        let path = write_in(&dir, &session).unwrap();
        assert_eq!(path.file_name().unwrap(), "abc.md");
        assert!(
            std::fs::read_to_string(&path)
                .unwrap()
                .contains("Session: `abc`")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copies_the_persisted_archive() {
        let dir = std::env::temp_dir().join(format!("dsh-rune-archive-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("session.v4.jsonl.zstd");
        std::fs::write(&source, b"frames").unwrap();
        let copy = copy_archive(&source, &dir.join("exports"), "abc").unwrap();
        assert_eq!(copy.file_name().unwrap(), "abc.jsonl.zstd");
        assert_eq!(std::fs::read(&copy).unwrap(), b"frames");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
