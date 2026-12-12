import { getShell, hasShell } from "../../shared/shell";
import { setLocale } from "../../shared/i18n";
import { createStore } from "zustand/vanilla";
import type { PluginSettingsMigrationState } from "@hypershell/plugin-api";
import type { TerminalTheme } from "../../editor-area/terminal/terminalTheme";
import {
  DEFAULT_DARK_THEME,
  DEFAULT_LIGHT_THEME,
  appThemeVariant,
  isAppThemeId,
  matchedTerminalThemeForAppTheme,
  resolveAppTheme,
} from "./appThemes";
import {
  normalizeTabTitleColorKey,
  sanitizeTabTitleColorRules,
  type TabTitleColorId,
  type TabTitleColorRules,
} from "./tabTitleColors";

export type { TerminalTheme };

export interface TerminalSettings {
  fontFamily: string;
  fontSize: number;
  lineHeight: number;
  letterSpacing: number;
  cursorBlink: boolean;
  scrollback: number;
  theme: string;
  autoRecordSessions: boolean;
  idleDisconnectMinutes: number;
  textLogDirectory: string;
  recordingDirectory: string;
}

export interface DebugSettings {
  authTracing: boolean;
}

export interface GeneralSettings {
  showRestoreBanner: boolean;
  /** Offer to reopen sessions left behind by an ungraceful shutdown. */
  showSessionRecoveryPrompt: boolean;
  confirmOnClose: boolean;
  enableTelnet: boolean;
  showActiveProcess: boolean;
}

export interface SecuritySettings {
  credentialCacheEnabled: boolean;
  credentialCacheTtlMinutes: number;
}

/** Legacy coarse mode — kept only for migrating persisted settings. */
export type ThemeMode = "system" | "light" | "dark";

export interface AppearanceSettings {
  /** App-chrome theme id (see appThemes.ts) or "system" to follow the OS. */
  appTheme: string;
  /** Last chosen dark theme id, preserved when toggling light/dark. */
  preferredDarkTheme: string;
  /** Last chosen light theme id, preserved when toggling light/dark. */
  preferredLightTheme: string;
  /** Automatically match terminal color scheme when changing app theme. */
  syncTerminalTheme: boolean;
  tabTitleColors: TabTitleColorRules;
}

export interface AppSettings {
  locale: "en" | "zh-CN";
  terminal: TerminalSettings;
  debug: DebugSettings;
  general: GeneralSettings;
  security: SecuritySettings;
  appearance: AppearanceSettings;
  customThemes: Record<string, TerminalTheme>;
  pluginSettings: Record<string, Record<string, unknown>>;
}

export const MIN_TERMINAL_FONT_SIZE = 8;
export const MAX_TERMINAL_FONT_SIZE = 32;
export const DEFAULT_TERMINAL_FONT_SIZE = 13;
export const TERMINAL_FONT_SIZE_STEP = 0.5;
export const TERMINAL_FONT_SIZE_OPTIONS = Array.from(
  {
    length:
      (MAX_TERMINAL_FONT_SIZE - MIN_TERMINAL_FONT_SIZE) /
        TERMINAL_FONT_SIZE_STEP +
      1,
  },
  (_, index) => MIN_TERMINAL_FONT_SIZE + index * TERMINAL_FONT_SIZE_STEP
);
export const MIN_TERMINAL_LINE_HEIGHT = 1.0;
export const MAX_TERMINAL_LINE_HEIGHT = 2.0;
export const MIN_TERMINAL_LETTER_SPACING = -2;
export const MAX_TERMINAL_LETTER_SPACING = 4;
export const DEFAULT_CREDENTIAL_CACHE_TTL_MINUTES = 15;
export const MIN_CREDENTIAL_CACHE_TTL_MINUTES = 1;
export const MAX_CREDENTIAL_CACHE_TTL_MINUTES = 24 * 60;

export function normalizeTerminalFontSize(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) {
    return DEFAULT_TERMINAL_FONT_SIZE;
  }
  return Math.min(
    MAX_TERMINAL_FONT_SIZE,
    Math.max(
      MIN_TERMINAL_FONT_SIZE,
      Math.round(parsed / TERMINAL_FONT_SIZE_STEP) * TERMINAL_FONT_SIZE_STEP
    )
  );
}

function clampTerminalLineHeight(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) {
    return MIN_TERMINAL_LINE_HEIGHT;
  }
  return Math.min(
    MAX_TERMINAL_LINE_HEIGHT,
    Math.max(MIN_TERMINAL_LINE_HEIGHT, Math.round(parsed * 100) / 100)
  );
}

function clampTerminalLetterSpacing(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) {
    return 0;
  }
  return Math.min(
    MAX_TERMINAL_LETTER_SPACING,
    Math.max(MIN_TERMINAL_LETTER_SPACING, Math.round(parsed))
  );
}

