import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useStore } from "zustand";
import type { StoreApi } from "zustand/vanilla";
import type { PluginUiHostServices } from "@hypershell/plugin-api";
import { usePluginI18n } from "@hypershell/plugin-sdk";

import { createEditorStore } from "./stores/editorStore";
import type { EditorState, EditorTab } from "./stores/editorStore";
import { EditorTabBar } from "./components/EditorTabBar";
import { EditorToolbar } from "./components/EditorToolbar";
const EditorPane = lazy(() => import("./components/EditorPane").then((m) => ({ default: m.EditorPane })));
import { EditorStatusBar } from "./components/EditorStatusBar";
import { SaveConflictDialog } from "./components/SaveConflictDialog";
import { getLanguageName } from "../utils/languageDetect";

interface EditorAppProps {
  sftpSessionId: string;
  host: PluginUiHostServices;
  initialRemotePath?: string;
}

interface EditorContentProps {
  activeTab: EditorTab | undefined;
  store: StoreApi<EditorState>;
  saving: boolean;
  sessionDisconnected: boolean;
  onSave: () => void;
  onDownloadBinary: (remotePath: string, fileName: string) => void;
  contextMenuComponent: PluginUiHostServices["ui"]["ContextMenu"];
  t: (key: string) => string;
}

// Active-tab pane: no file open, loading, binary (read-only notice), or the editor itself.
function EditorContent({
  activeTab,
  store,
  saving,
  sessionDisconnected,
  onSave,
  onDownloadBinary,
  contextMenuComponent,
  t,
}: EditorContentProps) {
  if (!activeTab) {
    return (
      <div className="flex h-full items-center justify-center text-text-muted">
        {t("No files open")}
      </div>
    );
  }

  if (activeTab.loading) {
    return (
      <div className="flex h-full items-center justify-center text-text-secondary">
        {t("Loading {fileName}...").replace("{fileName}", activeTab.fileName)}
      </div>
    );
  }

  if (activeTab.readOnly) {
    // Two distinct reasons land a tab here: it's genuinely binary (base64
    // encoding, download-and-view is the escape hatch), or its read failed
    // outright (no encoding was ever determined, there's nothing to
    // download, and the error must stay visible instead of being replaced
    // by a misleading "binary file" notice).
    const failedToLoad = activeTab.encoding !== "base64";
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 px-6 text-center">
        <p className="text-sm text-text-primary">
          {failedToLoad ? t("Failed to load {fileName}").replace("{fileName}", activeTab.fileName) : t("{fileName} is a binary file").replace("{fileName}", activeTab.fileName)}
        </p>
        <p className="max-w-md text-xs text-text-secondary">
          {failedToLoad
            ? (activeTab.error ?? t("This file could not be read from the server."))
            : t("Editing it here would corrupt its contents, so it is open read-only.")}
        </p>
        {!failedToLoad && (
          <div className="flex gap-2">
            <button
              type="button"
              className="rounded border border-accent/20 bg-sky-500/10 px-3 py-1 text-xs text-sky-100"
              onClick={() => onDownloadBinary(activeTab.remotePath, activeTab.fileName)}
            >
              {t("Download")}
            </button>
          </div>
        )}
      </div>
    );
  }

  return (
    <Suspense fallback={
      <div className="flex h-full items-center justify-center text-text-secondary">
        {t("Loading editor...")}
      </div>
    }>
      <EditorPane
        key={activeTab.id}
        store={store}
        tabId={activeTab.id}
        content={activeTab.content}
        onSave={onSave}
        canSave={Boolean(activeTab.dirty) && !saving && !sessionDisconnected}
        ContextMenuComponent={contextMenuComponent}
        t={t}
      />
    </Suspense>
  );
}

