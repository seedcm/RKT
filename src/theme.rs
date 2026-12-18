//! Colour palette matching rtop's src/ui/theme.rs (dark and light variants).

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub accent: Color,
    pub ok: Color,
    pub warn: Color,
    pub error: Color,
    pub info: Color,
    pub muted: Color,
    pub text: Color,
    pub border: Color,
    pub selected_bg: Color,
    pub selected_fg: Color,
}

impl Theme {
    pub fn dark() -> Self {
        Theme {
            dark: true,
            accent: Color::Rgb(86, 182, 255),
            ok: Color::Rgb(86, 211, 141),
            warn: Color::Rgb(240, 196, 92),
            error: Color::Rgb(255, 107, 129),
            info: Color::Rgb(147, 179, 255),
            muted: Color::Rgb(120, 132, 146),
            text: Color::Rgb(226, 232, 240),
            border: Color::Rgb(58, 70, 82),
            selected_bg: Color::Rgb(36, 58, 76),
            selected_fg: Color::Rgb(255, 255, 255),
        }
    }

    pub fn light() -> Self {
        Theme {
            dark: false,
            accent: Color::Rgb(26, 103, 171),
            ok: Color::Rgb(24, 121, 72),
            warn: Color::Rgb(161, 98, 7),
            error: Color::Rgb(185, 28, 28),
            info: Color::Rgb(30, 64, 175),
            muted: Color::Rgb(95, 99, 104),
            text: Color::Rgb(31, 41, 55),
            border: Color::Rgb(189, 195, 199),
            selected_bg: Color::Rgb(209, 231, 246),
            selected_fg: Color::Rgb(17, 24, 39),
        }
    }

    /// Same auto rule as rtop: COLORFGBG background index below 8 means dark.
    pub fn auto() -> Self {
        let dark = std::env::var("COLORFGBG")
            .ok()
            .and_then(|value| {
                value
                    .split(';')
                    .next_back()
                    .and_then(|bg| bg.parse::<u8>().ok())
            })
            .map(|bg| bg < 8)
            .unwrap_or(true);
        if dark { Theme::dark() } else { Theme::light() }
    }

    pub fn text_style(&self) -> Style {
        Style::new().fg(self.text)
    }

    pub fn muted_style(&self) -> Style {
        Style::new().fg(self.muted)
    }

    pub fn accent_style(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(Modifier::BOLD)
    }

    pub fn title_style(&self) -> Style {
        Style::new().fg(self.accent).add_modifier(Modifier::BOLD)
    }

    pub fn border_style(&self) -> Style {
        Style::new().fg(self.border)
    }

    pub fn selected_style(&self) -> Style {
        Style::new().fg(self.selected_fg).bg(self.selected_bg)
    }

    pub fn selected_bold_style(&self) -> Style {
        self.selected_style().add_modifier(Modifier::BOLD)
    }

    pub fn tab_selected_style(&self) -> Style {
        Style::new()
            .fg(if self.dark { Color::Black } else { Color::White })
            .bg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn ok_style(&self) -> Style {
        Style::new().fg(self.ok)
    }

    pub fn warn_style(&self) -> Style {
        Style::new().fg(self.warn)
    }

    /// Yellow-highlighted style (modified Pattern channel labels / top modified hint).
    pub fn yellow_highlight_style(&self) -> Style {
        Style::new()
            .fg(Color::Black)
            .bg(self.warn)
            .add_modifier(Modifier::BOLD)
    }

    /// Red-highlighted style (muted Pattern channel labels / top mute hint).
    pub fn red_highlight_style(&self) -> Style {
        Style::new()
            .fg(Color::White)
            .bg(self.error)
            .add_modifier(Modifier::BOLD)
    }

    pub fn error_style(&self) -> Style {
        Style::new().fg(self.error)
    }

    pub fn info_style(&self) -> Style {
        Style::new().fg(self.info)
    }
}
