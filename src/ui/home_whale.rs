use std::sync::OnceLock;

use rune::{Color, El, LiveRev, Shape, canvas_with_live};

const ATLAS_WIDTH: u32 = 192;
const ATLAS_HEIGHT: u32 = 108;
const ATLAS_COLUMNS: u32 = 12;
const ATLAS_FRAMES: usize = 137;
const ATLAS_PIXELS_WIDTH: u32 = ATLAS_WIDTH * ATLAS_COLUMNS;
const ATLAS_PIXELS_HEIGHT: u32 = ATLAS_HEIGHT * ((ATLAS_FRAMES as u32).div_ceil(ATLAS_COLUMNS));

const ACTIVE_OPACITY: f32 = 0.65;
const FONT_SIZE: f32 = 7.0;
const FRAME_RATE: f64 = 24.0;
const RIPPLE_DURATION_SECS: f64 = 5.7;

const PHRASES: [&str; 16] = [
    "// Everything is a plugin",
    "ctx.plugin(Agent)",
    "await agent.run()",
    "ctx.on(\"turn/end\", next)",
    "const tools = ctx.tools",
    "await session.append(event)",
    "return next()",
    "ctx.effect(() => dispose)",
    "const { skills } = ctx",
    "yield tool.result",
    "type Context = Harness",
    "MCP.connect()",
    "useSession()",
    "const workspace = cwd",
    "await runtime.start()",
    "// Creator Mode",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fill {
    Pixels,
    Code,
}

#[derive(Clone, Copy)]
struct Playback {
    started_at: f64,
    fill: Fill,
    frame: usize,
    progress: f64,
}

#[derive(Clone)]
struct LetteringWord {
    x: f32,
    y: f32,
    width: f32,
    alpha: f32,
}

struct WhaleState {
    rev: LiveRev,
    atlas: Option<std::sync::Arc<[u8]>>,
    failed: bool,
    next_fill: Fill,
    current: Option<Playback>,
    ink: Color,
    reduced_motion: bool,
    mounted: bool,
}

fn lock_state() -> &'static std::sync::Mutex<WhaleState> {
    static STATE: OnceLock<std::sync::Mutex<WhaleState>> = OnceLock::new();
    STATE.get_or_init(|| {
        std::sync::Mutex::new(WhaleState {
            rev: LiveRev::new(),
            atlas: None,
            failed: false,
            next_fill: Fill::Code,
            current: None,
            ink: Color::WHITE,
            reduced_motion: false,
            mounted: false,
        })
    })
}

fn lock() -> std::sync::MutexGuard<'static, WhaleState> {
    lock_state()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn frame_index(progress: f64) -> Option<usize> {
    if !(0.0..1.0).contains(&progress) {
        return None;
    }
    Some((progress * ATLAS_FRAMES as f64).floor() as usize)
}

fn fade(progress: f64) -> f32 {
    (1.0_f64.min(progress * 15.0).min((1.0 - progress) * 10.0)) as f32
}

fn scene_width(container_w: f32, container_h: f32) -> f32 {
    (container_w * 0.94)
        .max(720.0)
        .min(container_h * 1.6)
        .min(1120.0)
        * 1.12
}

fn layout(container_w: f32, container_h: f32) -> (f32, f32, f32) {
    let width = scene_width(container_w, container_h);
    let height = width * ATLAS_HEIGHT as f32 / ATLAS_WIDTH as f32;
    (
        (container_w - width) / 2.0,
        container_h * 0.43 - height / 2.0,
        width,
    )
}

fn validate_atlas(width: u32, height: u32) -> bool {
    width == ATLAS_PIXELS_WIDTH && height == ATLAS_PIXELS_HEIGHT
}

fn decode_atlas() -> Option<std::sync::Arc<[u8]>> {
    let image = image::load_from_memory_with_format(
        crate::brand::BREACH_ATLAS_WEBP,
        image::ImageFormat::WebP,
    )
    .ok()?;
    if !validate_atlas(image.width(), image.height()) {
        return None;
    }
    Some(std::sync::Arc::from(image.to_rgba8().into_raw().as_slice()))
}

struct Lcg(u32);

impl Lcg {
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        self.0
    }

    fn next_f32(&mut self) -> f32 {
        self.next_u32() as f32 / 4294967296.0
    }
}

