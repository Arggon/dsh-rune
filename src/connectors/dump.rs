use super::*;

/// Split a dump into entries, ending each one at the next entry or section comment.
pub(super) fn dump_entries(dump: &str) -> Vec<DumpEntry> {
    let mut entries: Vec<DumpEntry> = Vec::new();
    let mut current: Option<DumpEntry> = None;
    for line in dump.lines() {
        if line.starts_with('#') {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("- id:") {
            if let Some(entry) = current.take() {
                entries.push(entry);
            }
            if entries.len() >= MAX_ENTRIES {
                break;
            }
            current = Some(DumpEntry {
                id: scalar(rest),
                lines: Vec::new(),
            });
            continue;
        }
        if let Some(entry) = current.as_mut() {
            entry.lines.push(line.to_owned());
        }
    }
    if let Some(entry) = current.take() {
        entries.push(entry);
    }
    entries
}

/// Build the connector row for one dump entry, or `None` for any other plugin.
pub(super) fn connector_from(entry: &DumpEntry) -> Option<Connector> {
    let name = top_level_value(entry, "name")?;
    if !is_mcp_client(&name) {
        return None;
    }
    let server = field_value(entry, "serverName")?;
    if server.is_empty() {
        return None;
    }
    let transport = match field_value(entry, "transport").as_deref() {
        Some("stdio") => "stdio",
        Some("streamable-http") => "streamable-http",
        _ => "unknown",
    };
    let command = field_value(entry, "command").unwrap_or_default();
    let url = field_value(entry, "url").unwrap_or_default();
    Some(Connector {
        id: entry.id.clone(),
        server,
        transport: transport.to_owned(),
        detail: detail(&command, &args_of(entry), &url),
        enabled: enabled(entry),
    })
}

/// Whether a `name:` value mounts a managed MCP connector row or client.
pub(super) fn is_mcp_client(name: &str) -> bool {
    name == MCP_MANAGER_SERVER_PACKAGE
        || name == MCP_CLIENT_PACKAGE
        || name.starts_with(MCP_CLIENT_PREFIX)
        || (name.starts_with('@') && name.ends_with("/dsh-mcp-client"))
}

/// Read the first top-level (`  key:`) scalar of an entry body.
pub(super) fn top_level_value(entry: &DumpEntry, key: &str) -> Option<String> {
    for line in &entry.lines {
        if indent_of(line) != 2 {
            continue;
        }
        let Some(rest) = key_value(line.trim_start(), key) else {
            continue;
        };
        return Some(clean_value(rest.trim()));
    }
    None
}

/// Read the raw first top-level `disabled:` value, keeping `!!js` markers.
pub(super) fn top_level_raw<'a>(entry: &'a DumpEntry, key: &str) -> Option<&'a str> {
    for line in &entry.lines {
        if indent_of(line) != 2 {
            continue;
        }
        if let Some(rest) = key_value(line.trim_start(), key) {
            return Some(rest.trim());
        }
    }
    None
}

/// Interpret an entry's `disabled:` value; conditional expressions stay enabled.
pub(super) fn enabled(entry: &DumpEntry) -> bool {
    match top_level_raw(entry, "disabled") {
        Some(value) if !is_js(value) => scalar(value) != "true",
        _ => true,
    }
}

/// Read the first occurrence of a configuration scalar anywhere in the entry.
///
/// YAML serializers fold long scalars at spaces onto deeper-indented
/// continuation lines, so those lines are stitched back with single spaces.
/// A `!!js` expression ends the scan immediately: its text is never read.
pub(super) fn field_value(entry: &DumpEntry, key: &str) -> Option<String> {
    for (index, line) in entry.lines.iter().enumerate() {
        let indent = indent_of(line);
        let Some(rest) = key_value(line.trim_start(), key) else {
            continue;
        };
        let mut value = rest.trim().to_owned();
        if is_js(&value) {
            return Some("<env>".to_owned());
        }
        for next in &entry.lines[index + 1..] {
            let trimmed = next.trim();
            if trimmed.is_empty() {
                continue;
            }
            if indent_of(next) <= indent {
                break;
            }
            value.push(' ');
            value.push_str(trimmed);
        }
        return Some(clean_value(&value));
    }
    None
}

