//! Paints the page's header, which the engraver lays out.

use rune::El;
use rune::tok::TextStyle;
use rune_kit::Kit;
use tabslinger_engrave::{HeaderItem, HeaderRole, header_items};

use crate::score_marks::scaled_bounds;
use crate::score_text::{cut_text, music_glyph, placed_text};
use crate::score_view::ScoreView;
use crate::tabslinger_theme::HEADER_FONT;

const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// The title block with its text baselines measured at the display scale.
pub(crate) fn title_block(doc: &ScoreView, kit: &Kit, points_per_space: f32, scale: f32) -> El {
    let p = points_per_space;
    let advance = |role: HeaderRole, text: &str| {
        f64::from(rune::text::advance(text, style(role, kit, p)) / p)
    };
    let items = header_items(&doc.song, doc.track(), doc.paper_width, advance);
    let children = items.into_iter().map(|item| match item {
        HeaderItem::Text {
            at,
            role,
            value,
            width,
        } => {
            let color = match role {
                HeaderRole::Title | HeaderRole::Value => kit.c.black,
                HeaderRole::Subtitle => kit.c.text_muted,
                HeaderRole::Label => kit.c.text_faint,
            };
            let (x, y) = (at.x as f32 * p, at.y as f32 * p);
            let text = placed_text(&value, x, y, style(role, kit, p), scale, color);
            cut_text(text, width as f32 * p)
        }
        HeaderItem::Glyph {
            origin,
            codepoint,
            em,
        } => {
            let (x, y) = (origin.x as f32 * p, origin.y as f32 * p);
            music_glyph(codepoint, x, y, em as f32 * p, scale, kit.c.black)
        }
        HeaderItem::Rule { bounds, divider } => {
            let [x, y, width, height] = scaled_bounds(bounds, p);
            let color = if divider {
                kit.c.border_base
            } else {
                kit.c.border_strong
            };
            rune::el().absolute(x, y).size(width, height).fill(color)
        }
    });
    rune::el()
        .key("title-block")
        .w_full()
        .h(doc.layout.options.header_height as f32 * p)
        .shrink_by(0.0)
        .children(children)
}

fn style(role: HeaderRole, kit: &Kit, p: f32) -> TextStyle {
    let size = role.size() as f32 * p;
    let style = |weight: f32| TextStyle::new(size, weight).lh(size * LINE_HEIGHT_FACTOR);
    match role {
        HeaderRole::Title => style(700.0).family(HEADER_FONT),
        HeaderRole::Subtitle => style(400.0).family(HEADER_FONT).italic(),
        HeaderRole::Label => style(700.0).family(kit.ty.ui.family),
        HeaderRole::Value => style(600.0).family(HEADER_FONT),
    }
}
