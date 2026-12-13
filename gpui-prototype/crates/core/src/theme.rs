use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeId {
    HyperShellDark,
    Mocha,
    Macchiato,
    Frappe,
    Nord,
    Dracula,
    TokyoNight,
    Cherry,
    Ocean,
    Amber,
    Mint,
    HyperShellLight,
    Latte,
    RosePineDawn,
    GruvboxLight,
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

const fn dark_theme(
    id: ThemeId,
    label: &'static str,
    canvas: u32,
    sidebar: u32,
    surface: u32,
    hover: u32,
    border: u32,
    text_primary: u32,
    text_secondary: u32,
    text_muted: u32,
    accent: u32,
) -> AppTheme {
    AppTheme {
        id,
        label,
        variant: ThemeVariant::Dark,
        bg_canvas: canvas,
        bg_titlebar: sidebar,
        bg_sidebar: sidebar,
        bg_tab_active: canvas,
        bg_surface: surface,
        bg_hover: hover,
        bg_active: hover,
        border,
        text_primary,
        text_secondary,
        text_muted,
        accent,
        success: 0x34d399,
        warning: 0xfbbf24,
        danger: 0xf87171,
        terminal: TerminalPalette {
            background: RgbColor::hex(canvas),
            foreground: RgbColor::hex(text_primary),
            cursor: RgbColor::hex(accent),
            selection_bg: RgbColor::hex(hover),
            ansi: DARK_ANSI,
        },
    }
}

pub const THEMES: &[AppTheme] = &[
    // 11 Dark Themes (1:1 with Electron appThemes.ts)
    dark_theme(ThemeId::HyperShellDark, "HyperShell", 0x07111f, 0x0b1020, 0x0e1b2e, 0x1e293b, 0x1e293b, 0xe2e8f0, 0x94a3b8, 0x64748b, 0x38bdf8),
    dark_theme(ThemeId::Mocha, "Mocha", 0x1e1e2e, 0x181825, 0x25253a, 0x313244, 0x313244, 0xcdd6f4, 0xa6adc8, 0x7f849c, 0xcba6f7),
    dark_theme(ThemeId::Macchiato, "Macchiato", 0x24273a, 0x1e2030, 0x2d3149, 0x363a4f, 0x363a4f, 0xcad3f5, 0xa5adcb, 0x8087a2, 0x8aadf4),
    dark_theme(ThemeId::Frappe, "Frappé", 0x303446, 0x292c3c, 0x3a3e52, 0x414559, 0x414559, 0xc6d0f5, 0xa5adce, 0x838ba7, 0x8caaee),
    dark_theme(ThemeId::Nord, "Nord", 0x2e3440, 0x272c36, 0x3b4252, 0x434c5e, 0x434c5e, 0xeceff4, 0xd8dee9, 0x81a1c1, 0x88c0d0),
    dark_theme(ThemeId::Dracula, "Dracula", 0x282a36, 0x21222c, 0x383a59, 0x44475a, 0x44475a, 0xf8f8f2, 0xbd93f9, 0x6272a4, 0xbd93f9),
    dark_theme(ThemeId::TokyoNight, "Tokyo Night", 0x1a1b26, 0x16161e, 0x24283b, 0x2f3549, 0x292e42, 0xc0caf5, 0x9aa5ce, 0x565f89, 0x7aa2f7),
    dark_theme(ThemeId::Cherry, "Cherry", 0x18141a, 0x130f15, 0x2a202e, 0x35283a, 0x35283a, 0xf5e8f2, 0xc9b0c5, 0x8c7388, 0xf472b6),
    dark_theme(ThemeId::Ocean, "Ocean", 0x0d1b2a, 0x09131e, 0x1b263b, 0x24344d, 0x24344d, 0xe0f2fe, 0x94b8d0, 0x60829c, 0x22d3ee),
    dark_theme(ThemeId::Amber, "Amber", 0x1a1710, 0x13110c, 0x2a2419, 0x383021, 0x383021, 0xfef3c7, 0xd6c298, 0x968564, 0xf59e0b),
    dark_theme(ThemeId::Mint, "Mint", 0x0f1a16, 0x0b1310, 0x1a2e27, 0x233d34, 0x233d34, 0xd1fae5, 0x93c5b1, 0x5e8c7a, 0x34d399),
    // 4 Light Themes (1:1 with Electron appThemes.ts)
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
    AppTheme {
        id: ThemeId::RosePineDawn,
        label: "Rosé Pine Dawn",
        variant: ThemeVariant::Light,
        bg_canvas: 0xfaf4ed,
        bg_titlebar: 0xf2e9e1,
        bg_sidebar: 0xf2e9e1,
        bg_tab_active: 0xfffaf3,
        bg_surface: 0xfffaf3,
        bg_hover: 0xece3da,
        bg_active: 0xe6dcd2,
        border: 0xdfdad9,
        text_primary: 0x575279,
        text_secondary: 0x797593,
        text_muted: 0x9893a5,
        accent: 0xb4637a,
        success: 0x286983,
        warning: 0xea9d34,
        danger: 0xb4637a,
        terminal: DEFAULT_DARK_TERMINAL,
    },
    AppTheme {
        id: ThemeId::GruvboxLight,
        label: "Gruvbox Light",
        variant: ThemeVariant::Light,
        bg_canvas: 0xfbf1c7,
        bg_titlebar: 0xf2e5bc,
        bg_sidebar: 0xf2e5bc,
        bg_tab_active: 0xf9f5d7,
        bg_surface: 0xf9f5d7,
        bg_hover: 0xebdbb2,
        bg_active: 0xe5d4a6,
        border: 0xd5c4a1,
        text_primary: 0x3c3836,
        text_secondary: 0x504945,
        text_muted: 0x7c6f64,
        accent: 0xb57614,
        success: 0x79740e,
        warning: 0xb57614,
        danger: 0x9d0006,
        terminal: DEFAULT_DARK_TERMINAL,
    },
];

pub fn all_themes() -> &'static [AppTheme] {
    THEMES
}

pub fn theme_by_id(id: ThemeId) -> &'static AppTheme {
    THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0])
}
