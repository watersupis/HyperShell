import { useCallback, useEffect, useMemo, useState } from "react";
import { connectionHistoryRecordArraySchema } from "../connectionHistory";
import type { ConnectionHistoryRecord } from "../connectionHistory";
import { useStore } from "zustand";
import type { PluginHostContext, PluginUiHostServices } from "@hypershell/plugin-api";
import { connectionHistoryStore } from "./connectionHistoryStore";

function formatDateTime(value: string): string {
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) {
    return value;
  }
  return parsed.toLocaleString();
}

function formatDuration(record: ConnectionHistoryRecord, activeLabel: string): string {
  if (!record.wasSuccessful) {
    return "-";
  }
  if (!record.disconnectedAt) {
    return activeLabel;
  }

  const start = new Date(record.connectedAt).getTime();
  const end = new Date(record.disconnectedAt).getTime();
  if (!Number.isFinite(start) || !Number.isFinite(end) || end < start) {
    return "-";
  }

  const totalSeconds = Math.floor((end - start) / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}:${seconds.toString().padStart(2, "0")}`;
}

export interface ConnectionHistoryDialogProps {
  open: boolean;
  host: PluginHostContext | null;
  services: PluginUiHostServices;
  onClose: () => void;
}

export function ConnectionHistoryDialog({
  open,
  host,
  services,
  onClose,
}: ConnectionHistoryDialogProps) {
  const t = (key: string) => services.i18n.translate(key, services.i18n.getLocale());
  const [rows, setRows] = useState<ConnectionHistoryRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    if (!host?.id || !services.isAvailable()) {
      setRows([]);
      return;
    }

    setLoading(true);
    setError(null);
    try {
      const data = connectionHistoryRecordArraySchema.parse(await services.pluginMain.invoke(
        "ssh",
        "connectionHistory.listByHost",
        { hostId: host.id, limit: 200 },
      ));
      setRows(data);
    } catch (err) {
      setRows([]);
      setError(
        err instanceof Error ? err.message : t("Failed to load connection history.")
      );
    } finally {
      setLoading(false);
    }
  }, [host?.id, services]);

  useEffect(() => {
    if (!open || !host) {
      return;
    }
    void refresh();
  }, [open, host, refresh]);

  const summary = useMemo(() => {
    let success = 0;
    let failed = 0;
    for (const row of rows) {
      if (row.wasSuccessful) {
        success += 1;
      } else {
        failed += 1;
      }
    }
    return { success, failed };
  }, [rows]);

  const Modal = services.Modal;
  const Button = services.ui.Button;

  return (
    <Modal
      open={open}
      onClose={onClose}
      title={host ? `${t("Connection History")}: ${host.name}` : t("Connection History")}
    >
      <div className="grid gap-3">
        <div className="flex items-center justify-between">
          <p className="text-xs text-text-muted">
            {t("Success")}: {summary.success} · {t("Failed")}: {summary.failed}
          </p>
          <Button
            variant="outline"
            size="sm"
            onClick={() => void refresh()}
            disabled={loading || !host}
          >
            {t("Refresh")}
          </Button>
        </div>

        {error ? (
          <div className="rounded border border-danger/30 bg-danger/10 px-3 py-2 text-xs text-danger">
            {error}
          </div>
        ) : null}

        <div className="max-h-[52vh] overflow-auto rounded-lg border border-border">
          <table className="w-full text-xs">
            <thead className="sticky top-0 bg-base-900/80">
              <tr className="text-left text-text-muted">
                <th className="px-3 py-2 font-medium">{t("Host")}</th>
                <th className="px-3 py-2 font-medium">{t("Connected")}</th>
                <th className="px-3 py-2 font-medium">{t("Result")}</th>
                <th className="px-3 py-2 font-medium">{t("Duration")}</th>
                <th className="px-3 py-2 font-medium">{t("Error")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => (
                <tr key={row.id} className="border-t border-border/70">
                  <td className="px-3 py-2 text-text-primary">
                    {row.hostName ?? host?.name ?? "-"}
                  </td>
                  <td className="px-3 py-2 text-text-primary">
                    {formatDateTime(row.connectedAt)}
                  </td>
                  <td className="px-3 py-2">
                    {row.wasSuccessful ? (
                      <span className="text-success">{t("Success")}</span>
                    ) : (
                      <span className="text-danger">{t("Failed")}</span>
                    )}
                  </td>
                  <td className="px-3 py-2 text-text-muted">
                    {formatDuration(row, t("Active"))}
                  </td>
                  <td className="px-3 py-2 text-text-muted">
                    {row.errorMessage ?? "-"}
                  </td>
                </tr>
              ))}
              {!loading && rows.length === 0 && !error ? (
                <tr>
                  <td colSpan={5} className="px-3 py-6 text-center text-text-muted">
                    {t("No connection history yet.")}
                  </td>
                </tr>
              ) : null}
            </tbody>
          </table>
        </div>
      </div>
    </Modal>
  );
}

export function ConnectionHistoryOverlay({ host }: { host: PluginUiHostServices }) {
  const target = useStore(connectionHistoryStore, (state) => state.target);
  return (
    <ConnectionHistoryDialog
      open={target !== null}
      host={target}
      services={host}
      onClose={() => connectionHistoryStore.getState().close()}
    />
  );
}