fn build_lettering(scene_w: f32) -> Vec<LetteringWord> {
    let scene_h = scene_w * ATLAS_HEIGHT as f32 / ATLAS_WIDTH as f32;
    let mut rng = Lcg(0x9e37_79b9);
    let mut words = Vec::new();
    let mut y = FONT_SIZE;
    while y < scene_h {
        let mut x = -rng.next_f32() * FONT_SIZE * 10.0;
        while x < scene_w {
            let text = PHRASES[(rng.next_f32() * PHRASES.len() as f32).floor() as usize];
            let width = text.chars().count() as f32 * FONT_SIZE * 0.6;
            let alpha = 0.65 + rng.next_f32() * 0.35;
            words.push(LetteringWord { x, y, width, alpha });
            x += width + FONT_SIZE * (0.35 + rng.next_f32() * 0.65);
        }
        y += FONT_SIZE * 1.2;
    }
    words
}

fn cell_channel(atlas: &[u8], frame: usize, x: u32, y: u32, channel: usize) -> u8 {
    if x >= ATLAS_WIDTH || y >= ATLAS_HEIGHT || frame >= ATLAS_FRAMES {
        return 0;
    }
    let offset_x = (frame as u32 % ATLAS_COLUMNS) * ATLAS_WIDTH;
    let offset_y = (frame as u32 / ATLAS_COLUMNS) * ATLAS_HEIGHT;
    let idx = ((offset_y + y) * ATLAS_PIXELS_WIDTH + offset_x + x) as usize * 4 + channel;
    atlas.get(idx).copied().unwrap_or(0)
}

fn can_play(playing: bool, reduced_motion: bool, atlas_ready: bool) -> bool {
    !playing && !reduced_motion && atlas_ready
}

struct PaintCtx<'a> {
    atlas: &'a [u8],
    frame: usize,
    left: f32,
    top: f32,
    scene_w: f32,
    ink: Color,
    progress: f64,
}

fn paint_pixels(shape: Shape, ctx: &PaintCtx<'_>) -> Shape {
    let PaintCtx {
        atlas,
        frame,
        left,
        top,
        scene_w,
        ink,
        progress,
    } = *ctx;
    let cell = scene_w / ATLAS_WIDTH as f32;
    let envelope = fade(progress);
    let mut shape = shape;
    for y in 0..ATLAS_HEIGHT {
        for x in 0..ATLAS_WIDTH {
            let green = cell_channel(atlas, frame, x, y, 1);
            let alpha = green as f32 / 255.0;
            if alpha < 0.015 {
                continue;
            }
            let radius = cell_channel(atlas, frame, x, y, 0) as f32 / 255.0 * cell;
            if radius <= 0.0 {
                continue;
            }
            let cx = left + (x as f32 + 0.5) * cell;
            let cy = top + (y as f32 + 0.5) * cell;
            let color = ink.alpha((alpha * ACTIVE_OPACITY * envelope * 0.8).clamp(0.0, 1.0));
            shape = shape.rounded_rect(
                [cx - radius, cy - radius, radius * 2.0, radius * 2.0],
                radius,
                color,
            );
        }
    }
    shape
}

fn paint_code(shape: Shape, ctx: &PaintCtx<'_>, lettering: &[LetteringWord]) -> Shape {
    let PaintCtx {
        atlas,
        frame,
        left,
        top,
        scene_w,
        ink,
        progress,
    } = *ctx;
    let cell = scene_w / ATLAS_WIDTH as f32;
    let level = (1.0_f32.min(ACTIVE_OPACITY * 1.5)) * fade(progress);
    let rect_h = FONT_SIZE * 0.55;
    let mut shape = shape;
    for word in lettering {
        if word.width <= 0.0 {
            continue;
        }
        let row = ((word.y - top) / cell).floor() as i32;
        if row < 0 || row >= ATLAS_HEIGHT as i32 {
            continue;
        }
        let end = word.x + word.width;
        // Advancing x to a computed cell end can stall on f32 rounding at exact boundaries; column-index iteration always progresses.
        let first_col = ((word.x - left) / cell).floor() as i32;
        let mut col = first_col.max(0);
        while col < ATLAS_WIDTH as i32 {
            let cell_start = left + col as f32 * cell;
            if cell_start >= end {
                break;
            }
            let seg_start = word.x.max(cell_start);
            let seg_end = end.min(cell_start + cell);
            if seg_end > seg_start {
                let green = cell_channel(atlas, frame, col as u32, row as u32, 1);
                if green > 0 {
                    let alpha = (word.alpha * level * (green as f32 / 255.0)).clamp(0.0, 1.0);
                    if alpha > 0.0 {
                        shape = shape.rect(
                            [
                                seg_start,
                                word.y - rect_h / 2.0,
                                seg_end - seg_start,
                                rect_h,
                            ],
                            ink.alpha(alpha),
                        );
                    }
                }
            }
            col += 1;
        }
    }
    shape
}

