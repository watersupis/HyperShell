import { lazy, Suspense, useEffect, useState, type ReactNode } from "react";
import { motion } from "framer-motion";
import { useStore } from "zustand";
import { toast } from "sonner";
import { getShell } from "../shared/shell";
import { ActivityBar } from "../activity-bar/ActivityBar";
import type { WorkspaceLaunchTarget, WorkspacePreset } from "./WorkspaceCreator";
import { useI18n } from "../shared/i18n";
import { StatusBar } from "../status-bar/StatusBar";
import { SecondarySidebar } from "../secondary-sidebar/SecondarySidebar";
import { useSecondarySidebarLayoutStore } from "../secondary-sidebar/secondarySidebarStore";
import { Modal } from "../shared/Modal";
import { ConfirmDialog } from "../shared/ConfirmDialog";
import { IconButton } from "../shared/ui/IconButton";
import { settingsStore } from "./settings/settingsStore";
import { appThemeVariant, resolveAppTheme } from "./settings/appThemes";
import { useUpdateStore } from "./updates/updateStore";

const PluginManager = lazy(() => import("../plugin-runtime/PluginManager").then((module) => ({ default: module.PluginManager })));

export interface AppShellProps {
  sidebar: React.ReactNode;
  children: React.ReactNode;
  secondarySidebarOpen: boolean;
  secondarySidebarTitle: string;
  secondarySidebarContent: ReactNode;
  onCloseSecondarySidebar: () => void;
  onQuickConnect: () => void;
  onOpenProjectLogs: () => void;
  projectLogsOpen: boolean;
  onOpenSettings: () => void;
  onOpenPlugin: (pluginId: string, placement: "workspace.tab" | "workspace.secondarySidebar" | "workspace.panel", title: string) => void;
  onOpenWorkspaceTargets: (targets: WorkspaceLaunchTarget[], preset: WorkspacePreset) => Promise<void>;
}

