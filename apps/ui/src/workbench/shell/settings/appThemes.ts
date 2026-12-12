export type AppThemeVariant = "light" | "dark";

export interface AppThemeMeta {
  /** DOM id written to `data-theme`; matches the CSS block in index.css. */
  id: string;
  label: string;
  variant: AppThemeVariant;
  /** Representative color for the picker swatch dot (the theme background). */
  swatch: string;
  /** Secondary panel/surface color for visual distinction in the picker. */
  surface: string;
  /** Primary accent color for visual distinction in the picker. */
  accent: string;
  /** Suggested terminal color scheme when syncTerminalTheme is enabled. */
  terminalTheme: string;
}

/**
 * App-chrome themes. Each id has a matching `html[data-theme="<id>"]` block in
 * index.css that defines the full CSS-variable palette. `default` / `default-light`
 * are the original HyperShell looks (default lives in `:root`).
 *
 * The terminal color scheme is a separate, independent picker — see terminalTheme.ts.
 */
export const APP_THEMES: AppThemeMeta[] = [
  { id: "default", label: "HyperShell", variant: "dark", swatch: "#07111f", surface: "#0e1b2e", accent: "#38bdf8", terminalTheme: "default" },
  { id: "mocha", label: "Mocha", variant: "dark", swatch: "#1e1e2e", surface: "#313244", accent: "#cba6f7", terminalTheme: "dracula" },
  { id: "macchiato", label: "Macchiato", variant: "dark", swatch: "#24273a", surface: "#363a4f", accent: "#8aadf4", terminalTheme: "tokyoNight" },
  { id: "frappe", label: "Frappé", variant: "dark", swatch: "#303446", surface: "#414559", accent: "#8caaee", terminalTheme: "nord" },
  { id: "nord", label: "Nord", variant: "dark", swatch: "#2e3440", surface: "#3b4252", accent: "#88c0d0", terminalTheme: "nord" },
  { id: "dracula", label: "Dracula", variant: "dark", swatch: "#282a36", surface: "#383a59", accent: "#bd93f9", terminalTheme: "dracula" },
  { id: "tokyo-night", label: "Tokyo Night", variant: "dark", swatch: "#1a1b26", surface: "#24283b", accent: "#7aa2f7", terminalTheme: "tokyoNight" },
  { id: "cherry", label: "Cherry", variant: "dark", swatch: "#18141a", surface: "#2a202e", accent: "#f472b6", terminalTheme: "dracula" },
  { id: "ocean", label: "Ocean", variant: "dark", swatch: "#0d1b2a", surface: "#1b263b", accent: "#22d3ee", terminalTheme: "solarizedDark" },
  { id: "amber", label: "Amber", variant: "dark", swatch: "#1a1710", surface: "#2a2419", accent: "#f59e0b", terminalTheme: "monokai" },
  { id: "mint", label: "Mint", variant: "dark", swatch: "#0f1a16", surface: "#1a2e27", accent: "#34d399", terminalTheme: "default" },
  { id: "default-light", label: "HyperShell Light", variant: "light", swatch: "#e3e8f0", surface: "#ffffff", accent: "#087f8c", terminalTheme: "solarizedLight" },
  { id: "latte", label: "Latte", variant: "light", swatch: "#eff1f5", surface: "#ffffff", accent: "#1e66f5", terminalTheme: "solarizedLight" },
  { id: "rose-pine-dawn", label: "Rosé Pine Dawn", variant: "light", swatch: "#faf4ed", surface: "#fffaf3", accent: "#b4637a", terminalTheme: "solarizedLight" },
  { id: "gruvbox-light", label: "Gruvbox Light", variant: "light", swatch: "#fbf1c7", surface: "#f2e5bc", accent: "#b57614", terminalTheme: "solarizedLight" },
];

export function matchedTerminalThemeForAppTheme(id: string): string {
  return APP_THEMES.find((t) => t.id === id)?.terminalTheme ?? "default";
}

const APP_THEME_IDS = new Set(APP_THEMES.map((t) => t.id));

export const DEFAULT_DARK_THEME = "default";
export const DEFAULT_LIGHT_THEME = "default-light";

export function isAppThemeId(value: string): boolean {
  return APP_THEME_IDS.has(value);
}

export function appThemeVariant(id: string): AppThemeVariant {
  return APP_THEMES.find((t) => t.id === id)?.variant ?? "dark";
}

/**
 * Resolve the persisted setting (a theme id or "system") plus the OS preference
 * into a concrete theme id. Unknown ids fall back to the dark default.
 */
export function resolveAppTheme(appTheme: string, prefersDark: boolean): string {
  if (appTheme === "system") {
    return prefersDark ? DEFAULT_DARK_THEME : DEFAULT_LIGHT_THEME;
  }
  return isAppThemeId(appTheme) ? appTheme : DEFAULT_DARK_THEME;
}