/// Read an entry's `args`, from an inline flow list or a block list.
pub(super) fn args_of(entry: &DumpEntry) -> Vec<String> {
    for (index, line) in entry.lines.iter().enumerate() {
        let indent = indent_of(line);
        let Some(rest) = key_value(line.trim_start(), "args") else {
            continue;
        };
        if !rest.trim().is_empty() {
            return inline_args(rest.trim());
        }
        let mut args = Vec::new();
        let mut item: Option<(usize, String)> = None;
        let mut item_indent: Option<usize> = None;
        for next in &entry.lines[index + 1..] {
            let next_indent = indent_of(next);
            let trimmed = next.trim_start();
            if trimmed.is_empty() {
                continue;
            }
            if next_indent < indent {
                break;
            }
            match item_indent {
                None => {
                    let Some(rest) = trimmed.strip_prefix("- ") else {
                        break;
                    };
                    item_indent = Some(next_indent);
                    item = Some((next_indent, rest.trim().to_owned()));
                }
                Some(expected) if next_indent == expected => {
                    let Some(rest) = trimmed.strip_prefix("- ") else {
                        break;
                    };
                    flush_arg(&mut args, &mut item);
                    item = Some((expected, rest.trim().to_owned()));
                }
                Some(_) => match item.as_mut() {
                    Some((item_indent, value)) if next_indent > *item_indent => {
                        if !value.is_empty() {
                            value.push(' ');
                        }
                        value.push_str(trimmed.trim());
                    }
                    _ => break,
                },
            }
        }
        flush_arg(&mut args, &mut item);
        return args;
    }
    Vec::new()
}

/// Push the pending block-list item once it is complete.
pub(super) fn flush_arg(args: &mut Vec<String>, item: &mut Option<(usize, String)>) {
    if let Some((_, value)) = item.take() {
        let value = clean_value(&value);
        if !value.is_empty() {
            args.push(value);
        }
    }
}

/// Parse an inline flow list such as `['-y', 'pkg']` or a single scalar.
pub(super) fn inline_args(raw: &str) -> Vec<String> {
    if is_js(raw) {
        return vec!["<env>".to_owned()];
    }
    let Some(inner) = raw
        .trim()
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    else {
        let value = clean_value(raw);
        return if value.is_empty() {
            Vec::new()
        } else {
            vec![value]
        };
    };
    split_flow(inner)
        .into_iter()
        .map(clean_value)
        .filter(|value| !value.is_empty())
        .collect()
}

/// Split a flow list body on commas that are outside quotes.
pub(super) fn split_flow(inner: &str) -> Vec<&str> {
    let mut items = Vec::new();
    let mut start = 0;
    let mut quote: Option<char> = None;
    for (index, character) in inner.char_indices() {
        match quote {
            Some(open) => {
                if character == open {
                    quote = None;
                }
            }
            None => match character {
                '\'' | '"' => quote = Some(character),
                ',' => {
                    items.push(&inner[start..index]);
                    start = index + 1;
                }
                _ => {}
            },
        }
    }
    items.push(&inner[start..]);
    items
}

/// Join the command and arguments, falling back to the URL, into a short detail.
pub(super) fn detail(command: &str, args: &[String], url: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !command.is_empty() {
        parts.push(collapse_whitespace(command));
    }
    for arg in args {
        let arg = collapse_whitespace(arg);
        if !arg.is_empty() {
            parts.push(arg);
        }
    }
    let text = if parts.is_empty() {
        collapse_whitespace(url)
    } else {
        parts.join(" ")
    };
    truncate_detail(text)
}

/// Collapse runs of whitespace to single spaces.
pub(super) fn collapse_whitespace(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cap a detail at [`MAX_DETAIL_CHARS`], marking the cut with an ellipsis.
pub(super) fn truncate_detail(value: String) -> String {
    if value.chars().count() <= MAX_DETAIL_CHARS {
        return value;
    }
    let mut truncated: String = value.chars().take(MAX_DETAIL_CHARS - 1).collect();
    truncated.push('…');
    truncated
}

/// Replace an unevaluated JavaScript expression with a placeholder; strip quotes otherwise.
pub(super) fn clean_value(raw: &str) -> String {
    let value = raw.trim();
    if is_js(value) {
        return "<env>".to_owned();
    }
    scalar(value)
}

/// Whether a scalar starts with the `!!js` or `!js` tag.
pub(super) fn is_js(value: &str) -> bool {
    value.trim().starts_with("!!js") || value.trim().starts_with("!js")
}

/// Strip one pair of surrounding YAML quotes from a scalar value.
pub(super) fn scalar(raw: &str) -> String {
    let value = raw.trim();
    for quote in ['\'', '"'] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|inner| inner.strip_suffix(quote))
        {
            return inner.to_owned();
        }
    }
    value.to_owned()
}

/// Match `key:` at the start of one trimmed line.
pub(super) fn key_value<'a>(trimmed: &'a str, key: &str) -> Option<&'a str> {
    trimmed.strip_prefix(key)?.strip_prefix(':')
}

/// Leading spaces of one line.
pub(super) fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Keep the last `limit` characters of a diagnostic.
pub(super) fn tail(value: &str, limit: usize) -> String {
    let count = value.chars().count();
    if count <= limit {
        return value.to_owned();
    }
    value.chars().skip(count - limit).collect()
}
