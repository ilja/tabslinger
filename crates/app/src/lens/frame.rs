//! What every lens shares: the panel beside the note with its pointer, the title row and the
//! place on screen.

use rune::{Align, Cx, El, LineCap, Path, Shadow, Shape, Side, Tx};
use tabslinger_ui::{LENS_ANCHOR_KEY, SPACE_8, SPACE_12, bar_button, frame_text, mono_text};

use crate::app_state::AppState;
use crate::lens::{LensContext, OpenLens};
use crate::shell::Edge;

const PANEL_KEY: &str = "lens";
const PANEL_GAP: f32 = 9.0;
const PANEL_RADIUS: f32 = 9.0;
const PADDING_TOP: f32 = 9.0;
const PADDING_BOTTOM: f32 = 10.0;
const ARROW: (f32, f32) = (18.0, 8.0);
/// Room between the pointer and a corner of the panel.
const ARROW_MARGIN: f32 = 14.0;
const HEADER_HEIGHT: f32 = 24.0;
const BADGE: f32 = 20.0;
const BADGE_RADIUS: f32 = 5.0;
const CLOSE_SIZE: f32 = 22.0;

/// The open lens, to mount over the window.
pub fn lens_overlay(state: &AppState, cx: &mut Cx<AppState>) -> Option<El> {
    let open = state.lens.as_ref()?;
    let context = LensContext {
        kit: state.appearance.kit(),
        chrome: state.appearance.chrome(),
        song: state.open.document().song(),
        field: &state.lens_field,
        scale: cx.env().scale,
    };
    let width = open.lens.width();
    let pinned = pinned_rect(state, cx);
    let above = matches!(cx.anchor_placement(PANEL_KEY), Some((Side::Top, _)));
    let pointer = pointer_offset(cx, width);
    let shadow = Shadow {
        y: 14.0,
        blur: 34.0,
        color: rune::Color::BLACK.alpha(0.45),
        ..Shadow::default()
    };
    let panel = rune::col()
        .key(PANEL_KEY)
        .role("dialog")
        .label(open.lens.title())
        .w(width)
        .pt(PADDING_TOP)
        .pb(PADDING_BOTTOM)
        .px(SPACE_12)
        .radius(PANEL_RADIUS)
        .fill(context.chrome.panel)
        .border(1.0, context.chrome.accent)
        .box_shadow(shadow)
        // A press on the panel is not a press elsewhere.
        .on_background_press(|_: &mut AppState, _: &mut Tx| {})
        .child(title_row(open, &context))
        .child(open.lens.body(&context));
    Some(match pinned {
        // The note is scrolled away: the panel waits at that edge, pointing at nothing.
        Some((rect, side)) => panel.anchored_rect(rect, side, Align::Center, PANEL_GAP),
        None => panel
            .anchored(LENS_ANCHOR_KEY, Side::Bottom, Align::Center, PANEL_GAP)
            .child(arrow(pointer, above, &context)),
    })
}

/// The edge of the score that the lens pins to while the cursor note is scrolled out of
/// view, as the line it hangs from and the side it goes to.
fn pinned_rect(state: &AppState, cx: &mut Cx<AppState>) -> Option<([f32; 4], Side)> {
    let (top, height) = state.score.cursor_span()?;
    let place = state.score_place.get()?;
    let edge = place.edge_beyond(top as f32, height as f32, state.score_scroll)?;
    let [x, y, width, view_height] = cx.window_layout("score-scroll")?;
    Some(match edge {
        Edge::Top => ([x, y, width, 0.0], Side::Bottom),
        Edge::Bottom => ([x, y + view_height, width, 0.0], Side::Top),
    })
}

/// Where the pointer goes along the panel: over the anchor's middle, else in the middle.
fn pointer_offset(cx: &mut Cx<AppState>, width: f32) -> f32 {
    let middle = |[x, _, w, _]: [f32; 4]| x + w / 2.0;
    let anchor = cx.window_layout(LENS_ANCHOR_KEY).map(middle);
    let panel = cx.window_layout(PANEL_KEY).map(|[x, ..]| x);
    let offset = anchor
        .zip(panel)
        .map_or(width / 2.0, |(anchor, panel)| anchor - panel);
    offset.clamp(ARROW_MARGIN, width - ARROW_MARGIN) - ARROW.0 / 2.0
}

/// The triangle that points at the note.
fn arrow(left: f32, above: bool, context: &LensContext) -> El {
    let (width, height) = ARROW;
    let (base, tip) = if above { (0.0, height) } else { (height, 0.0) };
    let sides = Path::new()
        .move_to([0.0, base])
        .line_to([width / 2.0, tip])
        .line_to([width, base]);
    let shape = Shape::new()
        .fill_path(&sides, context.chrome.panel)
        .stroke_path(&sides, 1.0, LineCap::Butt, context.chrome.accent);
    let canvas = rune::canvas(shape).key("lens-arrow").size(width, height);
    // The base covers the panel's border.
    let edge = -height + 1.0;
    if above {
        canvas.pin(Some(left), None, None, Some(edge))
    } else {
        canvas.pin(Some(left), Some(edge), None, None)
    }
}

fn title_row(open: &OpenLens, context: &LensContext) -> El {
    let LensContext {
        kit, chrome, song, ..
    } = *context;
    let lens = open.lens.as_ref();
    let (place, detail) = lens.subtitle(song);
    let badge = (!lens.cap().is_empty()).then(|| {
        rune::row()
            .h(BADGE)
            .min_w(BADGE)
            .shrink_by(0.0)
            .center()
            .radius(BADGE_RADIUS)
            .fill(chrome.accent)
            .child(mono_text(lens.cap(), 11.5, 700.0, chrome.accent_ink))
    });
    let mut row = rune::row()
        .key("lens-title")
        .w_full()
        .h(HEADER_HEIGHT)
        .items_center()
        .gap(SPACE_8)
        .children(badge)
        .child(frame_text(lens.title(), 13.5, 650.0, kit.c.text_base).shrink_by(0.0))
        .child(
            // Takes the room left over, and cuts a long curve off rather than the buttons.
            rune::row()
                .w(0.0)
                .grow(1.0)
                .items_center()
                .child(
                    mono_text(format!("{place} · "), 10.5, 400.0, kit.c.text_muted).shrink_by(0.0),
                )
                .child(mono_text(detail, 10.5, 500.0, chrome.accent_text).truncate()),
        );
    if let Some(controls) = lens.header(context) {
        row = row.child(controls);
    }
    if !lens.draft().removal().is_empty() {
        let remove = bar_button("lens-remove", "Remove", kit)
            .h(CLOSE_SIZE)
            .px(SPACE_8)
            .items_center()
            .on_press(|s: &mut AppState, tx: &mut Tx| s.drop_in_lens(tx))
            .child(frame_text("Remove", 11.5, 500.0, kit.c.text_muted));
        row = row.child(remove);
    }
    let close = bar_button("lens-close", "Cancel", kit)
        .size(CLOSE_SIZE, CLOSE_SIZE)
        .center()
        .help("Close without changes")
        .on_press(|s: &mut AppState, _: &mut Tx| s.cancel_lens())
        .child(frame_text("×", 15.0, 400.0, kit.c.text_muted));
    row.child(close)
}
