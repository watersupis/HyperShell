import { useState } from "react";
import { useSftpI18n } from "../hostServices";

export type ConflictChoice = "overwrite" | "skip" | "rename";

export interface TransferConflictCandidate {
  id: string;
  source: string;
  destination: string;
}

export function TransferConflictDialog({
  candidates,
  direction,
  onCancel,
  onResolve
}: {
  candidates: TransferConflictCandidate[];
  direction: string;
  onCancel: () => void;
  onResolve: (choices: Record<string, ConflictChoice>) => void;
}) {
  const { t } = useSftpI18n();
  const [choosingEach, setChoosingEach] = useState(false);
  const [choices, setChoices] = useState<Record<string, ConflictChoice>>({});

  const applyAll = (choice: ConflictChoice) => {
    onResolve(Object.fromEntries(candidates.map((candidate) => [candidate.id, choice])));
  };

  return (
    <div className="fixed inset-0 z-[110] flex items-center justify-center bg-black/45 p-4" role="presentation">
      <section
        role="dialog"
        aria-modal="true"
        aria-labelledby="transfer-conflict-title"
        className="w-full max-w-[540px] overflow-hidden rounded-md border border-border-bright bg-base-800 text-text-primary shadow-2xl"
      >
        <header className="flex items-center justify-between border-b border-border-bright px-4 py-3">
          <h2 id="transfer-conflict-title" className="text-sm font-semibold">
            {t("{count} file conflicts").replace("{count}", String(candidates.length))}
          </h2>
          <button type="button" aria-label={t("Cancel")} onClick={onCancel} className="flex size-7 items-center justify-center rounded text-text-secondary hover:bg-base-700">×</button>
        </header>

        {!choosingEach ? (
          <div className="p-4">
            <p className="text-sm font-medium">{t("What should be done with these files?")}</p>
            <p className="mt-1 text-xs text-text-secondary">{direction}</p>
            <p className="mt-2 text-xs text-text-secondary">{t("{count} items have the same name at the destination.").replace("{count}", String(candidates.length))}</p>
            <div className="mt-4 grid gap-2">
              <button type="button" onClick={() => applyAll("overwrite")} className="rounded border border-border-bright px-3 py-2 text-left text-sm hover:border-accent hover:bg-accent/10">{t("Replace the files in the destination")}</button>
              <button type="button" onClick={() => applyAll("skip")} className="rounded border border-border-bright px-3 py-2 text-left text-sm hover:border-accent hover:bg-accent/10">{t("Skip these files")}</button>
              <button type="button" onClick={() => setChoosingEach(true)} className="rounded border border-border-bright px-3 py-2 text-left text-sm hover:border-accent hover:bg-accent/10">{t("Let me decide for each file")}</button>
            </div>
            <div className="mt-4 flex justify-end border-t border-border-bright pt-3">
              <button type="button" onClick={onCancel} className="rounded border border-border-bright px-4 py-1.5 text-xs hover:bg-base-700">{t("Cancel")}</button>
            </div>
          </div>
        ) : (
          <>
            <p className="px-4 py-3 text-xs text-text-secondary">{t("Choose what to do for each conflicting file.")}</p>
            <div className="max-h-[min(48vh,360px)] divide-y divide-border-bright overflow-y-auto border-y border-border-bright">
              {candidates.map((candidate) => (
                <div key={candidate.id} className="px-4 py-3">
                  <p className="truncate text-xs font-medium" title={candidate.source}>{candidate.source.split(/[\\/]/).pop() || candidate.source}</p>
                  <p className="mt-0.5 truncate text-[10px] text-text-muted" title={candidate.destination}>{candidate.destination}</p>
                  <div className="mt-2 grid grid-cols-3 gap-1.5">
                    {(["overwrite", "skip", "rename"] as const).map((choice) => (
                      <button
                        key={choice}
                        type="button"
                        aria-pressed={choices[candidate.id] === choice}
                        onClick={() => setChoices((current) => ({ ...current, [candidate.id]: choice }))}
                        className={`rounded border px-2 py-1.5 text-xs ${choices[candidate.id] === choice ? "border-accent bg-accent/15 text-text-primary" : "border-border-bright text-text-secondary hover:bg-base-700"}`}
                      >
                        {t(choice === "overwrite" ? "Replace" : choice === "skip" ? "Skip" : "Rename copy")}
                      </button>
                    ))}
                  </div>
                </div>
              ))}
            </div>
            <footer className="flex items-center justify-between gap-2 px-4 py-3">
              <button type="button" onClick={() => setChoosingEach(false)} className="rounded border border-border-bright px-3 py-1.5 text-xs hover:bg-base-700">{t("Back")}</button>
              <div className="flex gap-2">
                <button type="button" onClick={onCancel} className="rounded border border-border-bright px-3 py-1.5 text-xs hover:bg-base-700">{t("Cancel")}</button>
                <button type="button" disabled={candidates.some((candidate) => !choices[candidate.id])} onClick={() => onResolve(choices)} className="rounded border border-accent bg-accent/15 px-4 py-1.5 text-xs font-medium text-text-primary disabled:cursor-not-allowed disabled:opacity-40">{t("Continue")}</button>
              </div>
            </footer>
          </>
        )}
      </section>
    </div>
  );
}
