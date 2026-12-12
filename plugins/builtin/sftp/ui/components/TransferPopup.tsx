import { useCallback, useEffect, useMemo, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { useStore } from "zustand";
import { AnimatePresence, motion } from "framer-motion";
import { createPortal } from "react-dom";
import { toast } from "sonner";

import type { TransferJobStatus } from "@hypershell/plugin-api";
import { refreshTransfers } from "../transferEventCoordinator";
import { transferStore, type TransferStoreTransfer } from "../transferStore";
import { toErrorMessage } from "../utils/errorUtils";
import { compactPath, formatFileSize } from "../utils/fileUtils";
import { useSftpI18n, useSftpUiHost, SftpUiHostProvider } from "../hostServices";
import type { PluginUiHostServices } from "@hypershell/plugin-api";

const DRAG_MARGIN_PX = 8;
const AUTO_CLOSE_DELAY_MS = 900;

interface DragSession {
  pointerId: number;
  startClientX: number;
  startClientY: number;
  startOffsetX: number;
  startOffsetY: number;
  minOffsetX: number;
  maxOffsetX: number;
  minOffsetY: number;
  maxOffsetY: number;
}

function isRunningStatus(status: TransferJobStatus): boolean {
  return status === "queued" || status === "active" || status === "paused" || status === "interrupted";
}

function isTerminalStatus(status: TransferJobStatus): boolean {
  return status === "completed" || status === "failed";
}

function percentage(bytesTransferred: number, totalBytes: number): number {
  if (totalBytes <= 0) {
    return 0;
  }

  return Math.max(0, Math.min(100, (bytesTransferred / totalBytes) * 100));
}

function formatRate(bytesPerSecond: number, t: (key: string) => string): string {
  if (!Number.isFinite(bytesPerSecond) || bytesPerSecond <= 0) {
    return t("Calculating...");
  }

  return `${formatFileSize(bytesPerSecond)}/s`;
}

function formatEta(transfer: TransferStoreTransfer, t: (key: string) => string): string | null {
  if (transfer.totalBytes <= 0 || transfer.speed <= 0) {
    return null;
  }

  const remainingSeconds = Math.ceil(
    Math.max(0, transfer.totalBytes - transfer.bytesTransferred) / transfer.speed
  );
  if (!Number.isFinite(remainingSeconds) || remainingSeconds <= 0) {
    return t("Almost done");
  }

  if (remainingSeconds < 60) {
    return t("{count}s left").replace("{count}", String(remainingSeconds));
  }

  const minutes = Math.floor(remainingSeconds / 60);
  const seconds = remainingSeconds % 60;
  return seconds === 0
    ? t("{count}m left").replace("{count}", String(minutes))
    : t("{minutes}m {seconds}s left").replace("{minutes}", String(minutes)).replace("{seconds}", String(seconds));
}

function getTransferName(transfer: TransferStoreTransfer): string {
  const preferredPath = transfer.type === "upload" ? transfer.localPath : transfer.remotePath;
  const segments = preferredPath.split(/[\\/]/);
  return segments[segments.length - 1] || preferredPath;
}

function getParentPath(path: string): string {
  const separator = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return separator <= 0 ? path.slice(0, 1) || path : path.slice(0, separator);
}

function getTransferCaption(transfer: TransferStoreTransfer, t: (key: string) => string): string {
  if (transfer.status === "queued") {
    return t(transfer.type === "upload" ? "Waiting to upload" : "Waiting to download");
  }

  if (transfer.status === "paused") {
    return t(isPausedByUser(transfer) ? "Paused by user" : "Waiting for conflict resolution");
  }

  if (transfer.status === "interrupted") {
    return t("Connection lost — resume available");
  }

  if (transfer.status === "failed") {
    const error = transfer.error?.trim();
    if (!error) return t("Transfer failed");
    if (/no such file|enoent/i.test(error)) {
      if (transfer.type === "upload" && error.includes(transfer.localPath)) return t("Source file not found");
      if (transfer.type === "download" && error.includes(transfer.remotePath)) return t("Remote file not found");
      return `${t("Transfer failed")}: ${error}`;
    }
    if (/permission denied|eacces/i.test(error)) return t("Permission denied");
    return error;
  }

  if (transfer.status === "completed") {
    return t(transfer.type === "upload" ? "Upload finished" : "Download finished");
  }

  return t(transfer.type === "upload" ? "Uploading" : "Downloading");
}

function isPausedByUser(transfer: TransferStoreTransfer): boolean {
  return transfer.status === "paused" && transfer.userInitiated === true;
}

function getStatusLabel(status: TransferStoreTransfer["status"], t: (key: string) => string): string {
  const labels: Record<TransferStoreTransfer["status"], string> = {
    queued: "Queued",
    active: "In progress",
    paused: "Paused",
    interrupted: "Interrupted",
    completed: "Completed",
    failed: "Failed"
  };
  return t(labels[status]);
}

function TransferRow({
  transfer,
  hasConflict
}: {
  transfer: TransferStoreTransfer;
  hasConflict: boolean;
}) {
  const running = isRunningStatus(transfer.status);
  const progress = percentage(transfer.bytesTransferred, transfer.totalBytes);
  const { t } = useSftpI18n();
  const eta = formatEta(transfer, t);
  const progressLabel =
    transfer.totalBytes > 0
      ? t("{transferred} of {total}").replace("{transferred}", formatFileSize(transfer.bytesTransferred)).replace("{total}", formatFileSize(transfer.totalBytes))
      : formatFileSize(transfer.bytesTransferred);

  return (
    <div className="rounded-lg border border-border-bright bg-base-800 px-3 py-3">
      <div className="flex items-center">
        <div className="min-w-0 flex-1">
          <div className="flex min-w-0 items-center gap-1.5">
            <p className="min-w-0 flex-1 truncate text-xs font-medium text-text-primary">{getTransferName(transfer)}</p>
            <span
              className={[
                "shrink-0 whitespace-nowrap rounded px-1.5 py-px text-[10px] font-semibold leading-4",
                transfer.status === "completed"
                  ? "bg-success/15 text-success"
                  : transfer.status === "failed"
                    ? "bg-danger/15 text-danger"
                    : transfer.status === "interrupted"
                      ? "bg-warning/15 text-warning"
                      : transfer.status === "paused"
                        ? "bg-warning/15 text-warning"
                        : "bg-accent/10 text-accent"
              ].join(" ")}
            >
              {hasConflict ? t("Conflict") : getStatusLabel(transfer.status, t)}
            </span>
          </div>

          <p className="mt-1 truncate text-xs text-text-secondary">{getTransferCaption(transfer, t)}</p>

          <div className="mt-1.5">
          <div className="mb-1 flex items-center justify-between text-xs text-text-secondary">
              <span>{progressLabel}</span>
              <span>{running ? formatRate(transfer.speed, t) : transfer.status === "completed" ? t("Done") : t("Stopped")}</span>
            </div>

            <div className="flex items-center gap-2">
              <div className="relative h-2 min-w-0 flex-1 overflow-hidden rounded-full bg-base-700">
                <motion.div
                  className="absolute inset-y-0 left-0 rounded-full bg-accent"
                  initial={false}
                  animate={{ width: `${progress}%` }}
                  transition={{ type: "spring", stiffness: 130, damping: 24, mass: 0.5 }}
                />
                {running ? (
                  <motion.div
                    className="absolute inset-y-0 left-0 w-12 rounded-full bg-[linear-gradient(90deg,transparent,rgba(255,255,255,0.3),transparent)]"
                    animate={{ x: ["-20%", "220%"] }}
                    transition={{ duration: 1.4, repeat: Number.POSITIVE_INFINITY, ease: "linear" }}
                  />
                ) : null}
              </div>
              <span className="w-9 shrink-0 text-right text-xs text-text-secondary">
                {transfer.totalBytes > 0 ? `${Math.round(progress)}%` : t("Preparing")}
              </span>
            </div>
            <div className="mt-1 text-right text-xs text-text-secondary">{eta ?? (transfer.status === "active" ? t("Transferring") : " ")}</div>
          </div>
        </div>

      </div>
    </div>
  );
}

export function TransferPopup({ host }: { host: PluginUiHostServices }) {
  return (
    <SftpUiHostProvider host={host}>
      <TransferPopupContent />
    </SftpUiHostProvider>
  );
}

function TransferPopupContent() {
  const { t } = useSftpI18n();
  const host = useSftpUiHost();
  const transfers = useStore(transferStore, (state) => state.transfers);
  const currentGroupId = useStore(transferStore, (state) => state.currentGroupId);
  const panelOpen = useStore(transferStore, (state) => state.panelOpen);
  const setPanelOpen = useStore(transferStore, (state) => state.setPanelOpen);
  const setCurrentGroupId = useStore(transferStore, (state) => state.setCurrentGroupId);
  const [dragOffset, setDragOffset] = useState({ x: 0, y: 0 });
  const [dragSession, setDragSession] = useState<DragSession | null>(null);
  const [detailsExpanded, setDetailsExpanded] = useState(false);
  const [pendingOps, setPendingOps] = useState<Map<string, "cancel" | "pause" | "resume" | "retry">>(() => new Map());
  const conflictIds = useStore(transferStore, (state) => state.conflictIds);
  const popupContainerRef = useRef<HTMLDivElement | null>(null);

  const batchTransfers = useMemo(
    () => currentGroupId
      ? transfers.filter((transfer) => (transfer.groupId ?? transfer.transferId) === currentGroupId)
      : [],
    [currentGroupId, transfers]
  );
  const runningTransfers = useMemo(
    () => batchTransfers.filter((transfer) => isRunningStatus(transfer.status)),
    [batchTransfers]
  );
  const finishedCount = batchTransfers.filter((transfer) => isTerminalStatus(transfer.status)).length;
  const totalBytes = batchTransfers.reduce((sum, transfer) => sum + Math.max(0, transfer.totalBytes), 0);
  const transferredBytes = batchTransfers.reduce((sum, transfer) => sum + Math.max(0, Math.min(transfer.bytesTransferred, transfer.totalBytes || transfer.bytesTransferred)), 0);
  const batchProgress = batchTransfers.length > 0 && runningTransfers.length === 0
    && batchTransfers.every((transfer) => transfer.status === "completed")
    ? 100
    : percentage(transferredBytes, totalBytes);
  const batchConflictCount = batchTransfers.filter((transfer) => conflictIds.has(transfer.transferId)).length;

  useEffect(() => {
    setDetailsExpanded(false);
  }, [currentGroupId]);

  useEffect(() => {
    if (batchConflictCount > 0) setDetailsExpanded(true);
  }, [batchConflictCount]);

  useEffect(() => {
    if (!currentGroupId || batchTransfers.length === 0) {
      return;
    }

    const interval = window.setInterval(() => {
      void refreshTransfers();
    }, 1000);

    return () => {
      window.clearInterval(interval);
    };
  }, [batchTransfers.length, currentGroupId]);

  useEffect(() => {
    if (!currentGroupId || batchTransfers.length === 0 || runningTransfers.length > 0) {
      return;
    }

    const timeout = window.setTimeout(() => {
      setPanelOpen(false);
      setCurrentGroupId(null);
    }, AUTO_CLOSE_DELAY_MS);

    return () => {
      window.clearTimeout(timeout);
    };
  }, [
    batchTransfers.length,
    currentGroupId,
    runningTransfers.length,
    setPanelOpen,
    setCurrentGroupId,
  ]);

  useEffect(() => {
    if (!dragSession) {
      return;
    }

    const handlePointerMove = (event: PointerEvent) => {
      if (event.pointerId !== dragSession.pointerId) {
        return;
      }

      const deltaX = event.clientX - dragSession.startClientX;
      const deltaY = event.clientY - dragSession.startClientY;
      const nextOffsetX = dragSession.startOffsetX + deltaX;
      const nextOffsetY = dragSession.startOffsetY + deltaY;

      setDragOffset({
        x: Math.max(dragSession.minOffsetX, Math.min(dragSession.maxOffsetX, nextOffsetX)),
        y: Math.max(dragSession.minOffsetY, Math.min(dragSession.maxOffsetY, nextOffsetY))
      });
    };

    const stopDragging = (event: PointerEvent) => {
      if (event.pointerId !== dragSession.pointerId) {
        return;
      }

      setDragSession(null);
    };

    window.addEventListener("pointermove", handlePointerMove);
    window.addEventListener("pointerup", stopDragging);
    window.addEventListener("pointercancel", stopDragging);

    return () => {
      window.removeEventListener("pointermove", handlePointerMove);
      window.removeEventListener("pointerup", stopDragging);
      window.removeEventListener("pointercancel", stopDragging);
    };
  }, [dragSession]);

  const startPopupDrag = useCallback((event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) {
      return;
    }

    const target = event.target;
    if (target instanceof HTMLElement && target.closest("button, input, textarea, select, a")) {
      return;
    }

    const rect = popupContainerRef.current?.getBoundingClientRect();
    if (!rect) {
      return;
    }

    event.preventDefault();
    const minOffsetX = dragOffset.x + DRAG_MARGIN_PX - rect.left;
    const maxOffsetX = dragOffset.x + window.innerWidth - DRAG_MARGIN_PX - rect.right;
    const minOffsetY = dragOffset.y + DRAG_MARGIN_PX - rect.top;
    const maxOffsetY = dragOffset.y + window.innerHeight - DRAG_MARGIN_PX - rect.bottom;

    setDragSession({
      pointerId: event.pointerId,
      startClientX: event.clientX,
      startClientY: event.clientY,
      startOffsetX: dragOffset.x,
      startOffsetY: dragOffset.y,
      minOffsetX,
      maxOffsetX,
      minOffsetY,
      maxOffsetY
    });
  }, [dragOffset.x, dragOffset.y]);

  const cancelAllTransfers = useCallback(async () => {
    if (!host.isAvailable()) {
      toast.error("Cancel transfer is unavailable in this build. Restart HyperShell.");
      return;
    }

    const transferIds = transferStore
      .getState()
      .transfers
      .filter((transfer) => currentGroupId != null
        && (transfer.groupId ?? transfer.transferId) === currentGroupId
        && isRunningStatus(transfer.status))
      .map((transfer) => transfer.transferId);

    if (transferIds.length === 0) {
      return;
    }

    setPendingOps((current) => {
      const next = new Map(current);
      for (const id of transferIds) {
        next.set(id, "cancel");
      }
      return next;
    });

    let failedCancels = 0;
    for (const transferId of transferIds) {
      try {
        await host.sftp.transferCancel({ transferId });
      } catch {
        failedCancels += 1;
      }
    }

    if (failedCancels > 0) {
      toast.error(`Failed to cancel ${failedCancels} transfer${failedCancels === 1 ? "" : "s"}`);
    }

    setPendingOps((current) => {
      const next = new Map(current);
      for (const id of transferIds) {
        next.delete(id);
      }
      return next;
    });
    void refreshTransfers();
  }, [currentGroupId, host]);

  const pauseOrResumeBatch = useCallback(async () => {
    if (!host.isAvailable()) return;
    const batch = transferStore.getState().transfers.filter((transfer) =>
      currentGroupId != null
      && (transfer.groupId ?? transfer.transferId) === currentGroupId
    );
    const resumable = batch.filter((transfer) => transfer.status === "paused"
      && transfer.userInitiated === true
      && !transferStore.getState().conflictIds.has(transfer.transferId));
    const targets = resumable.length > 0
      ? resumable
      : batch.filter((transfer) => transfer.status === "active" || transfer.status === "queued");
    const operation = resumable.length > 0 ? "resume" : "pause";
    // The manager pauses/resumes the whole batch for any one transfer ID.
    // Calling it for every row races and can turn a valid resume into an error.
    const target = targets[0];
    if (!target) return;
    setPendingOps((current) => {
      const next = new Map(current);
      next.set(target.transferId, operation);
      return next;
    });
    try {
      if (operation === "resume") await host.sftp.transferResume({ transferId: target.transferId });
      else await host.sftp.transferPause({ transferId: target.transferId });
    } catch (error) {
      toast.error(toErrorMessage(error, operation === "resume" ? "Failed to resume transfer" : "Failed to pause transfer"));
    } finally {
      setPendingOps((current) => {
        const next = new Map(current);
        next.delete(target.transferId);
        return next;
      });
      void refreshTransfers();
    }
  }, [currentGroupId, host]);

  const totalSpeed = runningTransfers.reduce((sum, transfer) => sum + Math.max(0, transfer.speed), 0);
  const resumableTransfers = batchTransfers.filter((transfer) => transfer.status === "paused"
    && transfer.userInitiated === true
    && !conflictIds.has(transfer.transferId));
  const batchCanPause = runningTransfers.some((transfer) => transfer.status === "active" || transfer.status === "queued");
  const batchCanResume = resumableTransfers.length > 0;
  const batchActionPending = [...pendingOps.values()].some((operation) => operation === "pause" || operation === "resume");
  const firstBatchTransfer = batchTransfers[0];
  const batchSourcePath = firstBatchTransfer
    ? getParentPath(firstBatchTransfer.type === "upload" ? firstBatchTransfer.localPath : firstBatchTransfer.remotePath)
    : "";
  const batchDestinationPath = firstBatchTransfer
    ? getParentPath(firstBatchTransfer.type === "upload" ? firstBatchTransfer.remotePath : firstBatchTransfer.localPath)
    : "";
  const batchRouteTitleText = firstBatchTransfer
    ? t(firstBatchTransfer.type === "download" ? "Downloading {count} items from {source} to {destination}" : "Uploading {count} items from {source} to {destination}")
        .replace("{count}", String(batchTransfers.length))
        .replace("{source}", batchSourcePath)
        .replace("{destination}", batchDestinationPath)
    : "";
  const batchRouteText = firstBatchTransfer
    ? batchRouteTitleText
        .replace(batchSourcePath, compactPath(batchSourcePath))
        .replace(batchDestinationPath, compactPath(batchDestinationPath))
    : "";
  const shouldRenderPopup = currentGroupId != null && batchTransfers.length > 0;

  if (!shouldRenderPopup || typeof document === "undefined") {
    return null;
  }

  const visibleTransfers = batchTransfers;

  const popup = (
    <div
      ref={popupContainerRef}
      className="pointer-events-none fixed inset-0 z-40 flex items-center justify-center p-4"
      style={{ transform: `translate3d(${dragOffset.x}px, ${dragOffset.y}px, 0)` }}
    >
      <AnimatePresence initial={false}>
        {!panelOpen && runningTransfers.length > 0 ? (
          <motion.button
            key="transfer-chip"
            type="button"
            onClick={() => {
              setPanelOpen(true);
            }}
            className="pointer-events-auto fixed bottom-5 right-5 z-50 flex items-center gap-2.5 rounded-lg border border-border-bright bg-base-800 px-3 py-2 text-left shadow-xl"
            initial={{ opacity: 0, y: 18, scale: 0.94 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 12, scale: 0.96 }}
            transition={{ duration: 0.2 }}
          >
            <motion.span
              className="h-2 w-2 rounded-full bg-accent shadow-[0_0_14px_var(--color-accent-dim)]"
              animate={{ scale: [1, 1.25, 1], opacity: [0.55, 1, 0.55] }}
              transition={{ duration: 1.2, repeat: Number.POSITIVE_INFINITY, ease: "easeInOut" }}
            />
            <span className="text-xs font-medium text-text-primary">
              {t("{finished}/{total} completed").replace("{finished}", String(finishedCount)).replace("{total}", String(batchTransfers.length))}
            </span>
            <span className="text-xs text-text-secondary">{formatRate(totalSpeed, t)}</span>
          </motion.button>
        ) : null}
      </AnimatePresence>

      <AnimatePresence initial={false}>
        {panelOpen ? (
          <motion.section
            key="transfer-popup"
            className="pointer-events-auto w-[min(460px,calc(100vw-2rem))] overflow-hidden rounded-lg border border-border-bright bg-base-900 text-text-primary shadow-2xl"
            initial={{ opacity: 0, y: 22, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 16, scale: 0.98 }}
            transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
          >
            <div
              className="relative overflow-hidden border-b border-border-bright bg-base-800 px-3 py-2 cursor-move"
              onPointerDown={startPopupDrag}
            >
              <div className="flex items-center justify-between gap-3 select-none">
                <div className="min-w-0">
                  <h3 className="truncate text-xs font-semibold">
                    {t("Completed {percent}%").replace("{percent}", String(Math.round(batchProgress)))}
                  </h3>
                  <p className="mt-1 truncate text-[11px] text-text-secondary">
                    <span title={batchRouteTitleText}>{batchRouteText}</span>
                    {" · "}
                    {t("{finished}/{total} completed")
                      .replace("{finished}", String(finishedCount))
                      .replace("{total}", String(batchTransfers.length))}
                    {totalSpeed > 0 ? ` · ${formatRate(totalSpeed, t)}` : ""}
                  </p>
                </div>

                <div className="flex shrink-0 items-center gap-1">
                  {batchCanPause || batchCanResume ? (
                    <button
                      type="button"
                      disabled={batchActionPending}
                      aria-label={batchCanResume ? t("Resume batch") : t("Pause batch")}
                      title={batchCanResume ? t("Resume batch") : t("Pause batch")}
                      onClick={() => void pauseOrResumeBatch()}
                      className="flex size-8 items-center justify-center rounded-md border border-border-bright bg-base-800 text-text-secondary transition-colors hover:border-accent/50 hover:bg-base-700 hover:text-text-primary disabled:cursor-wait disabled:opacity-50"
                    >
                      {batchCanResume ? (
                        <svg aria-hidden="true" viewBox="0 0 16 16" className="size-4 fill-current">
                          <path d="M4.5 2.8a.7.7 0 0 1 1.06-.6l7.05 4.8a1.2 1.2 0 0 1 0 2l-7.05 4.8a.7.7 0 0 1-1.06-.6V2.8Z" />
                        </svg>
                      ) : (
                        <svg aria-hidden="true" viewBox="0 0 16 16" className="size-4 fill-current">
                          <path d="M4 3.25A1.25 1.25 0 0 1 5.25 2h.5A1.25 1.25 0 0 1 7 3.25v9.5A1.25 1.25 0 0 1 5.75 14h-.5A1.25 1.25 0 0 1 4 12.75v-9.5Zm5 0A1.25 1.25 0 0 1 10.25 2h.5A1.25 1.25 0 0 1 12 3.25v9.5A1.25 1.25 0 0 1 10.75 14h-.5A1.25 1.25 0 0 1 9 12.75v-9.5Z" />
                        </svg>
                      )}
                    </button>
                  ) : null}
                  {runningTransfers.length > 0 ? (
                    <button
                      type="button"
                      aria-label={t("Cancel batch")}
                      title={t("Cancel batch")}
                      onClick={() => {
                        void cancelAllTransfers();
                      }}
                      className="flex size-7 items-center justify-center rounded border border-border-bright text-sm text-text-secondary hover:border-danger hover:text-danger"
                    >
                      ×
                    </button>
                  ) : null}
                  <button
                    type="button"
                    aria-label={t("Minimize to transfer chip")}
                    title={t("Minimize to transfer chip")}
                    onClick={() => setPanelOpen(false)}
                    className="flex size-7 items-center justify-center rounded border border-border-bright text-xs text-text-secondary hover:bg-base-700"
                  >
                    −
                  </button>
                </div>
              </div>
            </div>

            <div className="px-3 py-2.5">
              <div className="mb-1 flex items-center justify-between text-xs text-text-primary">
                <span>{t("Completed {percent}%").replace("{percent}", String(Math.round(batchProgress)))}</span>
                <span className="text-text-secondary">
                  {t("{finished} of {total} items").replace("{finished}", String(finishedCount)).replace("{total}", String(batchTransfers.length))}
                </span>
              </div>
              <div className="h-2 overflow-hidden rounded-sm bg-base-700">
                <motion.div className="h-full bg-sky-500" initial={false} animate={{ width: `${batchProgress}%` }} />
              </div>
              <button
                type="button"
                aria-expanded={detailsExpanded}
                onClick={() => setDetailsExpanded((expanded) => !expanded)}
                className="mt-2 flex items-center gap-1.5 text-xs text-text-secondary hover:text-text-primary"
              >
                <span aria-hidden="true">{detailsExpanded ? "⌄" : "›"}</span>
                {t("Details")}
                {batchConflictCount > 0 ? <span className="text-warning">({batchConflictCount} {t("conflicts")})</span> : null}
              </button>
            </div>
            {detailsExpanded ? (
              <div className="max-h-[320px] space-y-1.5 overflow-y-auto border-t border-border-bright p-2.5">
              {visibleTransfers.map((transfer) => (
                <TransferRow
                  key={transfer.transferId}
                  transfer={transfer}
                  hasConflict={conflictIds.has(transfer.transferId)}
                />
              ))}
              </div>
            ) : null}
          </motion.section>
        ) : null}
      </AnimatePresence>
    </div>
  );

  return createPortal(popup, document.body);
}