function clampCredentialCacheTtlMinutes(value: unknown): number {
  const parsed = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(parsed)) {
    return DEFAULT_CREDENTIAL_CACHE_TTL_MINUTES;
  }
  return Math.min(
    MAX_CREDENTIAL_CACHE_TTL_MINUTES,
    Math.max(MIN_CREDENTIAL_CACHE_TTL_MINUTES, Math.round(parsed))
  );
}

const DEFAULT_TERMINAL_SETTINGS: TerminalSettings = {
  fontFamily:
    '"Cascadia Mono", "Cascadia Code", Consolas, "IBM Plex Mono", "Liberation Mono", monospace',
  fontSize: DEFAULT_TERMINAL_FONT_SIZE,
  lineHeight: 1.0,
  letterSpacing: 0,
  cursorBlink: true,
  scrollback: 5000,
  theme: "default",
  autoRecordSessions: false,
  idleDisconnectMinutes: 30,
  textLogDirectory: "",
  recordingDirectory: "",
};

const DEFAULT_GENERAL_SETTINGS: GeneralSettings = {
  showRestoreBanner: true,
  showSessionRecoveryPrompt: true,
  confirmOnClose: true,
  enableTelnet: false,
  showActiveProcess: true,
};

const DEFAULT_SECURITY_SETTINGS: SecuritySettings = {
  credentialCacheEnabled: true,
  credentialCacheTtlMinutes: DEFAULT_CREDENTIAL_CACHE_TTL_MINUTES,
};

const DEFAULT_APPEARANCE_SETTINGS: AppearanceSettings = {
  appTheme: "system",
  preferredDarkTheme: DEFAULT_DARK_THEME,
  preferredLightTheme: DEFAULT_LIGHT_THEME,
  syncTerminalTheme: false,
  tabTitleColors: {},
};

/**
 * Map a persisted appearance object to the current shape. Older builds stored
 * `themeMode: "system" | "light" | "dark"`; translate those to theme ids.
 */
function migrateAppearance(
  parsed: Partial<AppearanceSettings> & { themeMode?: ThemeMode }
): AppearanceSettings {
  const tabTitleColors = sanitizeTabTitleColorRules(parsed.tabTitleColors);
  const preferredDarkTheme =
    typeof parsed.preferredDarkTheme === "string" &&
    isAppThemeId(parsed.preferredDarkTheme) &&
    appThemeVariant(parsed.preferredDarkTheme) === "dark"
      ? parsed.preferredDarkTheme
      : DEFAULT_DARK_THEME;
  const preferredLightTheme =
    typeof parsed.preferredLightTheme === "string" &&
    isAppThemeId(parsed.preferredLightTheme) &&
    appThemeVariant(parsed.preferredLightTheme) === "light"
      ? parsed.preferredLightTheme
      : DEFAULT_LIGHT_THEME;
  const syncTerminalTheme = parsed.syncTerminalTheme === true;

  if (typeof parsed.appTheme === "string") {
    return {
      appTheme: parsed.appTheme,
      preferredDarkTheme:
        isAppThemeId(parsed.appTheme) && appThemeVariant(parsed.appTheme) === "dark"
          ? parsed.appTheme
          : preferredDarkTheme,
      preferredLightTheme:
        isAppThemeId(parsed.appTheme) && appThemeVariant(parsed.appTheme) === "light"
          ? parsed.appTheme
          : preferredLightTheme,
      syncTerminalTheme,
      tabTitleColors,
    };
  }
  if (parsed.themeMode === "light") {
    return { appTheme: DEFAULT_LIGHT_THEME, preferredDarkTheme, preferredLightTheme, syncTerminalTheme, tabTitleColors };
  }
  if (parsed.themeMode === "dark") {
    return { appTheme: DEFAULT_DARK_THEME, preferredDarkTheme, preferredLightTheme, syncTerminalTheme, tabTitleColors };
  }
  return { appTheme: "system", preferredDarkTheme, preferredLightTheme, syncTerminalTheme, tabTitleColors };
}

const DEFAULT_APP_SETTINGS: AppSettings = {
  locale: "en",
  terminal: DEFAULT_TERMINAL_SETTINGS,
  debug: {
    authTracing: false
  },
  general: DEFAULT_GENERAL_SETTINGS,
  security: DEFAULT_SECURITY_SETTINGS,
  appearance: DEFAULT_APPEARANCE_SETTINGS,
  customThemes: {},
  pluginSettings: {},
};

const SETTINGS_KEY = "app.settings";
let settingsLoadPromise: Promise<void> | null = null;

