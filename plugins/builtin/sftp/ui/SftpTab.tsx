import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useStore } from "zustand";
import { toast } from "sonner";

import type { SftpEntry, TransferJob } from "@hypershell/plugin-api";
import { getSftpStore, disposeSftpStore, type SftpOperationLog } from "./sftpStore";
import { refreshTransfers, subscribeToDirectoryInvalidation } from "./transferEventCoordinator";
import { transferStore } from "./transferStore";
import { toErrorMessage } from "./utils/errorUtils";
import { compactPath, getParentPath, joinRemotePath } from "./utils/fileUtils";
import { SftpToolbar } from "./components/SftpToolbar";
import type { SftpPanelId } from "./components/SftpBottomPanel";
import { SftpPropertiesDialog } from "./components/SftpPropertiesDialog";
import { TransferConflictDialog, type ConflictChoice, type TransferConflictCandidate } from "./components/TransferConflictDialog";
import { SftpUiHostProvider, useSftpSetting, useSftpI18n, useSftpUiHost } from "./hostServices";
import type { PluginUiHostServices } from "@hypershell/plugin-api";

const SftpDualPane = lazy(() => import("./components/SftpDualPane").then((module) => ({ default: module.SftpDualPane })));
const SftpBottomPanel = lazy(() => import("./components/SftpBottomPanel").then((module) => ({ default: module.SftpBottomPanel })));

export interface SftpTabProps {
  host: PluginUiHostServices;
  sftpSessionId: string;
  hostId: string;
  hostName?: string;
  initialRemotePath?: string;
  isActive: boolean;
  onClose: () => void;
  openTab?: (tab: import("@hypershell/plugin-api").PluginTabRequest) => void;
}

function joinLocalPath(base: string, name: string): string {
  const normalizedBase = base.replace(/[\\/]+$/, "");
  if (!normalizedBase) {
    return name;
  }

  const useWindowsSeparator =
    normalizedBase.includes("\\") || /^[a-zA-Z]:/.test(normalizedBase);

  return `${normalizedBase}${useWindowsSeparator ? "\\" : "/"}${name}`;
}

function mergeTransfers(existing: TransferJob[], next: TransferJob[]): TransferJob[] {
  const byId = new Map(existing.map((transfer) => [transfer.transferId, transfer]));
  for (const transfer of next) {
    byId.set(transfer.transferId, transfer);
  }
  return [...byId.values()];
}

function isMissingPathError(error: unknown): boolean {
  if (!error || typeof error !== "object") return false;
  const candidate = error as { code?: unknown; message?: unknown };
  return candidate.code === "ENOENT"
    || (typeof candidate.message === "string" && /no such file|not found|enoent/i.test(candidate.message));
}

function extractSftpEntries(response: unknown): SftpEntry[] {
  if (Array.isArray(response)) {
    return response as SftpEntry[];
  }

  if (!response || typeof response !== "object") {
    return [];
  }

  const payload = response as Record<string, unknown>;
  if (Array.isArray(payload.entries)) {
    return payload.entries as SftpEntry[];
  }

  if (Array.isArray(payload.items)) {
    return payload.items as SftpEntry[];
  }

  return [];
}

interface PendingTransferBatch {
  pendingIds: Set<string>;
  totalCount: number;
  successfulJobs: TransferJob[];
  cancelledCount: number;
  type: "upload" | "download";
  targetPath: string;
  undoablePaths: Set<string>;
  settled: boolean;
}

export function SftpTab(props: SftpTabProps) {
  return (
    <SftpUiHostProvider host={props.host}>
      <SftpTabContent {...props} />
    </SftpUiHostProvider>
  );
}

