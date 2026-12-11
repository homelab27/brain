//! Tema semántico de la TUI.
//!
//! Los roles se definen una vez y se adaptan a truecolor, 256 colores o modo
//! monocromo. El fondo global se deja en `Reset` para no teñir la terminal.

use std::env;

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemePreference {
    #[default]
    Auto,
    Dark,
    Light,
}

impl ThemePreference {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "dark" | "oscuro" => Some(Self::Dark),
            "light" | "claro" => Some(Self::Light),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dark => "oscuro",
            Self::Light => "claro",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorMode {
    TrueColor,
    Indexed,
    Mono,
}

#[derive(Debug, Clone)]
pub struct Theme {
    pub preference: ThemePreference,
    pub dark: bool,
    pub mono: bool,
    mode: ColorMode,
    pub bg: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_bg: Color,
    pub frame: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub info: Color,
    pub syntax: SyntaxPalette,
}

#[derive(Debug, Clone)]
pub struct SyntaxPalette {
    pub keyword: Color,
    pub string: Color,
    pub comment: Color,
    pub type_name: Color,
    pub number: Color,
    pub function: Color,
}

impl Theme {
    pub fn resolve(preference: ThemePreference) -> Self {
        let (dark, accented) = match preference {
            ThemePreference::Light => (false, true),
            ThemePreference::Dark => (true, true),
            ThemePreference::Auto => (detect_dark(), true),
        };
        let mode = ColorMode::detect(accented);
        let mut theme = if dark {
            Self::dark(mode)
        } else {
            Self::light(mode)
        };
        theme.preference = preference;
        theme
    }

    pub fn toggle(&mut self) {
        self.preference = match self.preference {
            ThemePreference::Auto if self.dark => ThemePreference::Light,
            ThemePreference::Auto => ThemePreference::Dark,
            ThemePreference::Dark => ThemePreference::Light,
            ThemePreference::Light => ThemePreference::Dark,
        };
        *self = Self::resolve(self.preference);
    }

    fn dark(mode: ColorMode) -> Self {
        let p = |hex: u32| color(hex, mode);
        Self {
            preference: ThemePreference::Dark,
            dark: true,
            mono: mode == ColorMode::Mono,
            mode,
            bg: p(0x1c1c1e),
            surface: p(0x242426),
            surface_alt: p(0x2c2c2e),
            border: p(0x3a3a3c),
            text: p(0xf5f5f7),
            muted: p(0xa1a1a6),
            faint: p(0x8e8e93),
            accent: p(0x0a84ff),
            accent_bg: p(0x123456),
            frame: p(0xffd60a),
            success: p(0x32d74b),
            warning: p(0xffb340),
            danger: p(0xff6961),
            info: p(0x64d2ff),
            syntax: SyntaxPalette {
                keyword: p(0xbf5af2),
                string: p(0x32d74b),
                comment: p(0x8e8e93),
                type_name: p(0x40c8e0),
                number: p(0xff9f0a),
                function: p(0x0a84ff),
            },
        }
    }

    fn light(mode: ColorMode) -> Self {
        let p = |hex: u32| color(hex, mode);
        Self {
            preference: ThemePreference::Light,
            dark: false,
            mono: mode == ColorMode::Mono,
            mode,
            bg: p(0xf5f5f7),
            surface: p(0xffffff),
            surface_alt: p(0xececef),
            border: p(0xd1d1d6),
            text: p(0x1d1d1f),
            muted: p(0x6e6e73),
            faint: p(0x8e8e93),
            accent: p(0x0a84ff),
            accent_bg: p(0xd6e9ff),
            frame: p(0x8a6d00),
            success: p(0x248a3d),
            warning: p(0xa35200),
            danger: p(0xd70015),
            info: p(0x0071a4),
            syntax: SyntaxPalette {
                keyword: p(0x9b2393),
                string: p(0x1c7a2f),
                comment: p(0x6e6e73),
                type_name: p(0x0b7285),
                number: p(0xb35c00),
                function: p(0x0a84ff),
            },
        }
    }

    pub fn text_style(&self) -> Style {
        Style::default().fg(self.text)
    }

    pub fn muted_style(&self) -> Style {
        Style::default().fg(self.muted)
    }

    pub fn faint_style(&self) -> Style {
        Style::default().fg(self.faint)
    }