export function EditorApp({ sftpSessionId, host, initialRemotePath }: EditorAppProps) {
  const { t } = usePluginI18n(host);
  const store = useMemo(() => createEditorStore(sftpSessionId), [sftpSessionId]);
  const storeRef = useRef(store);
  storeRef.current = store;
  const openingPathsRef = useRef(new Set<string>());

  const tabs = useStore(store, (s) => s.tabs);
  const activeTabId = useStore(store, (s) => s.activeTabId);
  const sessionDisconnected = useStore(store, (s) => s.sessionDisconnected);
  const [saving, setSaving] = useState(false);
  const [conflict, setConflict] = useState<{ tabId: string } | null>(null);

  const activeTab = tabs.find((t) => t.id === activeTabId);

  useEffect(() => {
    let cancelled = false;
    void host.appearance.getTheme().then(({ id, variant }) => {
      if (cancelled) return;
      document.documentElement.dataset.theme = id;
      document.documentElement.dataset.variant = variant;
    }).catch(() => {});
    return () => { cancelled = true; };
  }, [host]);

  const openFile = useCallback(
    async (remotePath: string) => {
      const s = storeRef.current.getState();
      // Already open — focus it instead of re-reading the file
      const existing = s.tabs.find((t) => t.remotePath === remotePath);
      if (existing) {
        s.setActiveTab(existing.id);
        return;
      }
      // Initial window payload and the legacy open-file IPC event can arrive
      // back-to-back. Avoid creating duplicate tabs or racing two reads.
      if (openingPathsRef.current.has(remotePath)) return;
      openingPathsRef.current.add(remotePath);

      const tabId = `tab-${Date.now()}-${Math.random().toString(36).slice(2)}`;
      const fileName = remotePath.split("/").pop() ?? remotePath;
      const language = getLanguageName(fileName);

      s.addTab({
        id: tabId,
        remotePath,
        fileName,
        content: "",
        originalContent: "",
        dirty: false,
        loading: true,
        error: null,
        language,
        encoding: "utf-8",
        readOnly: false,
        baseSize: null,
        baseModifiedAt: null,
      });

      try {
        const response = await host.sftp.readFile({
          sftpSessionId,
          path: remotePath,
        });

        if (!response) {
          // No content was ever received — leaving this editable would let a
          // save silently overwrite the remote file with an empty buffer.
          storeRef.current.getState().updateTab(tabId, {
            loading: false,
            readOnly: true,
            error: t("Failed to read file"),
          });
          return;
        }

        if (response.encoding === "base64") {
          storeRef.current.getState().updateTab(tabId, {
            loading: false,
            content: "",
            originalContent: "",
            encoding: "base64",
            readOnly: true,
            baseSize: response.size,
            baseModifiedAt: response.modifiedAt,
          });
          return;
        }

        storeRef.current.getState().updateTab(tabId, {
          loading: false,
          content: response.content,
          originalContent: response.content,
          encoding: "utf-8",
          readOnly: false,
          baseSize: response.size,
          baseModifiedAt: response.modifiedAt,
        });
      } catch (err) {
        const message = err instanceof Error ? err.message : t("Failed to load file");
        // Same reasoning as the !response branch above: an unread file must
        // not be savable.
        storeRef.current.getState().updateTab(tabId, { loading: false, readOnly: true, error: message });
      } finally {
        openingPathsRef.current.delete(remotePath);
      }
    },
    [host, sftpSessionId, t]
  );

  useEffect(() => {
    return host.editor.onOpenFile((event) => {
      if (event.pluginId !== "sftp" || event.windowKey !== sftpSessionId) return;
      const remotePath = event.payload.remotePath;
      if (typeof remotePath === "string") void openFile(remotePath);
    });
  }, [host, openFile, sftpSessionId]);

  useEffect(() => {
    if (initialRemotePath) void openFile(initialRemotePath);
  }, [initialRemotePath, openFile]);

  useEffect(() => {
    return host.editor.onSessionClosed((event) => {
      if (event.pluginId === "sftp" && event.windowKey === sftpSessionId) {
        storeRef.current.getState().setSessionDisconnected();
      }
    });
  }, [host, sftpSessionId]);

  // Writes a tab's content to a (possibly new) remote path. Conditional on
  // the tab's base version unless `force` is set or no base version is known
  // (e.g. a freshly-created file). On conflict, opens SaveConflictDialog
  // instead of overwriting. This is the single write chokepoint — every
  // caller (Ctrl+S, the toolbar, and every SaveConflictDialog action) goes
  // through it, so the readOnly/disconnected guards live here rather than
  // being duplicated (and risking drift) at each call site.
  const writeTab = useCallback(
    async (tabId: string, targetPath: string, force: boolean): Promise<"written" | "conflict" | "error"> => {
      const { tabs: currentTabs, sessionDisconnected: disconnected } = storeRef.current.getState();
      const tab = currentTabs.find((t) => t.id === tabId);
      if (!tab || tab.readOnly || disconnected) return "error";

      // Never let a save that can't happen fall through to the success branch
      // below — that would mark the tab saved (and null out its base version,
      // permanently disabling its conflict check) for a write that never
      // happened. Bridgeless (plain browser) fails fast here; a drifted
      // bridge method throws inside the try and lands in the catch.
      if (!host.isAvailable()) {
        storeRef.current.getState().updateTab(tabId, {
          error: t("Save is unavailable in this build. Restart HyperShell."),
        });
        return "error";
      }

      setSaving(true);
      try {
        const response = await host.sftp.writeFile({
          sftpSessionId,
          path: targetPath,
          content: tab.content,
          encoding: "utf-8",
          ...(force || tab.baseSize == null || tab.baseModifiedAt == null
            ? {}
            : { expectedSize: tab.baseSize, expectedModifiedAt: tab.baseModifiedAt }),
        });

        if (response?.status === "conflict") {
          setConflict({ tabId });
          return "conflict";
        }

        // Recompute fileName/language from targetPath — a no-op for an
        // ordinary save (targetPath === tab.remotePath), but required for
        // Save As so the tab label, close-confirm prompt, status bar, and
        // syntax highlighting all follow the new path instead of the old one.
        const fileName = targetPath.split("/").pop() ?? targetPath;
        const language = getLanguageName(fileName);

        // `tab` is the pre-await snapshot, so `tab.content` is what actually
        // reached the server and is the correct new baseline — but anything
        // typed during the write is still unsaved. Hardcoding dirty:false left
        // the tab looking clean while holding those keystrokes, so closing it
        // skipped the unsaved-changes confirm and dropped them.
        const liveContent =
          storeRef.current.getState().tabs.find((t) => t.id === tabId)?.content ?? tab.content;

        storeRef.current.getState().updateTab(tabId, {
          remotePath: targetPath,
          fileName,
          language,
          originalContent: tab.content,
          dirty: liveContent !== tab.content,
          error: null,
          baseSize: response?.size ?? null,
          baseModifiedAt: response?.modifiedAt ?? null,
        });
        setConflict(null);
        return "written";
      } catch (err) {
        const message = err instanceof Error ? err.message : t("Failed to save file");
        storeRef.current.getState().updateTab(tabId, { error: message });
        return "error";
      } finally {
        setSaving(false);
      }
    },
    [host, sftpSessionId, t]
  );

  // Stable save handler — reads live state to avoid re-registration on every keystroke
  const handleSave = useCallback(async () => {
    const { tabs: currentTabs, activeTabId: currentId } = storeRef.current.getState();
    const tab = currentTabs.find((t) => t.id === currentId);
    if (!tab) return;

    await writeTab(tab.id, tab.remotePath, false);
  }, [writeTab]);

  const handleDownloadBinary = useCallback(
    async (remotePath: string, fileName: string) => {
      const targetPath = await host.files.showSaveDialog({ defaultPath: fileName });
      if (!targetPath) return;

      const configuredConcurrency = Number(host.settings.getPlugin("sftp").sftpChunkConcurrency);
      const configuredFileConcurrency = Number(host.settings.getPlugin("sftp").sftpFileConcurrency);
      await host.sftp.transferStart({
        sftpSessionId,
        operations: [
          { type: "download", localPath: targetPath, remotePath, isDirectory: false },
        ],
        chunkConcurrency: configuredConcurrency === 2 || configuredConcurrency === 4
          ? configuredConcurrency
          : 1,
        fileConcurrency: configuredFileConcurrency === 1 || configuredFileConcurrency === 2 || configuredFileConcurrency === 4
          ? configuredFileConcurrency
          : 3
      });
    },
    [host, sftpSessionId]
  );

  const handleCloseTab = useCallback(
    (tabId: string) => {
      const tab = storeRef.current.getState().tabs.find((t) => t.id === tabId);
      if (tab?.dirty && !window.confirm(t("\"{fileName}\" has unsaved changes. Close anyway?").replace("{fileName}", tab.fileName))) {
        return;
      }
      storeRef.current.getState().removeTab(tabId);
      // The conflict dialog references this tab by id — closing it out from
      // under the dialog (e.g. via the tab bar's own close button) would
      // otherwise leave the dialog rendered with empty fileName/remotePath
      // and buttons that silently do nothing.
      setConflict((current) => (current?.tabId === tabId ? null : current));
      if (storeRef.current.getState().tabs.length === 0) {
        window.close();
      }
    },
    [t]
  );

  // Stable keydown — no deps on activeTab/handleSave. While the conflict
  // dialog is open it owns all keyboard input (see its own Escape handler);
  // Ctrl+S here would re-run a save behind it, and Ctrl+W would close the
  // conflicted tab out from under it.
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (conflict) return;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
        e.preventDefault();
        void handleSave();
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "w") {
        e.preventDefault();
        const id = storeRef.current.getState().activeTabId;
        if (id) handleCloseTab(id);
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [handleSave, handleCloseTab, conflict]);

  useEffect(() => {
    const handleBeforeUnload = (e: BeforeUnloadEvent) => {
      const hasDirty = storeRef.current.getState().tabs.some((t) => t.dirty);
      if (hasDirty) {
        e.preventDefault();
      }
    };
    window.addEventListener("beforeunload", handleBeforeUnload);
    return () => window.removeEventListener("beforeunload", handleBeforeUnload);
  }, []);

  return (
    <div className="relative flex h-screen flex-col bg-base-900 text-text-primary">
      {sessionDisconnected && (
        <div className="bg-red-900/60 px-3 py-1.5 text-center text-xs text-red-200">
          {t("SFTP session disconnected. Save is disabled.")}
        </div>
      )}

      <EditorTabBar store={store} onCloseTab={handleCloseTab} t={t} />

      <EditorToolbar
        store={store}
        onSave={() => void handleSave()}
        saving={saving}
        disabled={sessionDisconnected || Boolean(activeTab?.readOnly)}
        t={t}
      />

      <div className="relative flex-1 overflow-hidden">
        <EditorContent
          activeTab={activeTab}
          store={store}
          saving={saving}
          sessionDisconnected={sessionDisconnected}
          onSave={() => void handleSave()}
          onDownloadBinary={(remotePath, fileName) => void handleDownloadBinary(remotePath, fileName)}
          contextMenuComponent={host.ui.ContextMenu}
          t={t}
        />
      </div>

      <EditorStatusBar store={store} t={t} />

      {conflict ? (
        <SaveConflictDialog
          fileName={tabs.find((t) => t.id === conflict.tabId)?.fileName ?? ""}
          remotePath={tabs.find((t) => t.id === conflict.tabId)?.remotePath ?? ""}
          onOverwrite={async () => {
            const tab = storeRef.current.getState().tabs.find((t) => t.id === conflict.tabId);
            if (!tab) {
              return { ok: false, error: t("This tab is no longer open.") };
            }

            const outcome = await writeTab(tab.id, tab.remotePath, true);
            if (outcome === "error") {
              const message = storeRef.current.getState().tabs.find((t) => t.id === tab.id)?.error;
              return { ok: false, error: message ?? t("Failed to save.") };
            }

            return { ok: true };
          }}
          onReload={() => {
            const tab = storeRef.current.getState().tabs.find((t) => t.id === conflict.tabId);
            setConflict(null);
            if (tab) {
              storeRef.current.getState().removeTab(tab.id);
              void openFile(tab.remotePath);
            }
          }}
          onSaveAs={async (newPath) => {
            const tab = storeRef.current.getState().tabs.find((t) => t.id === conflict.tabId);
            if (!tab) {
              return { ok: false, error: t("This tab is no longer open.") };
            }

            const targetPath = newPath.trim();
            if (!targetPath) {
              return { ok: false, error: t("Enter a path.") };
            }
            if (targetPath === tab.remotePath) {
              return { ok: false, error: t("Choose a different path — that's the file that changed.") };
            }

            // Refuse to overwrite an unrelated remote file.
            try {
              if (await host.sftp.stat({ sftpSessionId, path: targetPath })) {
                return { ok: false, error: t("{targetPath} already exists — choose a different name.").replace("{targetPath}", targetPath) };
              }
            } catch (error) {
              const message = error instanceof Error ? error.message : String(error ?? "");
              if (!/no such file|enoent|not found/i.test(message)) {
                return { ok: false, error: message || t("Failed to check the destination.") };
              }
            }

            const outcome = await writeTab(tab.id, targetPath, true);
            if (outcome === "error") {
              const message = storeRef.current.getState().tabs.find((t) => t.id === tab.id)?.error;
              return { ok: false, error: message ?? t("Failed to save.") };
            }

            return { ok: true };
          }}
          onCancel={() => setConflict(null)}
          t={t}
        />
      ) : null}
    </div>
  );
}
