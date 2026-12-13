use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    HyperShellDark,
    Mocha,
    TokyoNight,
    Nord,
    Dracula,
    HyperShellLight,
    Latte,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeVariant {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy)]
pub struct RgbColor(pub u8, pub u8, pub u8);

impl RgbColor {
    pub const fn hex(hex: u32) -> Self {
        Self(
            ((hex >> 16) & 0xff) as u8,
            ((hex >> 8) & 0xff) as u8,
            (hex & 0xff) as u8,
        )
    }

    pub const fn to_u32(self) -> u32 {
        ((self.0 as u32) << 16) | ((self.1 as u32) << 8) | (self.2 as u32)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TerminalPalette {
    pub background: RgbColor,
    pub foreground: RgbColor,
    pub cursor: RgbColor,
    pub selection_bg: RgbColor,
    pub ansi: [RgbColor; 16],
}

#[derive(Debug, Clone, Copy)]
pub struct AppTheme {
    pub id: ThemeId,
    pub label: &'static str,
    pub variant: ThemeVariant,
    pub bg_canvas: u32,
    pub bg_titlebar: u32,
    pub bg_sidebar: u32,
    pub bg_tab_active: u32,
    pub bg_surface: u32,
    pub bg_hover: u32,
    pub bg_active: u32,
    pub border: u32,
    pub text_primary: u32,
    pub text_secondary: u32,
    pub text_muted: u32,
    pub accent: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    pub terminal: TerminalPalette,
}

const DARK_ANSI: [RgbColor; 16] = [
    RgbColor::hex(0x0f172a),
    RgbColor::hex(0xf87171),
    RgbColor::hex(0x34d399),
    RgbColor::hex(0xfbbf24),
    RgbColor::hex(0x60a5fa),
    RgbColor::hex(0xc084fc),
    RgbColor::hex(0x22d3ee),
    RgbColor::hex(0xe2e8f0),
    RgbColor::hex(0x475569),
    RgbColor::hex(0xfca5a5),
    RgbColor::hex(0x6ee7b7),
    RgbColor::hex(0xfde047),
    RgbColor::hex(0x93c5fd),
    RgbColor::hex(0xd8b4fe),
    RgbColor::hex(0x67e8f9),
    RgbColor::hex(0xf8fafc),
];

const DEFAULT_DARK_TERMINAL: TerminalPalette = TerminalPalette {
    background: RgbColor::hex(0x07111f),
    foreground: RgbColor::hex(0xe2e8f0),
    cursor: RgbColor::hex(0x38bdf8),
    selection_bg: RgbColor::hex(0x1e3a5f),
    ansi: DARK_ANSI,
};

pub const THEMES: &[AppTheme] = &[
    AppTheme {
        id: ThemeId::HyperShellDark,
        label: "HyperShell",
        variant: ThemeVariant::Dark,
        bg_canvas: 0x07111f,
        bg_titlebar: 0x0b1020,
        bg_sidebar: 0x0b1020,
        bg_tab_active: 0x07111f,
        bg_surface: 0x0f172a,
        bg_hover: 0x1e293b,
        bg_active: 0x131d35,
        border: 0x1e293b,
        text_primary: 0xe2e8f0,
        text_secondary: 0x94a3b8,
        text_muted: 0x64748b,
        accent: 0x38bdf8,
        success: 0x34d399,
        warning: 0xfbbf24,
        danger: 0xf87171,
        terminal: DEFAULT_DARK_TERMINAL,
    },
    AppTheme {
        id: ThemeId::Mocha,
        label: "Mocha",
        variant: ThemeVariant::Dark,
        bg_canvas: 0x1e1e2e,
        bg_titlebar: 0x11111b,
        bg_sidebar: 0x181825,
        bg_tab_active: 0x1e1e2e,
        bg_surface: 0x25253a,
        bg_hover: 0x313244,
        bg_active: 0x313244,
        border: 0x313244,
        text_primary: 0xcdd6f4,
        text_secondary: 0xa6adc8,
        text_muted: 0x7f849c,
        accent: 0xcba6f7,
        success: 0xa6e3a1,
        warning: 0xf9e2af,
        danger: 0xf38ba8,
        terminal: TerminalPalette {
            background: RgbColor::hex(0x1e1e2e),
            foreground: RgbColor::hex(0xcdd6f4),
            cursor: RgbColor::hex(0xcba6f7),
            selection_bg: RgbColor::hex(0x45475a),
            ansi: DARK_ANSI,
        },
    },
    AppTheme {
        id: ThemeId::TokyoNight,
        label: "Tokyo Night",
        variant: ThemeVariant::Dark,
        bg_canvas: 0x1a1b26,
        bg_titlebar: 0x16161e,
        bg_sidebar: 0x16161e,
        bg_tab_active: 0x1a1b26,
        bg_surface: 0x24283b,
        bg_hover: 0x2f3549,
        bg_active: 0x292e42,
        border: 0x292e42,
        text_primary: 0xc0caf5,
        text_secondary: 0x9aa5ce,
        text_muted: 0x565f89,
        accent: 0x7aa2f7,
        success: 0x9ece6a,
        warning: 0xe0af68,
        danger: 0xf7768e,
        terminal: TerminalPalette {
            background: RgbColor::hex(0x1a1b26),
            foreground: RgbColor::hex(0xc0caf5),
            cursor: RgbColor::hex(0x7aa2f7),
            selection_bg: RgbColor::hex(0x33467c),
            ansi: DARK_ANSI,
        },
    },
    AppTheme {
        id: ThemeId::Nord,
        label: "Nord",
        variant: ThemeVariant::Dark,
        bg_canvas: 0x2e3440,
        bg_titlebar: 0x272c36,
        bg_sidebar: 0x272c36,
        bg_tab_active: 0x2e3440,
        bg_surface: 0x3b4252,
        bg_hover: 0x434c5e,
        bg_active: 0x434c5e,
        border: 0x434c5e,
        text_primary: 0xeceff4,
        text_secondary: 0xd8dee9,
        text_muted: 0x81a1c1,
        accent: 0x88c0d0,
        success: 0xa3be8c,
        warning: 0xebcb8b,
        danger: 0xbf616a,
        terminal: TerminalPalette {
            background: RgbColor::hex(0x2e3440),
            foreground: RgbColor::hex(0xeceff4),
            cursor: RgbColor::hex(0x88c0d0),
            selection_bg: RgbColor::hex(0x4c566a),
            ansi: DARK_ANSI,
        },
    },
    AppTheme {
        id: ThemeId::Dracula,
        label: "Dracula",
        variant: ThemeVariant::Dark,
        bg_canvas: 0x282a36,
        bg_titlebar: 0x21222c,
        bg_sidebar: 0x21222c,
        bg_tab_active: 0x282a36,
        bg_surface: 0x343746,
        bg_hover: 0x44475a,
        bg_active: 0x44475a,
        border: 0x44475a,
        text_primary: 0xf8f8f2,
        text_secondary: 0xbd93f9,
        text_muted: 0x6272a4,
        accent: 0xbd93f9,
        success: 0x50fa7b,
        warning: 0xf1fa8c,
        danger: 0xff5555,
        terminal: TerminalPalette {
            background: RgbColor::hex(0x282a36),
            foreground: RgbColor::hex(0xf8f8f2),
            cursor: RgbColor::hex(0xbd93f9),
            selection_bg: RgbColor::hex(0x44475a),
            ansi: DARK_ANSI,
        },
    },
    // Matches Electron HyperShell `default-light` 1:1 (cool-gray chrome + dark terminal canvas)
    AppTheme {
        id: ThemeId::HyperShellLight,
        label: "HyperShell Light",
        variant: ThemeVariant::Light,
        bg_canvas: 0xe3e8f0,
        bg_titlebar: 0xe3e8f0,
        bg_sidebar: 0xe3e8f0,
        bg_tab_active: 0xedf0f5,
        bg_surface: 0xedf0f5,
        bg_hover: 0xdbe1ea,
        bg_active: 0xd0d9e6,
        border: 0xcbd4e1,
        text_primary: 0x1a2332,
        text_secondary: 0x3e4f63,
        text_muted: 0x6b7b8f,
        accent: 0x0284c7,
        success: 0x059669,
        warning: 0xd97706,
        danger: 0xdc2626,
        terminal: DEFAULT_DARK_TERMINAL,
    },
    AppTheme {
        id: ThemeId::Latte,
        label: "Latte",
        variant: ThemeVariant::Light,
        bg_canvas: 0xeff1f5,
        bg_titlebar: 0xe6e9ef,
        bg_sidebar: 0xe6e9ef,
        bg_tab_active: 0xffffff,
        bg_surface: 0xf8f9fc,
        bg_hover: 0xdce0e8,
        bg_active: 0xd2d8e5,
        border: 0xccd0da,
        text_primary: 0x4c4f69,
        text_secondary: 0x5c5f77,
        text_muted: 0x7c7f93,
        accent: 0x1e66f5,
        success: 0x40a02b,
        warning: 0xdf8e1d,
        danger: 0xd20f39,
        terminal: DEFAULT_DARK_TERMINAL,
    },
];

pub fn all_themes() -> &'static [AppTheme] {
    THEMES
}

pub fn theme_by_id(id: ThemeId) -> &'static AppTheme {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}