interface SettingsState {
  settings: AppSettings;
  loaded: boolean;
  load: () => Promise<void>;
  updateTerminal: (partial: Partial<TerminalSettings>) => Promise<void>;
  updateDebug: (partial: Partial<DebugSettings>) => Promise<void>;
  updateGeneral: (partial: Partial<GeneralSettings>) => Promise<void>;
  updatePluginSettings: (pluginId: string, partial: Record<string, unknown>) => Promise<void>;
  applyPluginSettingsMigrations: (migration: PluginSettingsMigrationState) => Promise<void>;
  updateSecurity: (partial: Partial<SecuritySettings>) => Promise<void>;
  updateAppearance: (partial: Partial<AppearanceSettings>) => Promise<void>;
  updateLocale: (locale: AppSettings["locale"]) => Promise<void>;
  updateTabTitleColor: (title: string, color: TabTitleColorId | null) => Promise<void>;
  setTerminalFontSize: (fontSize: number) => Promise<void>;
  changeTerminalFontSize: (delta: number) => Promise<number>;
  resetTerminalFontSize: () => Promise<void>;
  saveCustomTheme: (name: string, theme: TerminalTheme) => Promise<void>;
  deleteCustomTheme: (name: string) => Promise<void>;
}

async function persistSettings(settings: AppSettings): Promise<void> {
  if (hasShell()) {
    await getShell().updateSetting({ key: SETTINGS_KEY, value: JSON.stringify(settings) });
  }
}

function syncAppMenuLocale(locale: AppSettings["locale"]): void {
  if (!hasShell()) return;
  void getShell().setAppMenuLocale(locale).catch(() => {});
}

