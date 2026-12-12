import type { TransferConflictResolution } from "../resolveTransferConflict";
import { useSftpI18n } from "../hostServices";

export interface TransferConflictActionsProps {
  transferId: string;
  onResolve: (
    transferId: string,
    resolution: TransferConflictResolution,
    applyToAll: boolean
  ) => void;
  onCancel: (transferId: string) => void;
}

const SINGLE_ACTIONS: Array<{ label: string; resolution: TransferConflictResolution }> = [
  { label: "Overwrite", resolution: "overwrite" },
  { label: "Skip", resolution: "skip" },
  { label: "Rename", resolution: "rename" }
];

const ALL_ACTIONS: Array<{ label: string; resolution: TransferConflictResolution }> = [
  { label: "Overwrite all", resolution: "overwrite" },
  { label: "Skip all", resolution: "skip" }
];

/**
 * Conflict resolution row shared by both transfer monitors. The popup and the
 * inline panel must offer identical choices — a conflict raised while one is
 * hidden has to stay resolvable in the other.
 */
export function TransferConflictActions({ transferId, onResolve, onCancel }: TransferConflictActionsProps) {
  const { t } = useSftpI18n();
  return (
    <div className="mt-2 rounded-md border border-warning/35 bg-base-900 px-2.5 py-2">
      <div className="mb-2 flex items-center justify-between gap-2">
        <span className="text-xs font-semibold text-text-primary">{t("Destination file already exists")}</span>
        <span className="shrink-0 text-[10px] text-text-muted">{t("Choose for this file")}</span>
      </div>
      <div className="grid grid-cols-2 gap-1.5 sm:grid-cols-4">
        {SINGLE_ACTIONS.map(({ label, resolution }) => (
          <button
            key={label}
            type="button"
            className="focus-ring min-h-8 rounded border border-border-bright bg-base-750 px-2 py-1 text-[11px] font-medium text-text-primary transition-colors hover:border-accent/60 hover:bg-accent/10"
            onClick={() => onResolve(transferId, resolution, false)}
          >
            {t(label)}
          </button>
        ))}
        <button
          type="button"
          className="focus-ring min-h-8 rounded border border-danger/50 bg-base-750 px-2 py-1 text-[11px] font-medium text-text-primary transition-colors hover:border-danger hover:bg-danger/10"
          onClick={() => onCancel(transferId)}
        >
          {t("Cancel transfer")}
        </button>
      </div>
      <div className="mt-2 flex flex-wrap items-center gap-1.5 border-t border-border-bright pt-2">
        <span className="mr-1 text-[10px] text-text-secondary">{t("Apply to remaining conflicts")}</span>
        {ALL_ACTIONS.map(({ label, resolution }) => (
          <button
            key={label}
            type="button"
            className="focus-ring rounded border border-warning/45 bg-base-750 px-2 py-1 text-[10px] font-medium text-text-primary transition-colors hover:border-warning hover:bg-warning/10"
            onClick={() => onResolve(transferId, resolution, true)}
          >
            {t(label)}
          </button>
        ))}
      </div>
    </div>
  );
}
