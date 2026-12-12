//! YAML line/range helpers for provider route splicing (extracted from provider.rs).

use super::super::entries::{append_entry, json_string, scalar_value, yaml_scalar};
use super::{PI_AI_ENTRY_ID, ProviderSpec};

pub fn provider_lines(spec: &ProviderSpec) -> Vec<String> {
    let mut lines = vec![format!("      {}:", yaml_scalar(spec.provider.trim()))];
    let display = spec.display_name.trim();
    if !display.is_empty() {
        lines.push(format!("        displayName: {}", json_string(display)));
    }
    if let Some(api) = spec
        .api
        .as_deref()
        .map(str::trim)
        .filter(|api| !api.is_empty())
    {
        lines.push(format!("        api: {}", json_string(api)));
    }
    if let Some(url) = spec
        .base_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    {
        lines.push(format!("        baseURL: {}", json_string(url)));
    }
    let key = spec.api_key_env.trim();
    if !key.is_empty() {
        lines.push(format!("        apiKeyEnv: {}", json_string(key)));
    }
    lines.push("        models:".to_string());
    let route_api_named = spec
        .api
        .as_deref()
        .map(str::trim)
        .is_some_and(|api| !api.is_empty());
    for model in &spec.models {
        let model = model.trim();
        lines.push(format!("          - id: {}", json_string(model)));
        if !route_api_named
            && crate::provider_templates::catalog_model_api(spec.provider.trim(), model).is_none()
            && let Some((api, base_url)) =
                crate::provider_templates::live_model_route(spec.provider.trim(), model)
        {
            lines.push(format!("            api: {}", json_string(api)));
            lines.push(format!("            baseURL: {}", json_string(base_url)));
        }
    }
    lines
}

/// Leading-space count of one line.
pub fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// The scalar on one `- id:` entry line with at most two leading spaces.
fn entry_id_of(line: &str) -> Option<String> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 2 {
        return None;
    }
    let rest = trimmed.strip_prefix("- id:")?.strip_prefix(' ')?;
    scalar_value(rest)
}

/// Line range `[start, end)` of the `llm-pi-ai` entry block.
pub fn pi_ai_range(lines: &[&str]) -> Option<(usize, usize)> {
    let start = lines
        .iter()
        .position(|line| entry_id_of(line).as_deref() == Some(PI_AI_ENTRY_ID))?;
    let mut end = start + 1;
    while end < lines.len() && !lines[end].starts_with("- ") {
        end += 1;
    }
    Some((start, end))
}

/// The `providers:` line index inside the pi-ai block, and whether it is
/// the inline empty dict `providers: {}`.
pub fn providers_line(lines: &[&str], range: (usize, usize)) -> Option<(usize, bool)> {
    (range.0..range.1).find_map(|index| {
        let line = lines[index];
        if indent_of(line) != 4 {
            return None;
        }
        let trimmed = line.trim_start();
        let rest = trimmed.strip_prefix("providers:")?;
        Some((index, rest.trim().starts_with('{')))
    })
}

/// End of the providers mapping: the first line at or below mapping
/// indentation after the `providers:` line, or the entry block end.
pub fn providers_end(lines: &[&str], range: (usize, usize), at: usize) -> usize {
    let mut end = at + 1;
    while end < range.1 {
        let line = lines[end];
        if !line.trim().is_empty() && indent_of(line) <= 4 {
            break;
        }
        end += 1;
    }
    end
}

/// The route key named by one dict line at route indentation.
pub fn route_key_of(line: &str) -> Option<String> {
    if indent_of(line) != 6 {
        return None;
    }
    let trimmed = line.trim();
    let key = trimmed.strip_suffix(':')?;
    if key.contains(':') && !key.starts_with('"') && !key.starts_with('\'') {
        return None;
    }
    scalar_value(key)
}

/// Line range `[start, end)` of one route block inside the providers dict.
pub fn route_range(
    lines: &[&str],
    range: (usize, usize),
    provider: &str,
) -> Option<(usize, usize)> {
    let (at, _) = providers_line(lines, range)?;
    let end_of_dict = providers_end(lines, range, at);
    let start = (at + 1..end_of_dict)
        .find(|index| route_key_of(lines[*index]).as_deref() == Some(provider))?;
    let mut end = start + 1;
    while end < end_of_dict {
        let line = lines[end];
        if !line.trim().is_empty() && indent_of(line) <= 6 {
            break;
        }
        end += 1;
    }
    Some((start, end))
}

/// Whether the patch carries a `providers` route for `provider`.
pub fn provider_present(text: &str, provider: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    pi_ai_range(&lines).is_some_and(|range| route_range(&lines, range, provider).is_some())
}

/// Splice `replacement` over `range`, preserving outside lines exactly.
pub fn splice(text: &str, range: (usize, usize), replacement: &[String]) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = String::new();
    for line in &lines[..range.0] {
        out.push_str(line);
        out.push('\n');
    }
    for line in replacement {
        out.push_str(line);
        out.push('\n');
    }
    for line in &lines[range.1..] {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Insert `block` lines into the patch, creating the `llm-pi-ai` override
/// entry, its `config:`, or its `providers:` mapping when absent.
pub fn insert_route(text: &str, block: Vec<String>) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let Some(range) = pi_ai_range(&lines) else {
        let mut entry = vec![
            format!("- id: {}", yaml_scalar(PI_AI_ENTRY_ID)),
            "  config:".to_string(),
            "    providers:".to_string(),
        ];
        entry.extend(block);
        return append_entry(text, &entry.join("\n"));
    };
    if let Some((at, inline)) = providers_line(&lines, range) {
        if inline {
            let mut replacement = vec!["    providers:".to_string()];
            replacement.extend(block);
            return splice(text, (at, at + 1), &replacement);
        }
        let end = providers_end(&lines, range, at);
        return splice(text, (end, end), &block);
    }
    let has_config = (range.0..range.1)
        .any(|index| indent_of(lines[index]) == 2 && lines[index].trim() == "config:");
    if has_config {
        let mut insertion = vec!["    providers:".to_string()];
        insertion.extend(block);
        return splice(text, (range.1, range.1), &insertion);
    }
    let mut insertion = vec!["  config:".to_string(), "    providers:".to_string()];
    insertion.extend(block);
    splice(text, (range.1, range.1), &insertion)
}

/// The route protocol written in the patch block for `provider`,
/// when the block carries one. Reads the block without validating
/// the whole spec, so replacing a hand-written block stays possible.
pub fn route_api_of(text: &str, provider: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let range = pi_ai_range(&lines)?;
    let route = route_range(&lines, range, provider)?;
    lines[route.0..route.1].iter().find_map(|line| {
        if indent_of(line) != 8 {
            return None;
        }
        line.trim_start()
            .strip_prefix("api:")
            .and_then(scalar_value)
            .filter(|value| !value.is_empty())
    })
}
