//! Statistics: per-turn time, tokens, cache reads, and output speed.

use rune::{El, ScrollSpec, col, row, text};
use rune_theme_opencode::icons;

use crate::app::App;
use crate::theme::{FONT_CAPTION, FONT_CODE, FONT_UI_MED, RADIUS_MD, Theme};
use crate::trajectory::Statistics;
use crate::ui::trajectory::{compact, ms_label};

/// Scrollable statistics body.
pub fn view(app: &App, t: &Theme) -> El {
    let stats = app.session.trajectory.statistics();
    if stats.turns.is_empty() {
        return crate::ui::panel::empty(
            t,
            &icons::UNIFIED,
            "No statistics yet",
            "Wall time, model tokens, cache hits, and output speed are measured per turn and appear here.",
            Vec::new(),
        );
    }
    let mut body = col().w_full().max_w(900.0).self_center().padding(24.0).gap(14.0);
    body = body.child(summary(t, &stats));
    body = body.child(table(t, &stats, app.inspector_open));
    col()
        .key("statistics-body")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(body)
}

fn summary(t: &Theme, stats: &Statistics) -> El {
    let speed = output_speed(stats.output, stats.wall_ms, stats.tool_ms);
    row()
        .w_full()
        .gap(8.0)
        .child(metric(t, "Turns", &stats.turns.len().to_string()))
        .child(metric(t, "Steps", &stats.steps.to_string()))
        .child(metric(t, "Tools", &stats.tools.to_string()))
        .child(metric(t, "Tokens", &compact(stats.input + stats.output)))
        .child(metric(
            t,
            "Cache",
            &cache_ratio(stats.input, stats.cache_read),
        ))
        .child(metric(t, "Wall", &ms_label(stats.wall_ms)))
        .child(metric(t, "Speed", &format!("{speed} tok/s")))
}

fn metric(t: &Theme, label: &str, value: &str) -> El {
    col()
        .grow(1.0)
        .gap(2.0)
        .padding(10.0)
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .fill(t.raised)
        .child(text(label.to_string()).font(FONT_CAPTION).color(t.text_faint))
        .child(
            text(value.to_string())
                .font(FONT_UI_MED)
                .color(t.text)
                .single_line()
                .truncate(),
        )
}

fn table(t: &Theme, stats: &Statistics, narrow: bool) -> El {
    let mut rows = col().w_full().gap(1.0);
    let mut header = row().w_full().px(8.0).pb(4.0);
    header = header
        .child(cell(t, "Turn", 48.0))
        .child(cell(t, "Steps", 48.0))
        .child(cell(t, "Tools", 48.0))
        .child(cell(t, "Input", 72.0))
        .child(cell(t, "Output", 72.0));
    if !narrow {
        header = header.child(cell(t, "Cache read", 84.0));
    }
    header = header.child(cell(t, "Wall", 72.0));
    if !narrow {
        header = header.child(cell(t, "Tool time", 76.0));
    }
    rows = rows.child(header.child(cell(t, "Speed", 84.0)));
    for turn in &stats.turns {
        let speed = output_speed(turn.output, turn.wall_ms, turn.tool_ms);
        let mut row_el = row()
            .key(format!("stats-turn-{}", turn.turn))
            .w_full()
            .px(8.0)
            .py(7.0)
            .radius(4.0)
            .hover(t.hover)
            .child(value_cell(t, &format!("Turn {}", turn.turn), 48.0, true))
            .child(value_cell(t, &turn.steps.to_string(), 48.0, false))
            .child(value_cell(t, &turn.tools.to_string(), 48.0, false))
            .child(value_cell(t, &compact(turn.input), 72.0, false))
            .child(value_cell(t, &compact(turn.output), 72.0, false));
        if !narrow {
            row_el = row_el.child(value_cell(t, &compact(turn.cache_read), 84.0, false));
        }
        row_el = row_el.child(value_cell(t, &ms_label(turn.wall_ms), 72.0, false));
        if !narrow {
            row_el = row_el.child(value_cell(t, &ms_label(turn.tool_ms), 76.0, false));
        }
        rows = rows.child(
            row_el.child(value_cell(t, &format!("{speed} tok/s"), 84.0, false)),
        );
    }
    col()
        .w_full()
        .radius(RADIUS_MD)
        .border(1.0, t.hairline_weak)
        .padding(8.0)
        .child(rows)
}

fn cell(t: &Theme, label: &str, width: f32) -> El {
    text(label.to_string())
        .font(FONT_CAPTION)
        .color(t.text_faint)
        .w(width)
}

fn value_cell(t: &Theme, value: &str, width: f32, strong: bool) -> El {
    text(value.to_string())
        .font(if strong { FONT_UI_MED } else { FONT_CODE })
        .color(if strong { t.text } else { t.text_secondary })
        .w(width)
        .single_line()
        .truncate()
}

fn output_speed(output: u64, wall_ms: u64, tool_ms: u64) -> u64 {
    let model_ms = wall_ms.saturating_sub(tool_ms);
    if model_ms == 0 || output == 0 {
        return 0;
    }
    (output as f64 / (model_ms as f64 / 1_000.0)).round() as u64
}

fn cache_ratio(input: u64, cache_read: u64) -> String {
    let total = input + cache_read;
    if total == 0 {
        return "—".to_string();
    }
    format!("{:.1}%", cache_read as f64 / total as f64 * 100.0)
}