export function AppShell({
  sidebar,
  children,
  secondarySidebarOpen,
  secondarySidebarTitle,
  secondarySidebarContent,
  onCloseSecondarySidebar,
  onQuickConnect,
  onOpenProjectLogs,
  projectLogsOpen,
  onOpenSettings,
  onOpenPlugin,
  onOpenWorkspaceTargets,
}: AppShellProps) {
  const [pluginsOpen, setPluginsOpen] = useState(false);
  const [pluginRestartPending, setPluginRestartPending] = useState(false);
  const [restartPromptOpen, setRestartPromptOpen] = useState(false);
  const [closeConfirmationCount, setCloseConfirmationCount] = useState<number | null>(null);
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const { t } = useI18n();

  useEffect(() => getShell().onCloseConfirmation((event) => {
    setCloseConfirmationCount(event.count);
  }), []);

  const respondToCloseConfirmation = (shouldClose: boolean) => {
    setCloseConfirmationCount(null);
    getShell().respondToCloseConfirmation(shouldClose);
  };
  const appearance = useStore(settingsStore, (state) => state.settings.appearance);
  const appTheme = appearance.appTheme;
  const updateAppearance = useStore(settingsStore, (state) => state.updateAppearance);
  const openGithubRepository = useUpdateStore((state) => state.openRelease);
  const panelWidth = useStore(useSecondarySidebarLayoutStore, (state) => state.width);
  const setPanelWidth = useStore(useSecondarySidebarLayoutStore, (state) => state.setWidth);
  const togglePluginManager = () => setPluginsOpen((open) => !open);
  const requestPluginManagerClose = () => {
    setPluginsOpen(false);
    if (pluginRestartPending) setRestartPromptOpen(true);
  };
  const confirmPluginRestart = async () => {
    setRestartPromptOpen(false);
    try {
      await getShell().pluginsRestart();
      setPluginRestartPending(false);
    } catch (error) {
      toast.error(error instanceof Error ? error.message : t("Restart failed"));
    }
  };
  const currentThemeVariant = appTheme === "system"
    ? document.documentElement.dataset.variant ?? "dark"
    : appThemeVariant(resolveAppTheme(appTheme, true));
  const targetTheme = currentThemeVariant === "dark" ? "light" : "dark";
  const toggleAppTheme = () => {
    void updateAppearance({
      appTheme: targetTheme === "light" ? appearance.preferredLightTheme : appearance.preferredDarkTheme,
    });
  };

  return (
    <div className="flex flex-col h-full">
      {/* Custom title bar — replaces native title bar */}
      <div
        className="flex items-center h-9 shrink-0 bg-base-800 select-none"
        style={{ WebkitAppRegion: "drag" } as React.CSSProperties}
      >
        <span className="flex-1 text-center text-xs font-medium text-text-muted tracking-wide pointer-events-none">
          HyperShell
        </span>
        <IconButton
          className="h-8 w-8 shrink-0"
          style={{ WebkitAppRegion: "no-drag" } as React.CSSProperties}
          title={t(targetTheme === "light" ? "Switch to light theme" : "Switch to dark theme")}
          aria-label={t(targetTheme === "light" ? "Switch to light theme" : "Switch to dark theme")}
          onClick={toggleAppTheme}
        >
          {currentThemeVariant === "light" ? (
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true">
              <circle cx="12" cy="12" r="4" stroke="currentColor" strokeWidth="1.7" />
              <path d="M12 2v2m0 16v2M4.93 4.93l1.42 1.42m11.3 11.3 1.42 1.42M2 12h2m16 0h2M4.93 19.07l1.42-1.42m11.3-11.3 1.42-1.42" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
            </svg>
          ) : (
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" aria-hidden="true">
              <path d="M20.2 15.4A8.5 8.5 0 0 1 8.6 3.8 8.5 8.5 0 1 0 20.2 15.4Z" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
          )}
        </IconButton>
        <IconButton
          className="h-8 w-8 shrink-0"
          style={{ WebkitAppRegion: "no-drag" } as React.CSSProperties}
          title="https://github.com/watersupis/HyperShell"
          aria-label="Open HyperShell GitHub repository"
          onClick={() => void openGithubRepository()}
        >
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M12 .9a11.1 11.1 0 0 0-3.51 21.63c.55.1.76-.24.76-.53v-2.07c-3.1.68-3.75-1.32-3.75-1.32-.5-1.3-1.24-1.65-1.24-1.65-1.01-.69.08-.68.08-.68 1.12.08 1.71 1.15 1.71 1.15 1 .1.76 2.28 3.74 1.61.1-.72.39-1.21.7-1.49-2.48-.28-5.09-1.24-5.09-5.52 0-1.22.44-2.22 1.15-3-.12-.28-.5-1.42.11-2.96 0 0 .94-.3 3.05 1.15a10.6 10.6 0 0 1 5.55 0c2.11-1.45 3.04-1.15 3.04-1.15.61 1.54.23 2.68.12 2.96.71.78 1.14 1.78 1.14 3 0 4.29-2.62 5.23-5.11 5.5.4.35.75 1.03.75 2.08V22c0 .29.2.64.77.53A11.1 11.1 0 0 0 12 .9Z" />
          </svg>
        </IconButton>
        {/* Reserve space for the window controls overlay on the right */}
        <div className="w-[140px] shrink-0" />
      </div>
      {/* Separator — rendered below the native overlay so it spans full width */}
      <div className="h-px shrink-0 bg-border-bright" />

      <div className="flex flex-1 min-h-0">
        <ActivityBar
          pluginsOpen={pluginsOpen}
          onOpenPlugins={togglePluginManager}
          sidebarOpen={sidebarOpen}
          onToggleSidebar={() => setSidebarOpen((open) => !open)}
          onQuickConnect={onQuickConnect}
          onOpenProjectLogs={onOpenProjectLogs}
          projectLogsOpen={projectLogsOpen}
          onOpenSettings={onOpenSettings}
          onOpenPlugin={onOpenPlugin}
          onOpenWorkspaceTargets={onOpenWorkspaceTargets}
        />
        <aside
          id="primary-sidebar"
          aria-label={t("Primary sidebar")}
          aria-hidden={!sidebarOpen}
          inert={!sidebarOpen}
          className={`relative flex shrink-0 flex-col overflow-hidden bg-base-800 transition-[width] duration-300 ease-[cubic-bezier(0.25,0.1,0.25,1)] ${
            sidebarOpen ? "w-64" : "w-0"
          }`}
          style={{ borderRight: sidebarOpen ? '0.5px solid var(--terminal-frame-line)' : 'none' }}
        >
          {/* Subtle gradient overlay on sidebar */}
          <div className="pointer-events-none absolute inset-0 bg-gradient-to-b from-accent/[0.02] via-transparent to-transparent" />
          {/* Right edge highlight */}
          <div className="pointer-events-none absolute top-0 right-0 bottom-0 w-px bg-gradient-to-b from-accent/[0.06] via-transparent to-transparent" />

          <div className="terminal-logo-row relative flex h-11 shrink-0 items-center justify-center px-3">
            <span className="flex items-center select-none pointer-events-none">
              <span
                className="text-sm font-semibold text-text-primary tracking-tight"
                style={{ fontFamily: "'JetBrains Mono', monospace" }}
              >
                HyperShell
              </span>
              <span
                className="text-accent/75 text-sm font-light"
                style={{ fontFamily: "'JetBrains Mono', monospace" }}
              >
                {">_"}
              </span>
              <motion.span
                className="inline-block w-[2px] h-[14px] bg-accent ml-0.5 rounded-full"
                animate={{ opacity: [1, 1, 0, 0] }}
                transition={{ duration: 1, repeat: Infinity, ease: "linear", times: [0, 0.5, 0.5, 1] }}
              />
            </span>
          </div>

          <div className="relative flex-1 overflow-y-auto py-2">
            {sidebar}
          </div>
        </aside>

        <main className="flex-1 flex flex-col min-w-0 bg-surface">
          <div className="flex-1 flex flex-col min-h-0">{children}</div>
        </main>

        <SecondarySidebar
          open={secondarySidebarOpen}
          title={secondarySidebarTitle}
          width={panelWidth}
          onWidthChange={setPanelWidth}
          onClose={onCloseSecondarySidebar}
        >
          {secondarySidebarContent}
        </SecondarySidebar>
      </div>

      <StatusBar />
      <Modal
        open={pluginsOpen}
        onClose={requestPluginManagerClose}
        title={t("Plugin Manager")}
        size="lg"
        dialogClassName="h-[min(760px,calc(100dvh-7rem))]"
        contentClassName="flex-1"
      >
        <Suspense fallback={<div className="p-4 text-text-muted">{t("Loading")}</div>}>
          <PluginManager onPendingRestartChange={setPluginRestartPending} />
        </Suspense>
      </Modal>
      <ConfirmDialog
        open={restartPromptOpen}
        title={t("Plugin changes need restart")}
        message={t("Restart the app to apply plugin changes")}
        confirmLabel={t("Restart app")}
        cancelLabel={t("Cancel")}
        onCancel={() => setRestartPromptOpen(false)}
        onConfirm={() => void confirmPluginRestart()}
      />
      <ConfirmDialog
        open={closeConfirmationCount !== null}
        title={t("Active sessions")}
        message={t("{count} active sessions are still connected.").replace("{count}", String(closeConfirmationCount ?? 0))}
        description={t("Closing this window will disconnect them. Do you want to continue?")}
        confirmLabel={t("Close anyway")}
        cancelLabel={t("Cancel")}
        variant="danger"
        onConfirm={() => respondToCloseConfirmation(true)}
        onCancel={() => respondToCloseConfirmation(false)}
      />
    </div>
  );
}