export const settingsStore = createStore<SettingsState>()((set, get) => ({
  settings: DEFAULT_APP_SETTINGS,
  loaded: false,

  load: () => {
    if (get().loaded) return Promise.resolve();
    if (settingsLoadPromise) return settingsLoadPromise;
    settingsLoadPromise = (async () => {
      try {
        const result = hasShell() ? await getShell().getSetting({ key: SETTINGS_KEY }) : null;
        if (result?.value) {
          try {
            const parsed = JSON.parse(result.value) as Partial<AppSettings>;
            const merged: AppSettings = {
              locale: parsed.locale === "zh-CN" ? "zh-CN" : "en",
              terminal: {
                ...DEFAULT_TERMINAL_SETTINGS,
                ...(parsed.terminal ?? {})
              },
              debug: {
                ...DEFAULT_APP_SETTINGS.debug,
                ...(parsed.debug ?? {})
              },
              general: {
                ...DEFAULT_GENERAL_SETTINGS,
                ...(parsed.general ?? {})
              },
              security: {
                ...DEFAULT_SECURITY_SETTINGS,
                ...(parsed.security ?? {})
              },
              appearance: migrateAppearance(parsed.appearance ?? {}),
              customThemes: parsed.customThemes ?? {},
              pluginSettings: parsed.pluginSettings ?? {}
            };
            merged.terminal.fontSize = normalizeTerminalFontSize(merged.terminal.fontSize);
            merged.terminal.lineHeight = clampTerminalLineHeight(merged.terminal.lineHeight);
            merged.terminal.letterSpacing = clampTerminalLetterSpacing(
              merged.terminal.letterSpacing
            );
            merged.security.credentialCacheTtlMinutes = clampCredentialCacheTtlMinutes(
              merged.security.credentialCacheTtlMinutes
            );
            set({ settings: merged, loaded: true });
            setLocale(merged.locale);
            syncAppMenuLocale(merged.locale);
            return;
          } catch {
            // JSON parse failed — fall through to defaults
          }
        }
      } catch {
        // IPC call failed — fall through to defaults
      }
      set({ loaded: true });
      setLocale(get().settings.locale);
      syncAppMenuLocale(get().settings.locale);
    })().finally(() => {
      settingsLoadPromise = null;
    });
    return settingsLoadPromise;
  },

  updateTerminal: async (partial) => {
    const current = get().settings;
    const nextTerminal = { ...current.terminal, ...partial };
    nextTerminal.fontSize = normalizeTerminalFontSize(nextTerminal.fontSize);
    nextTerminal.lineHeight = clampTerminalLineHeight(nextTerminal.lineHeight);
    nextTerminal.letterSpacing = clampTerminalLetterSpacing(nextTerminal.letterSpacing);
    const next: AppSettings = {
      ...current,
      terminal: nextTerminal
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch {
      // persist failure is non-fatal; in-memory state is already updated
    }
  },

  updateDebug: async (partial) => {
    const current = get().settings;
    const next: AppSettings = {
      ...current,
      debug: {
        ...current.debug,
        ...partial
      }
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch {
      // persist failure is non-fatal; in-memory state is already updated
    }
  },

  updateGeneral: async (partial) => {
    const current = get().settings;
    const next: AppSettings = {
      ...current,
      general: {
        ...current.general,
        ...partial
      }
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch (error) {
      console.warn("[settings] Failed to persist settings", error);
    }
  },

  updatePluginSettings: async (pluginId, partial) => {
    const current = get().settings;
    const next: AppSettings = {
      ...current,
      pluginSettings: {
        ...current.pluginSettings,
        [pluginId]: {
          ...current.pluginSettings[pluginId],
          ...partial,
        },
      },
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch (error) {
      console.warn("[settings] Failed to persist plugin settings", error);
    }
  },

  applyPluginSettingsMigrations: async (migration) => {
    const current = get().settings;
    const next: AppSettings = {
      ...current,
      general: migration.general as unknown as GeneralSettings,
      pluginSettings: migration.pluginSettings,
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch (error) {
      console.warn("[settings] Failed to persist plugin settings migration", error);
    }
  },

  updateSecurity: async (partial) => {
    const current = get().settings;
    const nextSecurity: SecuritySettings = {
      ...current.security,
      ...partial
    };
    nextSecurity.credentialCacheTtlMinutes = clampCredentialCacheTtlMinutes(
      nextSecurity.credentialCacheTtlMinutes
    );
    const next: AppSettings = {
      ...current,
      security: nextSecurity
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch (error) {
      console.warn("[settings] Failed to persist settings", error);
    }
  },

  updateAppearance: async (partial) => {
    const current = get().settings;
    const nextAppearance: AppearanceSettings = {
      ...current.appearance,
      ...partial,
    };
    if (partial.appTheme && isAppThemeId(partial.appTheme)) {
      if (appThemeVariant(partial.appTheme) === "dark") {
        nextAppearance.preferredDarkTheme = partial.appTheme;
      } else {
        nextAppearance.preferredLightTheme = partial.appTheme;
      }
    }
    let nextTerminal = current.terminal;
    if (nextAppearance.syncTerminalTheme && (partial.appTheme !== undefined || partial.syncTerminalTheme === true)) {
      const prefersDark = typeof window !== "undefined" && window.matchMedia?.("(prefers-color-scheme: dark)").matches;
      const resolvedId = resolveAppTheme(nextAppearance.appTheme, Boolean(prefersDark));
      nextTerminal = {
        ...current.terminal,
        theme: matchedTerminalThemeForAppTheme(resolvedId),
      };
    }
    const next: AppSettings = {
      ...current,
      appearance: nextAppearance,
      terminal: nextTerminal,
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch {
      // persist failure is non-fatal
    }
  },

  updateLocale: async (locale) => {
    const next: AppSettings = { ...get().settings, locale };
    set({ settings: next });
    setLocale(locale);
    syncAppMenuLocale(locale);
    try {
      await persistSettings(next);
    } catch {
      // Language changes remain active for this run if persistence fails.
    }
  },

  updateTabTitleColor: async (title, color) => {
    const key = normalizeTabTitleColorKey(title);
    if (!key) {
      return;
    }

    const current = get().settings;
    const tabTitleColors = { ...current.appearance.tabTitleColors };
    if (color === null) {
      delete tabTitleColors[key];
    } else {
      tabTitleColors[key] = color;
    }

    const next: AppSettings = {
      ...current,
      appearance: {
        ...current.appearance,
        tabTitleColors,
      },
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch {
      // persist failure is non-fatal
    }
  },

  setTerminalFontSize: async (fontSize) => {
    await get().updateTerminal({ fontSize });
  },

  changeTerminalFontSize: async (delta) => {
    const currentFontSize = normalizeTerminalFontSize(get().settings.terminal.fontSize);
    const nextFontSize = normalizeTerminalFontSize(currentFontSize + delta);
    if (nextFontSize !== currentFontSize) {
      await get().updateTerminal({ fontSize: nextFontSize });
    }
    return nextFontSize;
  },

  resetTerminalFontSize: async () => {
    await get().updateTerminal({ fontSize: DEFAULT_TERMINAL_FONT_SIZE });
  },

  saveCustomTheme: async (name, theme) => {
    const current = get().settings;
    const next: AppSettings = {
      ...current,
      customThemes: { ...current.customThemes, [name]: theme },
    };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch (error) {
      console.warn("[settings] Failed to persist settings", error);
    }
  },

  deleteCustomTheme: async (name) => {
    const current = get().settings;
    const { [name]: _, ...rest } = current.customThemes ?? {};
    const next: AppSettings = { ...current, customThemes: rest };
    set({ settings: next });
    try {
      await persistSettings(next);
    } catch (error) {
      console.warn("[settings] Failed to persist settings", error);
    }
  }
}));