    pub fn accent_style(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    pub fn border_style(&self) -> Style {
        Style::default().fg(self.border)
    }

    pub fn frame_style(&self) -> Style {
        Style::default().fg(self.frame)
    }

    pub fn frame_title_style(&self, focused: bool) -> Style {
        let style = Style::default().fg(self.frame);
        if focused {
            style.add_modifier(Modifier::BOLD)
        } else {
            style
        }
    }

    pub fn panel_style(&self) -> Style {
        Style::default().fg(self.text).bg(self.surface)
    }

    pub fn selected_style(&self) -> Style {
        if self.mono {
            Style::default().add_modifier(Modifier::REVERSED)
        } else {
            Style::default().bg(self.accent_bg).fg(self.text)
        }
    }

    pub fn selection_style(&self) -> Style {
        Style::default().bg(self.accent_bg)
    }

    pub fn error_style(&self) -> Style {
        Style::default().fg(self.danger)
    }

    pub fn warning_style(&self) -> Style {
        Style::default().fg(self.warning)
    }

    pub fn success_style(&self) -> Style {
        Style::default().fg(self.success)
    }

    pub fn info_style(&self) -> Style {
        Style::default().fg(self.info)
    }

    pub fn kind_style(&self, kind: brain_core::KnowledgeType) -> Style {
        use brain_core::KnowledgeType::*;
        let color = match kind {
            Memory => self.info,
            Decision => self.accent,
            Discovery => self.success,
            Correction => self.warning,
            Wiki => self.text,
            Card => self.muted,
            Specification => self.info,
            Rule => self.warning,
        };
        Style::default().fg(color)
    }

    pub fn status_style(&self, status: brain_core::ItemStatus) -> Style {
        use brain_core::ItemStatus::*;
        let color = match status {
            Verified | Accepted | Active => self.success,
            Draft | PendingReview | Proposed => self.warning,
            Deprecated | Superseded => self.faint,
            Archived => self.faint,
        };
        Style::default().fg(color)
    }

    pub fn syntax_theme_name(&self) -> &'static str {
        if self.dark {
            "base16-ocean.dark"
        } else {
            "InspiredGitHub"
        }
    }

    pub fn is_mono(&self) -> bool {
        self.mono
    }

    pub fn terminal_color(&self, r: u8, g: u8, b: u8) -> Color {
        match self.mode {
            ColorMode::Mono => Color::Reset,
            ColorMode::TrueColor => Color::Rgb(r, g, b),
            ColorMode::Indexed => {
                let q = |v: u8| (u16::from(v) * 5 / 255) as u8;
                Color::Indexed(16 + 36 * q(r) + 6 * q(g) + q(b))
            }
        }
    }
}

impl ColorMode {
    fn detect(accented: bool) -> Self {
        if !accented || env::var_os("NO_COLOR").is_some() {
            return Self::Mono;
        }
        if matches!(env::var("TERM").as_deref(), Ok("dumb")) {
            return Self::Mono;
        }
        match env::var("COLORTERM") {
            Ok(value)
                if value.eq_ignore_ascii_case("truecolor")
                    || value.eq_ignore_ascii_case("24bit") =>
            {
                Self::TrueColor
            }
            _ => Self::Indexed,
        }
    }
}

fn detect_dark() -> bool {
    if let Ok(value) = env::var("BRAIN_TUI_THEME") {
        match value.trim().to_ascii_lowercase().as_str() {
            "light" | "claro" => return false,
            "dark" | "oscuro" => return true,
            _ => {}
        }
    }
    // COLORFGBG="15;0" o "0;15": el primer número es el color de fondo.
    if let Ok(value) = env::var("COLORFGBG")
        && let Some(fg) = value.split(';').next_back()
        && let Ok(index) = fg.parse::<u8>()
    {
        return index < 7;
    }
    true
}

fn color(rgb: u32, mode: ColorMode) -> Color {
    if mode == ColorMode::Mono {
        return Color::Reset;
    }
    let r = ((rgb >> 16) & 0xff) as u8;
    let g = ((rgb >> 8) & 0xff) as u8;
    let b = (rgb & 0xff) as u8;
    match mode {
        ColorMode::TrueColor => Color::Rgb(r, g, b),
        ColorMode::Indexed => {
            let q = |v: u8| (u16::from(v) * 5 / 255) as u8;
            Color::Indexed(16 + 36 * q(r) + 6 * q(g) + q(b))
        }
        ColorMode::Mono => Color::Reset,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_cycle_and_parse() {
        assert_eq!(ThemePreference::parse("auto"), Some(ThemePreference::Auto));
        assert_eq!(ThemePreference::Auto.next(), ThemePreference::Dark);
        assert_eq!(ThemePreference::Dark.next(), ThemePreference::Light);
        assert_eq!(ThemePreference::Light.next(), ThemePreference::Auto);
    }

    #[test]
    fn resolved_themes_have_distinct_surfaces() {
        let dark = Theme::resolve(ThemePreference::Dark);
        let light = Theme::resolve(ThemePreference::Light);
        assert!(dark.dark);
        assert!(!light.dark);
        assert_ne!(dark.surface, light.surface);
    }
}