fn paint_frame(shape: Shape, ctx: &PaintCtx<'_>, fill: Fill, lettering: &[LetteringWord]) -> Shape {
    match fill {
        Fill::Pixels => paint_pixels(shape, ctx),
        Fill::Code => paint_code(shape, ctx, lettering),
    }
}

fn stop_locked(st: &mut WhaleState) {
    if st.current.take().is_some() {
        st.rev.bump();
    }
}

pub(crate) fn play(now: f64, ink: Color, reduced_motion: bool) -> bool {
    let mut st = lock();
    if st.current.is_some() {
        return true;
    }
    if st.atlas.is_none() && !st.failed {
        match decode_atlas() {
            Some(atlas) => st.atlas = Some(atlas),
            None => st.failed = true,
        }
    }
    let ready = st.atlas.is_some();
    if !can_play(false, reduced_motion, ready) {
        return false;
    }
    st.next_fill = match st.next_fill {
        Fill::Code => Fill::Pixels,
        Fill::Pixels => Fill::Code,
    };
    st.current = Some(Playback {
        started_at: now,
        fill: st.next_fill,
        frame: 0,
        progress: 0.0,
    });
    st.ink = ink;
    st.rev.bump();
    true
}

pub(crate) fn poll_tick(now: f64, reduced_motion: bool) -> bool {
    let mut st = lock();
    if !st.mounted {
        stop_locked(&mut st);
        return false;
    }
    let Some(mut playback) = st.current else {
        return false;
    };
    if reduced_motion {
        stop_locked(&mut st);
        return false;
    }
    let progress = (now - playback.started_at) / RIPPLE_DURATION_SECS;
    let Some(frame) = frame_index(progress) else {
        stop_locked(&mut st);
        return false;
    };
    if frame != playback.frame {
        playback.frame = frame;
        playback.progress = progress;
        st.current = Some(playback);
        st.rev.bump();
    }
    true
}

fn next_frame_in(now: f64, started_at: f64) -> f64 {
    let frame_secs = 1.0 / FRAME_RATE;
    let elapsed = (now - started_at).max(0.0);
    let next = ((elapsed / frame_secs).floor() + 1.0) * frame_secs;
    (started_at + next - now).max(frame_secs * 0.5)
}

pub(crate) fn poll_wake(now: f64, tx: &mut rune::Tx, reduced_motion: bool) -> bool {
    if !poll_tick(now, reduced_motion) {
        return false;
    }
    let started_at = lock().current.map_or(now, |p| p.started_at);
    let due = now + next_frame_in(now, started_at);
    tx.wake_at(due);
    true
}

pub(crate) fn note_view(mounted: bool, reduced_motion: bool) {
    let mut st = lock();
    st.mounted = mounted;
    st.reduced_motion = reduced_motion;
    if !mounted || reduced_motion {
        stop_locked(&mut st);
    }
}

pub(crate) fn reduced_motion() -> bool {
    lock().reduced_motion
}

pub(crate) fn redraw(ink: Color) {
    lock().ink = ink;
}