function SftpTabContent({ sftpSessionId, hostId, hostName, initialRemotePath, isActive, onClose, openTab }: SftpTabProps) {
  const host = useSftpUiHost();
  const PromptDialog = host.ui.PromptDialog;
  const PaneResizeHandle = host.ui.PaneResizeHandle;
  const { t } = useSftpI18n();
  const chunkConcurrency = useSftpSetting<1 | 2 | 4>("sftpChunkConcurrency");
  const fileConcurrency = useSftpSetting<1 | 2 | 3 | 4>("sftpFileConcurrency");
  const store = useMemo(() => {
    const settings = host.settings.getPlugin("sftp");
    const remote = typeof settings.initialRemotePath === "string" ? settings.initialRemotePath.trim() : "";
    const local = typeof settings.initialLocalPath === "string" ? settings.initialLocalPath.trim() : "";
    return getSftpStore(sftpSessionId, initialRemotePath || remote || "/", local);
  }, [host, initialRemotePath, sftpSessionId]);

  useEffect(() => {
    const requestedPath = initialRemotePath?.trim();
    if (!requestedPath || requestedPath === store.getState().remotePath) return;
    store.getState().setRemotePath(requestedPath);
    store.getState().setRemoteSelection(new Set());
  }, [initialRemotePath, store]);
  const propertiesRequestIdRef = useRef(0);
  const pendingTransferBatchesRef = useRef(new Map<string, PendingTransferBatch>());
  const rootRef = useRef<HTMLDivElement>(null);
  const [bottomPanelHeight, setBottomPanelHeight] = useState(208);
  const [singlePane, setSinglePane] = useState(false);
  const [operationProgress, setOperationProgress] = useState<{
    label: string;
    current: number;
    total: number;
    indeterminate?: boolean;
    sourcePath?: string;
    destinationPath?: string;
    pane?: "local" | "remote";
    details?: Array<{ source: string; destination: string }>;
  } | null>(null);
  const [operationDetailsExpanded, setOperationDetailsExpanded] = useState(false);
  const operationCancelRef = useRef(false);
  const operationProgressCloseTimerRef = useRef<number | null>(null);
  const backupDeleteOperationRef = useRef<string | null>(null);
  const [toolPanels, setToolPanels] = useState<SftpPanelId[]>([]);
  const [activeToolPanel, setActiveToolPanel] = useState<SftpPanelId | null>(null);
  const filterInputRef = useRef<HTMLInputElement>(null);
  const remotePath = useStore(store, (state) => state.remotePath);
  const activePane = useStore(store, (state) => state.activePane);
  const localSelection = useStore(store, (state) => state.localSelection);
  const remoteSelection = useStore(store, (state) => state.remoteSelection);
  const [fileClipboard, setFileClipboard] = useState<{
    source: "local" | "remote";
    paths: string[];
    cut: boolean;
  } | null>(null);
  const undoActions = useStore(store, (state) => state.undoActions);
  const undoInProgressRef = useRef(false);
  const [isUndoing, setIsUndoing] = useState(false);
  const [undoingLogId, setUndoingLogId] = useState<string | null>(null);
  const localFilterText = useStore(store, (state) => state.localFilterText);
  const remoteFilterText = useStore(store, (state) => state.remoteFilterText);
  const localEntries = useStore(store, (state) => state.localEntries);
  const remoteEntries = useStore(store, (state) => state.remoteEntries);
  const setFilterText = useStore(store, (state) => state.setFilterText);

  const filterCaseSensitive = useStore(store, (state) => state.filterCaseSensitive);
  const filterRegex = useStore(store, (state) => state.filterRegex);
  const setFilterCaseSensitive = useStore(store, (state) => state.setFilterCaseSensitive);
  const setFilterRegex = useStore(store, (state) => state.setFilterRegex);

  const openToolPanel = useCallback((panel: SftpPanelId) => {
    setToolPanels((current) => current.includes(panel) ? current : [...current, panel]);
    setActiveToolPanel(panel);
  }, []);

  const closeToolPanel = useCallback((panel: SftpPanelId) => {
    setToolPanels((current) => {
      const next = current.filter((item) => item !== panel);
      setActiveToolPanel((active) => active === panel ? next.at(-1) ?? null : active);
      return next;
    });
  }, []);

  const closeAllToolPanels = useCallback(() => {
    setToolPanels([]);
    setActiveToolPanel(null);
  }, []);

  const filterText = activePane === "local" ? localFilterText : remoteFilterText;
  const activeEntries = activePane === "local" ? localEntries : remoteEntries;
  const filterTotalCount = activeEntries.length;
  const filterMatchCount = useMemo(() => {
    if (!filterText) return filterTotalCount;
    if (filterRegex) {
      try {
        const re = new RegExp(filterText, filterCaseSensitive ? "" : "i");
        return activeEntries.filter((e) => re.test(e.name)).length;
      } catch {
        return 0;
      }
    }
    if (filterCaseSensitive) {
      return activeEntries.filter((e) => e.name.includes(filterText)).length;
    }
    return activeEntries.filter((e) => e.name.toLowerCase().includes(filterText.toLowerCase())).length;
  }, [activeEntries, filterText, filterCaseSensitive, filterRegex, filterTotalCount]);

  // Dialog state for rename
  const [renameDialog, setRenameDialog] = useState<{ open: boolean; path: string; oldName: string }>({
    open: false,
    path: "",
    oldName: "",
  });

  // Dialog state for delete confirmation
  const [deleteDialog, setDeleteDialog] = useState<{ open: boolean; paths: string[] }>({
    open: false,
    paths: [],
  });

  const [conflictBatch, setConflictBatch] = useState<{ candidates: TransferConflictCandidate[]; direction: string } | null>(null);
  const conflictBatchResolverRef = useRef<((choices: Record<string, ConflictChoice> | null) => void) | null>(null);

  const askConflictBatch = useCallback((candidates: TransferConflictCandidate[], direction: string) => {
    if (candidates.length === 0) return Promise.resolve<Record<string, ConflictChoice> | null>({});
    return new Promise<Record<string, ConflictChoice> | null>((resolve) => {
      conflictBatchResolverRef.current = resolve;
      setConflictBatch({ candidates, direction });
    });
  }, []);

  const finishConflictBatch = useCallback((choices: Record<string, ConflictChoice> | null) => {
    conflictBatchResolverRef.current?.(choices);
    conflictBatchResolverRef.current = null;
    setConflictBatch(null);
  }, []);

  const finishOperationProgress = useCallback((keepCompleted: boolean, current: number, total: number) => {
    if (operationProgressCloseTimerRef.current != null) {
      window.clearTimeout(operationProgressCloseTimerRef.current);
      operationProgressCloseTimerRef.current = null;
    }
    if (!keepCompleted) {
      setOperationProgress(null);
      setOperationDetailsExpanded(false);
      return;
    }
    setOperationProgress((progress) => progress ? { ...progress, current, total } : progress);
    operationProgressCloseTimerRef.current = window.setTimeout(() => {
      setOperationProgress(null);
      setOperationDetailsExpanded(false);
      operationProgressCloseTimerRef.current = null;
    }, 1400);
  }, []);

  // Dialog state for mkdir
  const [mkdirDialog, setMkdirDialog] = useState(false);

  // Dialog state for bookmark
  const [bookmarkDialog, setBookmarkDialog] = useState<{ open: boolean; path: string; defaultName: string }>({
    open: false,
    path: "",
    defaultName: "",
  });

  // Dialog state for properties
  const [propertiesDialog, setPropertiesDialog] = useState<{
    open: boolean;
    path: string;
    entry: SftpEntry | null;
    isLoading: boolean;
    error: string | null;
  }>({
    open: false,
    path: "",
    entry: null,
    isLoading: false,
    error: null
  });

  const refreshRemoteDirectory = useCallback(async () => {
    if (!host.isAvailable()) {
      throw new Error("SFTP list API is unavailable in preload bridge");
    }
    const response = await host.sftp.list({ sftpSessionId, path: remotePath });
    store.getState().setRemoteEntries(extractSftpEntries(response));
  }, [host, remotePath, sftpSessionId, store]);

  const refreshLocalDirectory = useCallback(async () => {
    const currentLocalPath = store.getState().localPath;
    if (!currentLocalPath) return;
    try {
      const response = await host.files.list({ path: currentLocalPath });
      store.getState().setLocalEntries(response?.entries ?? []);
    } catch {
      // ignore — non-critical refresh
    }
  }, [host, store]);

  useEffect(() => {
    if (!hostId || !host.isAvailable()) return;
    let cancelled = false;
    const persistedIds = new Set<string>();
    const pendingLogs = new Map<string, SftpOperationLog>();
    const undoIds = new Set<string>();
    const projectLoggedIds = new Set<string>();
    let historyLoaded = false;
    let clearRevision = 0;

    // The per-host history is a view of past operations, not a stream of new
    // events. Seed IDs already in the shared store so mounting/remounting an
    // SFTP tab cannot replay them into the project log with a fresh timestamp.
    for (const log of store.getState().operationLogs) persistedIds.add(log.id);

    const logOperationToProjectLog = (log: SftpOperationLog) => {
      if (projectLoggedIds.has(log.id)) return;
      projectLoggedIds.add(log.id);
      const level = log.success ? "info" : "error";
      host.logger[level]("sftp", `${log.operation ?? "Command"}: ${log.result} — ${log.command}`);
    };

    const registerUndoFromLog = (log: SftpOperationLog) => {
      const data = log.undoData;
      if (!log.success || !data || typeof data.type !== "string" || data.undoneAt || data.undoSkippedAt || undoIds.has(log.id)) return;
      const paths = Array.isArray(data.paths) ? data.paths.filter((item): item is string => typeof item === "string") : [];
      const changes = Array.isArray(data.changes) ? data.changes.filter((item): item is { from: string; to: string } => Boolean(item && typeof item.from === "string" && typeof item.to === "string")) : [];
      if (data.type === "remote-delete" && (typeof data.backupId !== "string" || paths.length === 0 || (typeof data.expiresAt === "number" && data.expiresAt <= Date.now()))) return;
      if ((data.type === "local-created" || data.type === "remote-created") && paths.length === 0) return;
      if (data.type === "path-change" && (changes.length === 0 || (data.pane !== "local" && data.pane !== "remote"))) return;
      undoIds.add(log.id);
      store.getState().registerUndo({
        id: log.id,
        operation: log.operation ?? "Undo",
        undo: async () => {
          if (data.type === "remote-delete") {
            await host.sftp.restoreDeleteBackup({ sftpSessionId, backupId: data.backupId as string, paths });
            store.getState().recordOperation(`sftpRestoreDeleteBackup(backupId: "${data.backupId}", count: ${paths.length})`, t("Restore queued"), true, "Undo");
            void refreshTransfers();
          } else if (data.type === "path-change") {
            for (const item of changes.slice().reverse()) {
              if (data.pane === "local") await host.files.rename({ oldPath: item.to, newPath: item.from });
              else await host.sftp.rename({ sftpSessionId, oldPath: item.to, newPath: item.from });
            }
            store.getState().recordOperation(`undoPathChange(count: ${changes.length})`, t("Succeeded"), true, "Undo");
            if (data.pane === "local") await refreshLocalDirectory();
            else await refreshRemoteDirectory();
          } else if (data.type === "local-created") {
            for (const path of paths) await host.files.trash({ path });
            store.getState().recordOperation(`undoLocalCopy(count: ${paths.length})`, t("Succeeded"), true, "Undo");
            await refreshLocalDirectory();
          } else if (data.type === "remote-created") {
            for (const path of paths) await host.sftp.delete({ sftpSessionId, path, recursive: true });
            store.getState().recordOperation(`undoRemoteCopy(count: ${paths.length})`, t("Succeeded"), true, "Undo");
            await refreshRemoteDirectory();
          }
        }
      });
    };

    const unsubscribe = store.subscribe((state, previous) => {
      if (state.operationLogs === previous.operationLogs) return;
      // Clearing the panel must invalidate an in-flight history read; otherwise its
      // stale response can immediately repopulate the just-cleared list.
      if (state.operationLogs.length === 0 && previous.operationLogs.length > 0) clearRevision += 1;
      for (const log of state.operationLogs) {
        if (persistedIds.has(log.id)) continue;
        persistedIds.add(log.id);
        pendingLogs.set(log.id, log);
        if (historyLoaded) {
          registerUndoFromLog(log);
          logOperationToProjectLog(log);
        }
        void host.sftp.operationLogAppend({ hostId, log: { ...log, operation: log.operation ?? "Command" } }).catch(() => {
          persistedIds.delete(log.id);
        });
      }
    });

    const loadRevision = clearRevision;
    void host.sftp.operationLogsList({ hostId }).then((logs) => {
      if (cancelled || loadRevision !== clearRevision) return;
      const merged = [...pendingLogs.values(), ...logs.map((log) => ({
        ...log,
        operation: log.operation ?? "Command",
        undoData: log.undoData && typeof log.undoData === "object" && !Array.isArray(log.undoData)
          ? log.undoData as Record<string, unknown>
          : undefined
      }))].filter((log, index, all) => all.findIndex((item) => item.id === log.id) === index);
      // Mark persisted history before setOperationLogs notifies the subscriber;
      // only IDs captured as genuinely new while history was loading remain
      // eligible for persistence/project logging.
      for (const log of logs) persistedIds.add(log.id);
      store.getState().setOperationLogs(merged.sort((a, b) => b.timestamp - a.timestamp));
      historyLoaded = true;
      for (const log of [...merged].sort((a, b) => a.timestamp - b.timestamp)) {
        persistedIds.add(log.id);
        registerUndoFromLog(log);
      }
      for (const log of pendingLogs.values()) logOperationToProjectLog(log);
    }).catch(() => {});

    return () => {
      cancelled = true;
      unsubscribe();
    };
  }, [host, hostId, refreshLocalDirectory, refreshRemoteDirectory, sftpSessionId, store, t]);

  useEffect(() => transferStore.subscribe((state) => {
    const batches = new Set(pendingTransferBatchesRef.current.values());
    for (const batch of batches) {
      if (batch.settled) continue;
      for (const transferId of [...batch.pendingIds]) {
        const job = state.transfers.find((item) => item.transferId === transferId);
        if (!job || (job.status !== "completed" && job.status !== "failed")) continue;
        batch.pendingIds.delete(transferId);
        if (job.status === "completed") batch.successfulJobs.push(job);
        else if (job.error?.toLowerCase().includes("cancelled by user")) batch.cancelledCount += 1;
        pendingTransferBatchesRef.current.delete(transferId);
      }
      if (batch.pendingIds.size > 0) continue;
      batch.settled = true;
      const completedJobs = batch.successfulJobs;
      if (completedJobs.length === 0) {
        if (batch.cancelledCount === batch.totalCount) {
          toast.message(t(batch.type === "upload" ? "Upload cancelled" : "Download cancelled"));
        } else {
          toast.error(t(batch.type === "upload" ? "Upload failed" : "Download failed"));
        }
        continue;
      }

      const destinations = completedJobs.map((job) => batch.type === "upload" ? job.remotePath : job.localPath);
      const undoablePaths = destinations.filter((destination) => batch.undoablePaths.has(destination));
      const operation = batch.type === "upload" ? "Upload" : "Download";
      const undoData = undoablePaths.length
        ? { type: batch.type === "upload" ? "remote-created" : "local-created", paths: undoablePaths }
        : undefined;
      store.getState().recordOperation(
        `${operation.toLowerCase()}Complete(paths: ${JSON.stringify(destinations)})`,
        t("Succeeded"), true, operation, undoData
      );
      if (batch.type === "upload") {
        store.getState().setLocalSelection(new Set());
        store.getState().setRemotePath(batch.targetPath);
        store.getState().setRemoteSelection(new Set(destinations));
        void refreshRemoteDirectory();
      } else {
        store.getState().setRemoteSelection(new Set());
        store.getState().setLocalPath(batch.targetPath);
        store.getState().setLocalSelection(new Set(destinations));
        void refreshLocalDirectory();
      }
      toast.success(t(batch.type === "upload" ? "Upload completed" : "Download completed"));
    }
  }), [refreshLocalDirectory, refreshRemoteDirectory, store, t]);

  // Transfer events are owned by the application-level coordinator; this tab
  // only reacts when a transfer for *its* session lands on disk.
  useEffect(() => {
    if (!isActive) return;
    return subscribeToDirectoryInvalidation(sftpSessionId, () => {
      void refreshRemoteDirectory().catch(() => {});
      void refreshLocalDirectory();
    });
  }, [isActive, refreshLocalDirectory, refreshRemoteDirectory, sftpSessionId]);

  useEffect(() => {
    return () => {
      disposeSftpStore(sftpSessionId);
      if (operationProgressCloseTimerRef.current != null) {
        window.clearTimeout(operationProgressCloseTimerRef.current);
      }
    };
  }, [sftpSessionId]);

  const handleUpload = useCallback(
    async (localPaths: string[], remoteTargetPath: string) => {
      const uniqueLocalPaths = [...new Set(localPaths)];
      if (uniqueLocalPaths.length === 0) {
        return;
      }

      try {
        const targetPath = remoteTargetPath || store.getState().remotePath;
        const targetEntries = extractSftpEntries(await host.sftp.list({ sftpSessionId, path: targetPath }));
        const existingNames = new Set(targetEntries.map((entry) => entry.name));

        let operations = await Promise.all(
          uniqueLocalPaths.map(async (localPath) => {
            let isDirectory: boolean;

            try {
              const stat = await host.files.stat({ path: localPath });
              isDirectory = Boolean(stat?.isDirectory);
            } catch {
              isDirectory = false;
            }

            const fileName = localPath.split(/[/\\]/).pop() ?? localPath;

            return {
              type: "upload" as const,
              localPath,
              remotePath: joinRemotePath(targetPath, fileName),
              isDirectory
            };
          })
        );

        const conflicts = operations.filter((operation) => existingNames.has(operation.remotePath.split("/").pop() ?? operation.remotePath));
        const decisions = await askConflictBatch(conflicts.map((operation) => ({
          id: operation.remotePath,
          source: operation.localPath,
          destination: operation.remotePath
        })), t("Uploading to {path}").replace("{path}", targetPath));
        if (decisions == null) return;
        operations = operations.map((operation) => ({
          ...operation,
          conflictResolution: decisions[operation.remotePath]
        }));
        const created =
          (await host.sftp.transferStart({
            sftpSessionId,
            operations,
            chunkConcurrency,
            fileConcurrency
          })) ?? [];

        if (created.length > 0) {
          transferStore.getState().setCurrentGroupId(created[0].groupId ?? created[0].transferId);
          transferStore.getState().setPanelOpen(true);
          const batch: PendingTransferBatch = {
            pendingIds: new Set(created.map((job) => job.transferId)),
            totalCount: created.length,
            successfulJobs: [],
            cancelledCount: 0,
            type: "upload",
            targetPath,
            undoablePaths: new Set(operations.filter((operation) => !existingNames.has(operation.remotePath.split("/").pop() ?? operation.remotePath)).map((operation) => operation.remotePath)),
            settled: false
          };
          for (const job of created) pendingTransferBatchesRef.current.set(job.transferId, batch);
        }

        store.getState().recordOperation(
          operations.map((operation) => `sftpTransferStart(upload: "${operation.localPath}" -> "${operation.remotePath}")`).join("; "),
          t("Submitted {count} transfer task(s)").replace("{count}", String(created.length)),
          true
        );

        const current = transferStore.getState().transfers;
        transferStore.getState().setTransfers(mergeTransfers(current, created));
        store.getState().setRemotePath(targetPath);
        store.getState().setError("remote", null);
        void refreshTransfers();
      } catch (error) {
        const message = toErrorMessage(error, "Failed to start upload");
        store.getState().recordOperation(`sftpTransferStart(upload: ${uniqueLocalPaths.join(", ")})`, message, false);
        store.getState().setError("remote", message);
        toast.error(message);
      }
    },
    [askConflictBatch, host, sftpSessionId, store, t]
  );

  const handleDownload = useCallback(
    async (remotePaths: string[], localTargetPath: string) => {
      if (remotePaths.length === 0) {
        return;
      }

      try {
        const localPath = localTargetPath || store.getState().localPath;
        if (!localPath) {
          store.getState().setError("local", "Select a local destination folder first.");
          return;
        }

        const localStat = await host.files.stat({ path: localPath });
        if (!localStat?.isDirectory) {
          store.getState().setError("local", `Local destination is not a folder: ${localPath}`);
          return;
        }

        const localEntries = (await host.files.list({ path: localPath })).entries ?? [];
        const existingNames = new Set(localEntries.map((entry) => entry.name));
        const entriesByPath = new Map(
          store.getState().remoteEntries.map((entry) => [entry.path, entry])
        );

        let operations = await Promise.all(
          remotePaths.map(async (remoteFilePath) => {
            let isDirectory = entriesByPath.get(remoteFilePath)?.isDirectory ?? false;
            if (!entriesByPath.has(remoteFilePath)) {
              try {
                const stat = await host.sftp.stat({
                  sftpSessionId,
                  path: remoteFilePath
                });
                isDirectory = Boolean(stat?.isDirectory);
              } catch {
                isDirectory = false;
              }
            }

            const fileName = remoteFilePath.split("/").pop() ?? remoteFilePath;

            return {
              type: "download" as const,
              localPath: joinLocalPath(localPath, fileName),
              remotePath: remoteFilePath,
              isDirectory
            };
          })
        );

        const existingNamesNormalized = new Set([...existingNames].map((name) => name.toLocaleLowerCase()));
        const conflicts = operations.filter((operation) => existingNamesNormalized.has((operation.localPath.split(/[\\/]/).pop() ?? operation.localPath).toLocaleLowerCase()));
        const decisions = await askConflictBatch(conflicts.map((operation) => ({
          id: operation.localPath,
          source: operation.remotePath,
          destination: operation.localPath
        })), t("Downloading to {path}").replace("{path}", localPath));
        if (decisions == null) return;
        operations = operations.map((operation) => ({
          ...operation,
          conflictResolution: decisions[operation.localPath]
        }));
        const created =
          (await host.sftp.transferStart({
            sftpSessionId,
            operations,
            chunkConcurrency,
            fileConcurrency
          })) ?? [];

        if (created.length > 0) {
          transferStore.getState().setCurrentGroupId(created[0].groupId ?? created[0].transferId);
          transferStore.getState().setPanelOpen(true);
          const batch: PendingTransferBatch = {
            pendingIds: new Set(created.map((job) => job.transferId)),
            totalCount: created.length,
            successfulJobs: [],
            cancelledCount: 0,
            type: "download",
            targetPath: localPath,
            undoablePaths: new Set(operations.filter((operation) => !existingNames.has(operation.localPath.split(/[\\\\/]/).pop() ?? operation.localPath)).map((operation) => operation.localPath)),
            settled: false
          };
          for (const job of created) pendingTransferBatchesRef.current.set(job.transferId, batch);
        }

        store.getState().recordOperation(
          operations.map((operation) => `sftpTransferStart(download: "${operation.remotePath}" -> "${operation.localPath}")`).join("; "),
          t("Submitted {count} transfer task(s)").replace("{count}", String(created.length)),
          true
        );

        const current = transferStore.getState().transfers;
        transferStore.getState().setTransfers(mergeTransfers(current, created));
        store.getState().setLocalPath(localPath);
        store.getState().setError("local", null);
        void refreshTransfers();
      } catch (error) {
        const message = toErrorMessage(error, "Failed to start download");
        store.getState().recordOperation(`sftpTransferStart(download: ${remotePaths.join(", ")})`, message, false);
        store.getState().setError("local", message);
        toast.error(message);
      }
    },
    [askConflictBatch, host, sftpSessionId, store, t]
  );

  const handleRename = useCallback(
    (path: string) => {
      const oldName = path.split("/").pop() ?? "";
      setRenameDialog({ open: true, path, oldName });
    },
    []
  );

  const handleRenameConfirm = useCallback(
    async (newName: string) => {
      const { path, oldName } = renameDialog;
      setRenameDialog({ open: false, path: "", oldName: "" });

      if (newName === oldName) return;

      const parentPath = getParentPath(path);
      const newPath = joinRemotePath(parentPath, newName);

      try {
        await host.sftp.rename({
          sftpSessionId,
          oldPath: path,
          newPath
        });

        store.getState().recordOperation(`sftpRename(oldPath: "${path}", newPath: "${newPath}")`, t("Succeeded"), true, "Rename", { type: "path-change", pane: "remote", changes: [{ from: path, to: newPath }] });
        await refreshRemoteDirectory();
      } catch (error) {
        store.getState().recordOperation(`sftpRename(oldPath: "${path}", newName: "${newName}")`, toErrorMessage(error, "Failed to rename"), false);
        throw error;
      }
    },
    [host, renameDialog, refreshRemoteDirectory, sftpSessionId, store, t]
  );

  const handleDelete = useCallback(
    (paths: string[]) => {
      if (paths.length === 0) return;
      setDeleteDialog({ open: true, paths });
    },
    []
  );

  const handleDeleteConfirm = useCallback(async (mode: "physical" | "backup") => {
    const { paths } = deleteDialog;
    setDeleteDialog({ open: false, paths: [] });

    operationCancelRef.current = false;
    const operationId = globalThis.crypto.randomUUID();
    if (mode === "backup") backupDeleteOperationRef.current = operationId;
    setOperationProgress({ label: mode === "backup" ? t("Creating recovery archive before deletion") : t("Deleting remote files"), current: 0, total: paths.length, pane: "remote", indeterminate: mode === "backup" });
    try {
      if (mode === "physical") {
        let current = 0;
        for (const path of paths) {
          if (operationCancelRef.current) break;
          await host.sftp.delete({ sftpSessionId, path, recursive: true });
          current += 1;
          setOperationProgress({ label: t("Deleting remote files"), current, total: paths.length, pane: "remote" });
        }
        const cancelled = operationCancelRef.current;
        store.getState().recordOperation(`sftpDelete(paths: ${JSON.stringify(paths.slice(0, current))})`, cancelled ? t("Delete cancelled") : t("Succeeded"), current > 0 || !cancelled, "Delete");
        toast[cancelled ? "message" : "success"](t(cancelled ? "Delete cancelled" : "Delete completed"));
        setOperationProgress(null);
        await refreshRemoteDirectory();
        return;
      }
      const response = await host.sftp.deleteWithBackup({ sftpSessionId, operationId, paths });
      const deletedPaths = response.deletedPaths;
      const failedPaths = response.failedPaths;
      store.getState().recordOperation(
        `sftpDeleteWithBackup(paths: ${JSON.stringify(paths)})`,
        response.cancelled
          ? `${t("Delete cancelled")}; ${t("Deleted")}: ${deletedPaths.length}`
          : failedPaths.length
            ? `${t("Deleted")}: ${deletedPaths.length}; ${t("Failed")}: ${failedPaths.length}`
            : t("Succeeded"),
        !response.cancelled && failedPaths.length === 0,
        "Delete",
        deletedPaths.length ? { type: "remote-delete", backupId: response.backupId, paths: deletedPaths, expiresAt: response.expiresAt } : undefined
      );
      if (response.cancelled) toast.message(t("Delete cancelled"));
      else if (failedPaths.length > 0) toast.error(`${t("Failed to delete")}: ${failedPaths.length}`);
      else toast.success(t("Delete completed"));
    } catch (error) {
      store.getState().recordOperation(`sftpDeleteWithBackup(paths: ${JSON.stringify(paths)})`, toErrorMessage(error, mode === "backup" ? "Failed to archive before delete" : "Failed to delete"), false, "Delete");
      toast.error(toErrorMessage(error, t("Failed to delete")));
    }

    backupDeleteOperationRef.current = null;
    setOperationProgress(null);
    await refreshRemoteDirectory();
  }, [deleteDialog, host, refreshRemoteDirectory, sftpSessionId, store, t]);

  const handleMkdir = useCallback(() => {
    setMkdirDialog(true);
  }, []);

  const handleMkdirConfirm = useCallback(
    async (name: string) => {
      setMkdirDialog(false);

      const nextPath = joinRemotePath(remotePath, name);
      try {
        await host.sftp.mkdir({
          sftpSessionId,
          path: nextPath
        });
        store.getState().recordOperation(`sftpMkdir(path: "${nextPath}")`, t("Succeeded"), true);
      } catch (error) {
        store.getState().recordOperation(`sftpMkdir(path: "${nextPath}")`, toErrorMessage(error, "Failed to create folder"), false);
        throw error;
      }

      await refreshRemoteDirectory();
    },
    [host, refreshRemoteDirectory, remotePath, sftpSessionId, store, t]
  );

  const handleBookmark = useCallback(
    (path: string) => {
      if (!hostId) return;
      const defaultName = path.split("/").pop() || path;
      setBookmarkDialog({ open: true, path, defaultName });
    },
    [hostId]
  );

  const handleBookmarkConfirm = useCallback(
    async (name: string) => {
      const { path } = bookmarkDialog;
      setBookmarkDialog({ open: false, path: "", defaultName: "" });

      await host.sftp.bookmarksUpsert({
        hostId,
        name,
        remotePath: path
      });
    },
    [bookmarkDialog, host, hostId]
  );

  const closePropertiesDialog = useCallback(() => {
    propertiesRequestIdRef.current += 1;
    setPropertiesDialog({
      open: false,
      path: "",
      entry: null,
      isLoading: false,
      error: null
    });
  }, []);

  const handleProperties = useCallback(
    async (path: string) => {
      const requestId = propertiesRequestIdRef.current + 1;
      propertiesRequestIdRef.current = requestId;

      setPropertiesDialog({
        open: true,
        path,
        entry: null,
        isLoading: true,
        error: null
      });

      try {
        if (!host.isAvailable()) {
          throw new Error("SFTP stat API is unavailable in preload bridge");
        }

        const entry = await host.sftp.stat({ sftpSessionId, path });
        if (!entry) {
          setPropertiesDialog({
            open: true,
            path,
            entry: null,
            isLoading: false,
            error: t("The item no longer exists or was moved. Refresh the directory and try again.")
          });
          return;
        }
        if (propertiesRequestIdRef.current !== requestId) {
          return;
        }

        setPropertiesDialog({
          open: true,
          path,
          entry,
          isLoading: false,
          error: null
        });
      } catch (statError) {
        if (propertiesRequestIdRef.current !== requestId) {
          return;
        }

        const message =
          statError instanceof Error ? statError.message : "Failed to load file details";
        setPropertiesDialog({
          open: true,
          path,
          entry: null,
          isLoading: false,
          error: message
        });
      }
    },
    [host, sftpSessionId, t]
  );

  const handleApplyPermissions = useCallback(
    async (permissions: number) => {
      const path = propertiesDialog.path;
      if (!path) {
        throw new Error("No file selected");
      }

      if (!host.isAvailable()) {
        throw new Error("SFTP chmod/stat APIs are unavailable in preload bridge");
      }

      try {
        await host.sftp.chmod({
          sftpSessionId,
          path,
          permissions
        });
        store.getState().recordOperation(`sftpChmod(path: "${path}", mode: ${permissions.toString(8)})`, t("Succeeded"), true);
      } catch (error) {
        store.getState().recordOperation(`sftpChmod(path: "${path}", mode: ${permissions.toString(8)})`, toErrorMessage(error, "Failed to change permissions"), false);
        throw error;
      }

      const refreshed = await host.sftp.stat({ sftpSessionId, path });
      if (!refreshed) {
        throw new Error("Failed to refresh file details after permission update");
      }

      setPropertiesDialog((previous) => {
        if (!previous.open || previous.path !== path) {
          return previous;
        }

        return {
          ...previous,
          entry: refreshed,
          error: null
        };
      });

      await refreshRemoteDirectory();
    },
    [host, propertiesDialog.path, refreshRemoteDirectory, sftpSessionId, store, t]
  );

  const handleFilterChange = useCallback(
    (text: string) => {
      setFilterText(activePane, text);
    },
    [activePane, setFilterText]
  );

  const handleRefresh = useCallback(async () => {
    const state = store.getState();
    if (state.activePane === "remote") {
      await refreshRemoteDirectory();
    } else {
      const currentLocalPath = state.localPath;
      if (currentLocalPath) {
        try {
          const response = await host.files.list({ path: currentLocalPath });
          store.getState().setLocalEntries(response?.entries ?? []);
        } catch {
          // ignore
        }
      }
    }
  }, [host, refreshRemoteDirectory, store]);

  const handleCopy = useCallback((paths: string[]) => {
    if (paths.length === 0) return;
    setFileClipboard({ source: store.getState().activePane, paths, cut: false });
    toast.success(t("Copied {count} item(s)").replace("{count}", String(paths.length)));
    store.getState().recordOperation(`clipboardCopy(count: ${paths.length})`, t("Succeeded"), true, "Copy");
  }, [store, t]);

  const handleCut = useCallback((paths: string[]) => {
    if (paths.length === 0) return;
    setFileClipboard({ source: store.getState().activePane, paths, cut: true });
    toast.message(t("Cut {count} item(s)").replace("{count}", String(paths.length)));
  }, [store, t]);

  const handleMove = useCallback(async (paths: string[], targetDirectory: string, pane: "local" | "remote") => {
    const operations = paths.map((source) => {
      const name = source.split(/[\\/]/).filter(Boolean).at(-1) ?? source;
      const destination = pane === "remote" ? joinRemotePath(targetDirectory, name) : joinLocalPath(targetDirectory, name);
      return { source, destination };
    }).filter(({ source, destination }) => {
      const sourceNormalized = source.replace(/[\\]+/g, "/").replace(/\/+$/, "");
      const destinationNormalized = destination.replace(/[\\]+/g, "/").replace(/\/+$/, "");
      return sourceNormalized !== destinationNormalized && !destinationNormalized.startsWith(`${sourceNormalized}/`);
    });
    if (operations.length === 0) return;
    const conflictCandidates: TransferConflictCandidate[] = [];
    const existingByDestination = new Map<string, boolean>();
    for (const operation of operations) {
      try {
        if (pane === "remote") {
          if (await host.sftp.stat({ sftpSessionId, path: operation.destination })) {
            existingByDestination.set(operation.destination, true);
            conflictCandidates.push({ id: operation.destination, source: operation.source, destination: operation.destination });
            continue;
          }
          existingByDestination.set(operation.destination, false);
          continue;
        }
        else await host.files.stat({ path: operation.destination });
        existingByDestination.set(operation.destination, true);
        conflictCandidates.push({ id: operation.destination, source: operation.source, destination: operation.destination });
      } catch (error) {
        if (!isMissingPathError(error)) throw error;
        existingByDestination.set(operation.destination, false);
      }
    }
    const decisions = await askConflictBatch(conflictCandidates, t("Moving {count} items").replace("{count}", String(operations.length)));
    if (decisions == null) return;
    let completed = 0;
    let cancelled = false;
    let failed = false;
    operationCancelRef.current = false;
    setOperationDetailsExpanded(false);
    const moveLabel = t("Moving {count} items from {source} to {destination}")
      .replace("{count}", String(operations.length))
      .replace("{source}", operations[0]?.source ?? "")
      .replace("{destination}", targetDirectory);
    const moveDetails = operations.map(({ source, destination }) => ({ source, destination }));
    setOperationProgress({ label: moveLabel, current: 0, total: operations.length, sourcePath: operations[0]?.source, destinationPath: targetDirectory, pane, details: moveDetails });
    try {
      for (const { source, destination } of operations) {
        if (operationCancelRef.current) { cancelled = true; break; }
        const name = source.split(/[\\/]/).filter(Boolean).at(-1) ?? source;
        const exists = existingByDestination.get(destination) === true;
        let existingIsDirectory = false;
        let existsNow = false;
        try {
          if (pane === "remote") existingIsDirectory = Boolean((await host.sftp.stat({ sftpSessionId, path: destination }))?.isDirectory);
          else existingIsDirectory = Boolean((await host.files.stat({ path: destination })).isDirectory);
          existsNow = true;
        } catch (error) {
          if (!isMissingPathError(error)) throw error;
        }
        if (existsNow && !exists) throw new Error(`Destination appeared after conflict check: ${destination}`);
        let nextDestination = destination;
        let backupPath: string | null = null;
        if (exists && existsNow) {
          const resolution = decisions[destination];
          if (resolution === "skip") {
            completed += 1;
            setOperationProgress({ label: moveLabel, current: completed, total: operations.length, sourcePath: operations[0]?.source, destinationPath: targetDirectory, pane, details: moveDetails });
            continue;
          }
          if (resolution === "overwrite") {
            const backupName = `.${name}.hypershell-backup-${globalThis.crypto.randomUUID()}`;
            backupPath = pane === "remote" ? joinRemotePath(targetDirectory, backupName) : joinLocalPath(targetDirectory, backupName);
            if (pane === "remote") await host.sftp.rename({ sftpSessionId, oldPath: destination, newPath: backupPath });
            else await host.files.rename({ oldPath: destination, newPath: backupPath });
          }
          if (resolution === "rename") {
            let attempt = 1;
            do {
              const suffix = attempt === 1 ? " - 副本" : ` - 副本 (${attempt})`;
              nextDestination = pane === "remote" ? joinRemotePath(targetDirectory, `${name}${suffix}`) : joinLocalPath(targetDirectory, `${name}${suffix}`);
              try {
                if (pane === "remote") {
                  if (!(await host.sftp.stat({ sftpSessionId, path: nextDestination }))) break;
                }
                else await host.files.stat({ path: nextDestination });
                attempt += 1;
              } catch { break; }
            } while (attempt < 1000);
          }
        }
        try {
          if (pane === "remote") await host.sftp.rename({ sftpSessionId, oldPath: source, newPath: nextDestination });
          else await host.files.rename({ oldPath: source, newPath: nextDestination });
        } catch (error) {
          if (backupPath) {
            if (pane === "remote") await host.sftp.rename({ sftpSessionId, oldPath: backupPath, newPath: destination });
            else await host.files.rename({ oldPath: backupPath, newPath: destination });
          }
          throw error;
        }
        if (backupPath) {
          try {
            if (pane === "remote") await host.sftp.delete({ sftpSessionId, path: backupPath, recursive: existingIsDirectory });
            else await host.files.trash({ path: backupPath });
          } catch { /* The replacement succeeded; leave a recoverable backup if cleanup fails. */ }
        }
        completed += 1;
        setOperationProgress({ label: moveLabel, current: completed, total: operations.length, sourcePath: operations[0]?.source, destinationPath: targetDirectory, pane, details: moveDetails });
      }
      if (pane === "remote") {
        await refreshRemoteDirectory();
        store.getState().setRemotePath(targetDirectory);
      } else {
        await refreshLocalDirectory();
        store.getState().setLocalPath(targetDirectory);
      }
      toast[(cancelled ? "message" : "success")](t(cancelled ? "Move cancelled" : "Move completed"));
    } catch (error) {
      failed = true;
      toast.error(toErrorMessage(error, t("Failed to move")));
      finishOperationProgress(false, completed, operations.length);
      return;
    } finally {
      finishOperationProgress(!failed, completed, operations.length);
    }
  }, [askConflictBatch, finishOperationProgress, host, refreshLocalDirectory, refreshRemoteDirectory, sftpSessionId, store, t]);

  const handlePaste = useCallback(async (targetOverride?: string) => {
    if (!fileClipboard) return;
    const targetDirectory = targetOverride ?? (activePane === "local" ? store.getState().localPath : store.getState().remotePath);
    try {
      if (fileClipboard.source !== activePane) {
        if (fileClipboard.cut) {
          toast.error(t("Cut and paste between panes is not supported; drag to transfer files"));
          return;
        }
        if (fileClipboard.source === "local") await handleUpload(fileClipboard.paths, targetDirectory);
        else await handleDownload(fileClipboard.paths, targetDirectory);
        return;
      }

      if (fileClipboard.cut) {
        await handleMove(fileClipboard.paths, targetDirectory, activePane);
        setFileClipboard(null);
        return;
      }

      const destinations: string[] = [];
      const copyOperations = fileClipboard.paths.map((sourcePath) => {
        const name = sourcePath.split(/[\\/]/).filter(Boolean).at(-1) ?? sourcePath;
        const destination = activePane === "local" ? joinLocalPath(targetDirectory, name) : joinRemotePath(targetDirectory, name);
        return { sourcePath, name, destination };
      });
      const copyConflicts: TransferConflictCandidate[] = [];
      const copyExisting = new Set<string>();
      for (const operation of copyOperations) {
        try {
          if (activePane === "local") await host.files.stat({ path: operation.destination });
          else if (await host.sftp.stat({ sftpSessionId, path: operation.destination })) {
            copyExisting.add(operation.destination);
            copyConflicts.push({ id: operation.destination, source: operation.sourcePath, destination: operation.destination });
            continue;
          }
          copyExisting.add(operation.destination);
          copyConflicts.push({ id: operation.destination, source: operation.sourcePath, destination: operation.destination });
        } catch (error) {
          if (!isMissingPathError(error)) throw error;
        }
      }
      const copyDecisions = await askConflictBatch(copyConflicts, t("Copying {count} items").replace("{count}", String(copyOperations.length)));
      if (copyDecisions == null) return;
      if (operationProgressCloseTimerRef.current != null) {
        window.clearTimeout(operationProgressCloseTimerRef.current);
        operationProgressCloseTimerRef.current = null;
      }
      operationCancelRef.current = false;
      setOperationDetailsExpanded(false);
      const copyLabel = t("Copying {count} items from {source} to {destination}")
        .replace("{count}", String(copyOperations.length))
        .replace("{source}", getParentPath(copyOperations[0]?.sourcePath ?? ""))
        .replace("{destination}", targetDirectory);
      const copyDetails = copyOperations.map(({ sourcePath, destination }) => ({ source: sourcePath, destination }));
      setOperationProgress({
        label: copyLabel,
        current: 0,
        total: copyOperations.length,
        sourcePath: getParentPath(copyOperations[0]?.sourcePath ?? ""),
        destinationPath: targetDirectory,
        pane: activePane,
        details: copyDetails
      });
      let copyCancelled = false;
      let copyCompleted = 0;
      for (const [index, { sourcePath, name, destination }] of copyOperations.entries()) {
        if (operationCancelRef.current) { copyCancelled = true; break; }
        let nextDestination = destination;
        let backupPath: string | null = null;
        let preserveBackup = false;
        let existingIsDirectory = false;
        let destinationExistsNow = false;
        try {
          if (activePane === "local") existingIsDirectory = Boolean((await host.files.stat({ path: destination })).isDirectory);
          else existingIsDirectory = Boolean((await host.sftp.stat({ sftpSessionId, path: destination }))?.isDirectory);
          destinationExistsNow = true;
        } catch (error) {
          if (!isMissingPathError(error)) throw error;
        }
        if (destinationExistsNow && !copyExisting.has(destination)) {
          throw new Error(`Destination appeared after conflict check: ${destination}`);
        }
        if (destinationExistsNow) {
          const resolution = copyDecisions[destination];
          if (resolution === "skip") {
            copyCompleted += 1;
            setOperationProgress({ label: copyLabel, current: copyCompleted, total: copyOperations.length, sourcePath: getParentPath(copyOperations[0]?.sourcePath ?? ""), destinationPath: targetDirectory, pane: activePane, details: copyDetails });
            continue;
          }
          if (resolution === "overwrite") {
            const backupName = `.${name}.hypershell-backup-${globalThis.crypto.randomUUID()}`;
            backupPath = activePane === "remote" ? joinRemotePath(targetDirectory, backupName) : joinLocalPath(targetDirectory, backupName);
            if (activePane === "remote") await host.sftp.rename({ sftpSessionId, oldPath: destination, newPath: backupPath });
            else await host.files.rename({ oldPath: destination, newPath: backupPath });
          }
          if (resolution === "rename") {
            if (activePane === "local") {
              const backupName = `.${name}.hypershell-copy-source-${globalThis.crypto.randomUUID()}`;
              backupPath = joinLocalPath(targetDirectory, backupName);
              preserveBackup = true;
              await host.files.rename({ oldPath: destination, newPath: backupPath });
            }
            let attempt = 1;
            do {
              const suffix = attempt === 1 ? " - 副本" : ` - 副本 (${attempt})`;
              nextDestination = activePane === "local" ? joinLocalPath(targetDirectory, `${name}${suffix}`) : joinRemotePath(targetDirectory, `${name}${suffix}`);
              try {
                if (activePane === "local") await host.files.stat({ path: nextDestination });
                else if (!(await host.sftp.stat({ sftpSessionId, path: nextDestination }))) break;
                attempt += 1;
              } catch { break; }
            } while (attempt < 1000);
          }
        }
        const nextName = nextDestination.split(/[\\/]/).filter(Boolean).at(-1) ?? name;
        const copyTargetDirectory = targetDirectory;
        try {
          if (activePane === "local") {
            await host.files.copy({ paths: [sourcePath], targetDirectory: copyTargetDirectory });
            if (nextDestination !== destination) await host.files.rename({ oldPath: destination, newPath: nextDestination });
          } else {
            await host.sftp.copy({ sftpSessionId, paths: [sourcePath], targetDirectory: copyTargetDirectory, targetNames: [nextName] });
          }
        } catch (error) {
          if (backupPath) {
            try {
              if (activePane === "remote") {
                try { await host.sftp.delete({ sftpSessionId, path: destination, recursive: existingIsDirectory }); } catch { /* no partial destination */ }
                await host.sftp.rename({ sftpSessionId, oldPath: backupPath, newPath: destination });
              } else {
                try { await host.files.trash({ path: destination }); } catch { /* no partial destination */ }
                await host.files.rename({ oldPath: backupPath, newPath: destination });
              }
            } catch { /* Preserve the original copy error; the backup path remains recoverable. */ }
          }
          throw error;
        }
        if (backupPath) {
          if (preserveBackup) {
            await host.files.rename({ oldPath: backupPath, newPath: destination });
          } else {
            try {
              if (activePane === "remote") await host.sftp.delete({ sftpSessionId, path: backupPath, recursive: existingIsDirectory });
              else await host.files.trash({ path: backupPath });
            } catch { /* The copy succeeded; leave a recoverable backup if cleanup fails. */ }
          }
        }
        destinations.push(nextDestination);
        copyCompleted = index + 1;
        setOperationProgress({ label: copyLabel, current: copyCompleted, total: copyOperations.length, sourcePath: getParentPath(copyOperations[0]?.sourcePath ?? ""), destinationPath: targetDirectory, pane: activePane, details: copyDetails });
        store.getState().recordOperation(`copy(source: "${sourcePath}", destination: "${nextDestination}")`, t("Succeeded"), true, "Copy", {
          type: activePane === "local" ? "local-created" : "remote-created", paths: [nextDestination]
        });
      }

      if (activePane === "local") {
        const response = await host.files.list({ path: targetDirectory });
        store.getState().setLocalEntries(response?.entries ?? []);
        store.getState().setLocalPath(targetDirectory);
        store.getState().setLocalSelection(new Set(destinations));
      } else {
        await refreshRemoteDirectory();
        store.getState().setRemotePath(targetDirectory);
        store.getState().setRemoteSelection(new Set(destinations));
      }
      if (fileClipboard.cut) setFileClipboard(null);
      store.getState().recordOperation(`${fileClipboard.cut ? "cut" : "copy"}Paste(count: ${destinations.length})`, t("Succeeded"), true, fileClipboard.cut ? "Move" : "Copy");
      toast[copyCancelled ? "message" : "success"](t(copyCancelled ? "Copy cancelled" : "Copy completed"));
      finishOperationProgress(!copyCancelled && copyCompleted === copyOperations.length, copyCompleted, copyOperations.length);
    } catch (error) {
      toast.error(toErrorMessage(error, t("Paste failed")));
      finishOperationProgress(false, 0, 0);
    }
  }, [activePane, askConflictBatch, fileClipboard, finishOperationProgress, handleDownload, handleMove, handleUpload, host, refreshRemoteDirectory, sftpSessionId, store, t]);

  const handleUndo = useCallback((logId?: string) => {
    if (undoInProgressRef.current) return;
    const availableActions = store.getState().undoActions;
    const action = logId
      ? availableActions.find((candidate) => candidate.id === logId)
      : availableActions.at(-1);
    if (!action) {
      if (!logId) toast.message(t("Nothing to undo"));
      return;
    }

    undoInProgressRef.current = true;
    setUndoingLogId(action.id);
    setIsUndoing(true);
    const persistUndoStatus = (status: "undoneAt") => {
      const state = store.getState();
      const originalLog = state.operationLogs.find((log) => log.id === action.id);
      if (!originalLog?.undoData) return;
      const updatedLog = {
        ...originalLog,
        undoData: {
          ...originalLog.undoData,
          [status]: Date.now()
        }
      };
      state.setOperationLogs(state.operationLogs.map((log) => log.id === action.id ? updatedLog : log));
      void host.sftp.operationLogAppend({
        hostId,
        log: { ...updatedLog, operation: updatedLog.operation ?? "Command" }
      }).catch((error) => {
        toast.error(toErrorMessage(error, t("Failed to save undo status")));
      });
    };

    void action.undo().then(() => {
      store.getState().removeUndo(action.id);
      persistUndoStatus("undoneAt");
      toast.success(t("Undid {operation}").replace("{operation}", t(action.operation)));
    }).catch((error) => {
      const message = toErrorMessage(error, t("Undo failed"));
      // Keep failed actions available: transient errors (e.g. a dropped connection)
      // should not permanently consume an undo. Save the error for diagnostics.
      const state = store.getState();
      const originalLog = state.operationLogs.find((log) => log.id === action.id);
      if (originalLog?.undoData) {
        const updatedLog = { ...originalLog, undoData: { ...originalLog.undoData, undoError: message, undoErrorAt: Date.now() } };
        state.setOperationLogs(state.operationLogs.map((log) => log.id === action.id ? updatedLog : log));
        void host.sftp.operationLogAppend({ hostId, log: { ...updatedLog, operation: updatedLog.operation ?? "Command" } }).catch(() => {});
      }
      toast.error(message);
    }).finally(() => {
      undoInProgressRef.current = false;
      setUndoingLogId(null);
      setIsUndoing(false);
    });
  }, [host, hostId, store, t]);

  useEffect(() => {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.key.toLowerCase() !== "z") return;
      const target = event.target;
      if (target instanceof HTMLElement && target.closest("input, textarea, select, [contenteditable='true']")) return;

      event.preventDefault();
      handleUndo();
    };

    window.addEventListener("keydown", handleKeyDown);
    return () => {
      window.removeEventListener("keydown", handleKeyDown);
    };
  }, [handleCut, handleUndo, store]);

  const handleDisconnect = useCallback(async () => {
    await host.remoteFiles.disconnect(sftpSessionId);
    onClose();
  }, [host, onClose, sftpSessionId]);

  const operationProgressStyle = (() => {
    if (!operationProgress || !rootRef.current) return undefined;
    const rootBounds = rootRef.current.getBoundingClientRect();
    const pane = operationProgress.pane
      ? rootRef.current.querySelector<HTMLElement>(`[data-sftp-pane="${operationProgress.pane}"]`)
      : null;
    const bounds = pane?.getBoundingClientRect() ?? rootBounds;
    return {
      left: `${bounds.left - rootBounds.left + bounds.width / 2}px`,
      top: `${bounds.top - rootBounds.top + bounds.height / 2}px`,
      width: `${Math.max(220, Math.min(450, bounds.width - 32))}px`,
      transform: "translate(-50%, -50%)"
    };
  })();
  const visibleOperationLabel = operationProgress?.sourcePath && operationProgress.destinationPath
    ? operationProgress.label
        .replace(operationProgress.sourcePath, compactPath(operationProgress.sourcePath))
        .replace(operationProgress.destinationPath, compactPath(operationProgress.destinationPath))
    : operationProgress?.label;
  const cancelOperationProgress = () => {
    operationCancelRef.current = true;
    const operationId = backupDeleteOperationRef.current;
    if (operationProgress?.indeterminate && operationId) {
      void host.sftp.deleteWithBackupCancel({ operationId }).catch((error) => {
        toast.error(toErrorMessage(error, t("Failed to cancel delete")));
      });
    }
  };

  return (
    <div ref={rootRef} className="relative flex h-full min-h-0 flex-col">
      <SftpToolbar
        store={store}
        singlePane={singlePane}
        onTogglePaneMode={() => setSinglePane((value) => {
          if (!value) store.getState().setActivePane("remote");
          return !value;
        })}
        hostId={hostId}
        onDisconnect={() => { void handleDisconnect(); }}
        canUndo={undoActions.length > 0 && !isUndoing}
        onUndo={handleUndo}
        filterText={filterText}
        onFilterChange={handleFilterChange}
        filterMatchCount={filterMatchCount}
        filterTotalCount={filterTotalCount}
        filterInputRef={filterInputRef}
        filterCaseSensitive={filterCaseSensitive}
        filterRegex={filterRegex}
        onToggleCaseSensitive={() => setFilterCaseSensitive(!filterCaseSensitive)}
        onToggleRegex={() => setFilterRegex(!filterRegex)}
        onOpenPanel={openToolPanel}
        activePanel={activeToolPanel}
        canCopy={(activePane === "local" ? localSelection : remoteSelection).size > 0}
        canPaste={Boolean(fileClipboard)}
        onCopySelected={() => handleCopy(Array.from(activePane === "local" ? localSelection : remoteSelection))}
        onCutSelected={() => handleCut(Array.from(activePane === "local" ? localSelection : remoteSelection))}
        onPaste={(targetDirectory) => { void handlePaste(targetDirectory); }}
      />

      {isActive && (
        <Suspense fallback={null}>
          <SftpDualPane
            store={store}
            singlePane={singlePane}
            onUpload={(localPaths, remoteTargetPath) => { void handleUpload(localPaths, remoteTargetPath); }}
            onDownload={(remotePaths, localTargetPath) => { void handleDownload(remotePaths, localTargetPath); }}
            onEdit={(remotePath: string) => {
              void host.editor.open({
                pluginId: "sftp",
                windowKey: sftpSessionId,
                context: { sftpSessionId },
                payload: { remotePath },
              });
            }}
            onExtract={(archivePath) => {
              void host.sftp.extractArchive({ sftpSessionId, archivePath }).then(async () => {
                store.getState().recordOperation(`extractArchive(path: "${archivePath}")`, t("Succeeded"), true, "Extract");
                toast.success(t("Extraction completed"));
                await refreshRemoteDirectory();
              }).catch((error) => {
                store.getState().recordOperation(`extractArchive(path: "${archivePath}")`, toErrorMessage(error, "Extraction failed"), false, "Extract");
                toast.error(toErrorMessage(error, t("Extraction failed")));
              });
            }}
            onProperties={(entryPath) => { void handleProperties(entryPath); }}
            onRename={handleRename}
            onDelete={handleDelete}
            onMkdir={handleMkdir}
            onBookmark={handleBookmark}
            onRefresh={() => { void handleRefresh(); }}
            onCopy={handleCopy}
            onCut={handleCut}
            onPaste={(targetDirectory) => { void handlePaste(targetDirectory); }}
            onMove={(paths, target, pane) => { void handleMove(paths, target, pane); }}
            onOpenTerminal={openTab ? (path) => {
              const sessionId = `ssh-${hostId}-${Date.now()}`;
              openTab({
                tabKey: sessionId,
                sessionId,
                title: hostName || `SSH: ${hostId}`,
                transport: "ssh",
                profileId: hostId,
                hostId,
                type: "terminal",
                preopened: false,
                pluginData: { sftpWorkingDirectory: path },
              });
            } : undefined}
            canPaste={Boolean(fileClipboard)}
            filterInputRef={filterInputRef}
          />
        </Suspense>
      )}

      {activeToolPanel && (
        <>
          <PaneResizeHandle
            direction="vertical"
            onResize={(delta: number) => {
              const availableHeight = rootRef.current?.clientHeight ?? 720;
              setBottomPanelHeight((height) => Math.max(144, Math.min(availableHeight - 200, height - delta)));
            }}
            onResizeEnd={() => {}}
            className="z-10 w-full"
            style={{ cursor: "row-resize" }}
          />
          <Suspense fallback={null}>
            <SftpBottomPanel
              panels={toolPanels}
              activePanel={activeToolPanel}
              onActivatePanel={setActiveToolPanel}
              onClosePanel={closeToolPanel}
              onCloseAll={closeAllToolPanels}
              store={store}
              hostId={hostId}
              sftpSessionId={sftpSessionId}
              localPath={store.getState().localPath}
              remotePath={remotePath}
              height={bottomPanelHeight}
              onUndo={(logId) => handleUndo(logId)}
              undoingLogId={undoingLogId}
              onBookmarkSelect={(path) => store.getState().setRemotePath(path)}
            />
          </Suspense>
        </>
      )}

      <SftpPropertiesDialog
        open={propertiesDialog.open}
        path={propertiesDialog.path}
        entry={propertiesDialog.entry}
        isLoading={propertiesDialog.isLoading}
        error={propertiesDialog.error}
        onApplyPermissions={handleApplyPermissions}
        onClose={closePropertiesDialog}
      />

      {operationProgress && (
        <div className="pointer-events-none absolute inset-0 z-[120]" role="presentation">
          <section role="status" aria-label={operationProgress.label} style={operationProgressStyle} className="pointer-events-auto absolute max-w-[calc(100%-2rem)] overflow-hidden rounded-lg border border-border-bright bg-base-900 text-text-primary shadow-2xl">
            <div className="flex items-start justify-between gap-3 border-b border-border-bright bg-base-800 px-4 py-3">
              <div className="min-w-0">
                <h2 className="truncate text-xs font-semibold">{t("Completed {percent}%").replace("{percent}", String(operationProgress.total ? Math.round(operationProgress.current / operationProgress.total * 100) : 0))}</h2>
                <p className="mt-1 truncate text-[11px] text-text-secondary" title={operationProgress.label}>{visibleOperationLabel}</p>
              </div>
              {operationProgress.current < operationProgress.total || operationProgress.indeterminate ? (
                <button type="button" aria-label={t("Cancel operation")} title={t("Cancel operation")} className="flex size-7 shrink-0 items-center justify-center rounded border border-border-bright text-sm text-text-secondary transition-colors hover:border-danger hover:text-danger" onClick={cancelOperationProgress}>×</button>
              ) : null}
            </div>
            <div className="px-4 py-3">
              <div className="mb-1 flex items-center justify-between text-xs">
                <span>{t("Completed {percent}%").replace("{percent}", String(operationProgress.total ? Math.round(operationProgress.current / operationProgress.total * 100) : 0))}</span>
                <span className="text-text-secondary">{t("{finished} of {total} items").replace("{finished}", String(operationProgress.current)).replace("{total}", String(operationProgress.total))}</span>
              </div>
              <div className="h-2 overflow-hidden rounded-sm bg-base-700" role="progressbar" aria-valuemin={0} aria-valuemax={operationProgress.total} aria-valuenow={operationProgress.current} aria-label={operationProgress.label}>
                <div className={`h-full bg-sky-500 transition-all ${operationProgress.indeterminate ? "w-1/3 animate-pulse" : ""}`} style={operationProgress.indeterminate ? undefined : { width: `${operationProgress.total ? Math.min(100, operationProgress.current / operationProgress.total * 100) : 0}%` }} />
              </div>
              {operationProgress.details ? (
                <>
                  <button type="button" aria-expanded={operationDetailsExpanded} onClick={() => setOperationDetailsExpanded((expanded) => !expanded)} className="mt-2 text-xs text-text-secondary hover:text-text-primary">{operationDetailsExpanded ? "⌄" : "›"} {t("Details")}</button>
                  {operationDetailsExpanded ? <div className="mt-2 max-h-48 space-y-2 overflow-y-auto border-t border-border-bright pt-2 text-[10px] text-text-secondary">
                    {operationProgress.details.map((detail) => <div key={`${detail.source}:${detail.destination}`} className="grid grid-cols-[1fr_auto_1fr] gap-2"><span className="truncate" title={detail.source}>{compactPath(detail.source)}</span><span>→</span><span className="truncate" title={detail.destination}>{compactPath(detail.destination)}</span></div>)}
                  </div> : null}
                </>
              ) : null}
            </div>
          </section>
        </div>
      )}

      {conflictBatch ? (
        <TransferConflictDialog
          candidates={conflictBatch.candidates}
          direction={conflictBatch.direction}
          onCancel={() => finishConflictBatch(null)}
          onResolve={(choices) => finishConflictBatch(choices)}
        />
      ) : null}

      <PromptDialog
        open={renameDialog.open}
        title={t("Rename")}
        label={t("Enter a new name:")}
        defaultValue={renameDialog.oldName}
        confirmLabel={t("Rename")}
        onConfirm={(newName: string) => { void handleRenameConfirm(newName); }}
        onCancel={() => setRenameDialog({ open: false, path: "", oldName: "" })}
      />

      {deleteDialog.open && (
        <div className="fixed inset-0 z-[100] flex items-center justify-center bg-black/50 p-4" role="presentation">
          <section role="dialog" aria-modal="true" aria-labelledby="sftp-delete-title" className="w-full max-w-lg rounded-xl border border-border-bright bg-base-800 p-5 text-text-primary shadow-2xl">
            <h2 id="sftp-delete-title" className="text-base font-semibold">{t("Delete")}</h2>
            <p className="mt-2 text-sm text-text-secondary">{t("Delete {count} item(s)?").replace("{count}", String(deleteDialog.paths.length))}</p>
            <p className="mt-1 text-xs leading-5 text-text-muted">{t("Choose whether to create a recovery backup before deleting.")}</p>
            <div className="mt-5 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
              <button type="button" className="rounded-md border border-border-bright px-3 py-2 text-sm text-text-primary hover:bg-base-700" onClick={() => setDeleteDialog({ open: false, paths: [] })}>{t("Cancel")}</button>
              <button type="button" className="rounded-md border border-warning/60 px-3 py-2 text-sm text-text-primary hover:bg-warning/10" onClick={() => { void handleDeleteConfirm("backup"); }}>{t("Backup then delete")}</button>
              <button type="button" className="rounded-md bg-danger px-3 py-2 text-sm text-white hover:brightness-110" onClick={() => { void handleDeleteConfirm("physical"); }}>{t("Delete permanently")}</button>
            </div>
          </section>
        </div>
      )}

      <PromptDialog
        open={mkdirDialog}
        title={t("New Folder")}
        label={t("Folder name:")}
        placeholder="my-folder"
        confirmLabel={t("Create")}
        onConfirm={(name: string) => { void handleMkdirConfirm(name); }}
        onCancel={() => setMkdirDialog(false)}
      />

      <PromptDialog
        open={bookmarkDialog.open}
        title={t("Bookmark")}
        label={t("Bookmark name:")}
        defaultValue={bookmarkDialog.defaultName}
        confirmLabel={t("Save")}
        onConfirm={(name: string) => { void handleBookmarkConfirm(name); }}
        onCancel={() => setBookmarkDialog({ open: false, path: "", defaultName: "" })}
      />
    </div>
  );
}
