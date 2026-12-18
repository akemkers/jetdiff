//! The Christmas theme: snow-white text on pine green, with holly red, holly green, star gold,
//! clementine and frost. Added is green and deleted red as in the default theme, and modified is
//! gold, so the cursor's gutter is frost instead of yellow. Text is at least 4.5:1 against the
//! background it is on, and code at least 3:1 on the diff backgrounds, as in the default theme.

use jetdiff_syntax::Token;

use super::syntax_style::{bold, style};
use super::{DiffColors, Palette, Pill, Theme, rgb};

const PINE: u32 = 0x13201A;
const NEEDLE: u32 = 0x223329;
const BARK: u32 = 0x4A5F52;
const MOSS: u32 = 0x6E8577;
const SAGE: u32 = 0x9DB2A4;
const SNOW: u32 = 0xF2EEE3;
const HOLLY_RED: u32 = 0xFF6B66;
const HOLLY_GREEN: u32 = 0x8FD694;
const GOLD: u32 = 0xF2C94C;
const FROST: u32 = 0x9AD1E6;
const CLEMENTINE: u32 = 0xF5A25D;
const CINNAMON: u32 = 0xD9A066;
const CANDY_CANE: u32 = 0xFFB3C1;

impl Theme {
    pub fn christmas() -> Self {
        let base = rgb(PINE);
        Self {
            editor_bg: base,
            editor_fg: rgb(SNOW),
            line_number: rgb(MOSS),
            cursor_row_line_number: rgb(0xFFFFFF),
            cursor_row_background: [0xFF, 0xFF, 0xFF, 0x12],
            // Frost with 0.45
            cursor_row_gutter: rgb(0x507076),
            indent_guide: rgb(NEEDLE),
            fold_wave: rgb(BARK),
            scrollbar_thumb: [0x80, 0x80, 0x80, 0x59],
            tree_selection: rgb(0x25402F),
            tree_selection_inactive: rgb(0x1C2E24),
            // A garland
            commit_graph: rgb(GOLD),
            file_added: rgb(HOLLY_GREEN),
            file_deleted: rgb(BARK),
            file_modified: rgb(GOLD),
            // Stronger than 0.25 for green and red, which are muddy mixed with pine
            added: DiffColors::new(rgb(0x2F5238), rgb(0x2A4532), base),
            deleted: DiffColors::new(rgb(0x542A2C), rgb(0x482829), base),
            modified: DiffColors::new(rgb(0x4E4626), rgb(0x433F24), base),
            palette: palette(),
            syntax: Token::ALL.map(|token| match token {
                Token::Keyword | Token::SelfValue => style(HOLLY_RED),
                Token::String => style(HOLLY_GREEN),
                Token::Escape => style(CANDY_CANE),
                Token::Number | Token::Constant => style(CLEMENTINE),
                Token::Comment | Token::DocComment => style(SAGE),
                Token::Function | Token::FunctionCall | Token::Macro => style(GOLD),
                Token::Type | Token::Struct | Token::Enum | Token::EnumVariant => style(FROST),
                Token::Property | Token::Crate => style(SNOW),
                Token::Metadata | Token::Attribute => style(CINNAMON),
                Token::Tag => style(HOLLY_RED),
                Token::Heading | Token::Strong => bold(HOLLY_RED),
                Token::Emphasis => style(CANDY_CANE),
                Token::Link => style(FROST),
                Token::Punctuation => style(SAGE),
                Token::Operator | Token::QOperator => style(CINNAMON),
            }),
        }
    }
}

fn palette() -> Palette {
    let pill = |background, text| Pill {
        background: rgb(background),
        text: rgb(text),
    };
    Palette {
        page: rgb(0x0E1813),
        surface: rgb(0x15231C),
        border: rgb(0x2A3D32),
        selected: rgb(0x2A4034),
        code_background: rgb(0x1F3127),
        file_header: rgb(0x1F3127),
        strong: rgb(0xFFFFFF),
        primary: rgb(SNOW),
        body: rgb(0xE0DCCF),
        secondary: rgb(0xD2D6C8),
        muted: rgb(SAGE),
        step_number: rgb(0x869C8E),
        accent: rgb(GOLD),
        // Holly red with white text, like a Christmas ribbon
        button: rgb(0xB8282E),
        button_text: rgb(0xFFFFFF),
        read: rgb(HOLLY_GREEN),
        key_dot: rgb(GOLD),
        added_pill: pill(0x1E3D27, HOLLY_GREEN),
        deleted_pill: pill(0x45191D, 0xFF9AA2),
        decision_tag: pill(0x3D3214, GOLD),
        divergence_tag: pill(0x1B3442, 0xA8D8EA),
        limitation_tag: pill(0x45281A, CLEMENTINE),
        untested_tag: pill(0x45192A, CANDY_CANE),
        upkeep_tag: pill(0x1F3127, 0xE0DCCF),
        warning: pill(0x45281A, CLEMENTINE),
        key_label_background: rgb(0x1F3127),
        key_label_border: rgb(0x31473A),
        tree_guide_line: rgb(0x2C4035),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Rgba;

    /// WCAG relative luminance.
    fn luminance(c: Rgba) -> f64 {
        let channel = |v: u8| {
            let v = v as f64 / 255.;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c[0]) + 0.7152 * channel(c[1]) + 0.0722 * channel(c[2])
    }

    fn contrast(a: Rgba, b: Rgba) -> f64 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn code_is_readable_on_every_line_background() {
        let theme = Theme::christmas();
        // The default theme's lowest is 3.05, its comments on added lines
        let backgrounds = [
            (theme.editor_bg, 4.5),
            (theme.added.background, 3.),
            (theme.deleted.background, 3.),
            (theme.modified.background, 3.),
        ];
        for token in Token::ALL {
            for (background, least) in backgrounds {
                let ratio = contrast(theme.syntax(token).color, background);
                assert!(ratio >= least, "{token:?} on {background:x?}: {ratio:.2}");
            }
        }
    }

    #[test]
    fn palette_text_is_readable() {
        let p = Theme::christmas().palette;
        for text in [p.primary, p.body, p.secondary, p.muted, p.accent, p.read] {
            for background in [p.page, p.surface, p.code_background] {
                assert!(
                    contrast(text, background) >= 4.5,
                    "{text:x?} on {background:x?}"
                );
            }
        }
        for pill in [
            p.added_pill,
            p.deleted_pill,
            p.decision_tag,
            p.divergence_tag,
            p.limitation_tag,
            p.untested_tag,
            p.upkeep_tag,
            p.warning,
        ] {
            assert!(contrast(pill.text, pill.background) >= 4.5, "{pill:x?}");
        }
        assert!(contrast(p.button_text, p.button) >= 4.5);
    }
}