pub(crate) fn layer(ink: Color) -> El {
    let rev = lock_state()
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .rev
        .clone();
    canvas_with_live(&rev, move |size, _scale, shape| {
        let st = lock();
        let (Some(atlas), Some(playback)) = (st.atlas.as_ref(), st.current) else {
            return shape;
        };
        let (left, top, width) = layout(size[0].max(1.0), size[1].max(1.0));
        let lettering = build_lettering(width);
        let ctx = PaintCtx {
            atlas,
            frame: playback.frame,
            left,
            top,
            scene_w: width,
            ink,
            progress: playback.progress,
        };
        paint_frame(shape, &ctx, playback.fill, &lettering)
    })
    .key("home-whale")
    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
    .w_full()
    .h_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint_code_terminates_at_exact_cell_boundaries() {
        let atlas = decode_atlas().expect("atlas");
        let scene_w = 1050.0_f32;
        let cell = scene_w / ATLAS_WIDTH as f32;
        let left = 100.0_f32;
        for start_col in [0_i32, 1, 95, 191] {
            let x = left + start_col as f32 * cell;
            let word = LetteringWord {
                x,
                y: left + 3.0 * cell + FONT_SIZE * 0.5,
                width: cell * 3.5,
                alpha: 0.9,
            };
            let ctx = PaintCtx {
                atlas: &atlas,
                frame: 68,
                left,
                top: left,
                scene_w,
                ink: Color::WHITE,
                progress: 0.5,
            };
            let _ = paint_code(Shape::new(), &ctx, &[word]);
        }
    }

    #[test]
    fn atlas_geometry_is_validated() {
        assert!(validate_atlas(ATLAS_PIXELS_WIDTH, ATLAS_PIXELS_HEIGHT));
        assert!(!validate_atlas(192, 108));
        assert!(!validate_atlas(2304, 1295));
        assert_eq!(ATLAS_PIXELS_WIDTH, 2304);
        assert_eq!(ATLAS_PIXELS_HEIGHT, 1296);
        assert_eq!(ATLAS_FRAMES, 137);
    }

    #[test]
    fn bundled_atlas_decodes_with_expected_dimensions() {
        let decoded = decode_atlas().expect("bundled atlas must decode");
        assert_eq!(
            decoded.len(),
            (ATLAS_PIXELS_WIDTH * ATLAS_PIXELS_HEIGHT * 4) as usize
        );
    }

    #[test]
    fn frame_index_edges() {
        assert_eq!(frame_index(0.0), Some(0));
        assert_eq!(frame_index(0.5), Some(68));
        assert_eq!(frame_index(0.999), Some(136));
        assert_eq!(frame_index(1.0), None);
        assert_eq!(frame_index(-0.1), None);
        assert_eq!(frame_index(f64::NAN), None);
    }

    #[test]
    fn fade_envelope_values() {
        assert!((fade(0.0) - 0.0).abs() < 1e-6);
        assert!((fade(0.05) - 0.75).abs() < 1e-6);
        assert!((fade(0.1) - 1.0).abs() < 1e-6);
        assert!((fade(0.5) - 1.0).abs() < 1e-6);
        assert!((fade(0.95) - 0.5).abs() < 1e-6);
        assert!((fade(1.0) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn fill_alternation_sequence() {
        let mut next = Fill::Code;
        let mut plays = Vec::new();
        for _ in 0..4 {
            next = match next {
                Fill::Code => Fill::Pixels,
                Fill::Pixels => Fill::Code,
            };
            plays.push(next);
        }
        assert_eq!(plays, [Fill::Pixels, Fill::Code, Fill::Pixels, Fill::Code]);
    }

    #[test]
    fn scene_width_bounds() {
        assert!((scene_width(100.0, 1000.0) - 720.0 * 1.12).abs() < 1e-3);
        assert!((scene_width(5000.0, 5000.0) - 1120.0 * 1.12).abs() < 1e-3);
        assert!((scene_width(5000.0, 200.0) - 320.0 * 1.12).abs() < 1e-3);
        assert!((scene_width(1000.0, 1000.0) - 940.0 * 1.12).abs() < 1e-3);
    }

    #[test]
    fn lcg_first_values_are_deterministic() {
        let mut rng = Lcg(0x9e37_79b9);
        assert_eq!(rng.next_u32(), 0x42d0_d7c4);
        assert_eq!(rng.next_u32(), 0xe926_0053);
        assert_eq!(rng.next_u32(), 0x3f99_0996);
        let mut again = Lcg(0x9e37_79b9);
        assert_eq!(again.next_u32(), 0x42d0_d7c4);
    }

    #[test]
    fn phrases_are_verbatim_sixteen() {
        assert_eq!(PHRASES.len(), 16);
        assert_eq!(PHRASES[0], "// Everything is a plugin");
        assert_eq!(PHRASES[3], "ctx.on(\"turn/end\", next)");
        assert_eq!(PHRASES[15], "// Creator Mode");
    }

    #[test]
    fn play_gating_rules() {
        assert!(can_play(false, false, true));
        assert!(!can_play(true, false, true));
        assert!(can_play(false, false, true));
        assert!(!can_play(false, true, true));
        assert!(!can_play(false, false, false));
    }

    #[test]
    fn lettering_is_deterministic_and_bounded() {
        let a = build_lettering(800.0);
        let b = build_lettering(800.0);
        assert!(!a.is_empty());
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.x.to_bits(), y.x.to_bits());
            assert_eq!(x.y.to_bits(), y.y.to_bits());
            assert!((0.65..=1.0).contains(&x.alpha));
        }
    }
}
