import type { PluginSettingsPageProps } from "@hypershell/plugin-api";
import { usePluginI18n, usePluginSettings } from "@hypershell/plugin-sdk";

export function SftpSettingsPage({ host }: PluginSettingsPageProps) {
  const { t } = usePluginI18n(host);
  const { settings, update } = usePluginSettings(host, "sftp");
  const autoHideCompletedTransfers = settings.autoHideCompletedTransfers === true;
  const allowMultipleBrowsersPerHost = settings.allowMultipleBrowsersPerHost === true;
  const keepAliveSeconds = Number.isInteger(Number(settings.keepAliveSeconds)) && Number(settings.keepAliveSeconds) >= 0
    ? Number(settings.keepAliveSeconds)
    : 30;
  const concurrency = [1, 2, 4].includes(Number(settings.sftpChunkConcurrency))
    ? Number(settings.sftpChunkConcurrency)
    : 1;
  const fileConcurrency = [1, 2, 3, 4].includes(Number(settings.sftpFileConcurrency))
    ? Number(settings.sftpFileConcurrency)
    : 3;
  const deleteBackupDirectory = typeof settings.deleteBackupDirectory === "string" ? settings.deleteBackupDirectory : "";
  const fileTypeMappings = typeof settings.fileTypeMappings === "string" ? settings.fileTypeMappings : "";

  return (
    <div>
      <div className="select-none pb-1 pt-2 text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
        {t("Initial folders")}
      </div>
      {([
        ["initialLocalPath", "Initial local folder", "Leave empty to open your local home folder"],
        ["initialRemotePath", "Initial remote folder", "Leave empty to open the remote root folder"],
      ] as const).map(([key, label, description]) => (
        <SettingRow key={key} label={t(label)} description={t(description)}>
          <input
            aria-label={t(label)}
            type="text"
            value={typeof settings[key] === "string" ? settings[key] : ""}
            onChange={(event) => void update({ [key]: event.target.value })}
            placeholder={key === "initialLocalPath" ? "C:/Users/ADMIN/Downloads" : "/home/user"}
            className="w-64 rounded-lg border border-border bg-base-900 px-3 py-2 text-sm text-text-primary focus-ring"
          />
        </SettingRow>
      ))}
      <div className="select-none pb-1 pt-2 text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
        {t("File browser")}
      </div>
      <SettingRow
        label={t("Allow multiple SFTP browsers per host")}
        description={t("Open a new SFTP browser each time instead of reusing the existing one")}
      >
        <input
          aria-label={t("Allow multiple SFTP browsers per host")}
          type="checkbox"
          checked={allowMultipleBrowsersPerHost}
          onChange={(event) => void update({ allowMultipleBrowsersPerHost: event.target.checked })}
          className="size-4 accent-accent"
        />
      </SettingRow>
      <SettingRow
        label={t("Keep-Alive Interval")}
        description={t("SFTP keep-alive interval in seconds; set to 0 to disable")}
      >
        <input
          aria-label={t("Keep-Alive Interval")}
          type="number"
          min={0}
          step={1}
          value={keepAliveSeconds}
          onChange={(event) => {
            const value = Number(event.target.value);
            if (Number.isInteger(value) && value >= 0) void update({ keepAliveSeconds: value });
          }}
          className="w-40 rounded-lg border border-border bg-base-900 px-3 py-2 text-sm text-text-primary focus-ring"
        />
      </SettingRow>
      <div className="space-y-2 border-b border-border py-3">
        <div className="flex items-center justify-between gap-4">
          <div className="min-w-0">
            <div className="text-sm text-text-primary">{t("Remote delete backup folder")}</div>
            <div className="text-xs text-text-muted">{t("Leave empty to use the default application data folder")}</div>
          </div>
          <div className="flex shrink-0 gap-2">
            <button type="button" className="rounded-lg border border-border px-3 py-2 text-sm text-text-secondary hover:bg-base-700" onClick={async () => {
              const selected = await host.files.showOpenDialog({ title: t("Choose backup folder"), defaultPath: deleteBackupDirectory || undefined, directory: true });
              if (selected) void update({ deleteBackupDirectory: selected });
            }}>{t("Browse")}</button>
            <button type="button" className="rounded-lg border border-border px-3 py-2 text-sm text-text-secondary hover:bg-base-700" onClick={() => {
              void host.files.openDirectory({ kind: "sftp-delete-backups", path: deleteBackupDirectory || undefined });
            }}>{t("Open folder")}</button>
          </div>
        </div>
        <input
          aria-label={t("Remote delete backup folder")}
          type="text"
          value={deleteBackupDirectory}
          onChange={(event) => void update({ deleteBackupDirectory: event.target.value })}
          placeholder={t("Default: application data/sftp-delete-backups")}
          className="w-full rounded-lg border border-border bg-base-900 px-3 py-2 text-sm text-text-primary focus-ring"
        />
      </div>
      <div className="select-none pb-1 pt-2 text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
        {t("Transfers")}
      </div>
      <SettingRow
        label={t("Auto-Hide Completed Transfers")}
        description={t("Automatically hide the transfer popup when all transfers finish")}
      >
        <input
          aria-label={t("Auto-Hide Completed Transfers")}
          type="checkbox"
          checked={autoHideCompletedTransfers}
          onChange={(event) => void update({ autoHideCompletedTransfers: event.target.checked })}
          className="size-4 accent-accent"
        />
      </SettingRow>
      <SettingRow
        label={t("Concurrent file transfers")}
        description={t("Maximum number of files transferred at the same time")}
      >
        <select
          aria-label={t("Concurrent file transfers")}
          value={fileConcurrency}
          onChange={(event) => void update({ sftpFileConcurrency: Number(event.target.value) })}
          className="w-40 rounded-lg border border-border bg-base-900 px-3 py-2 text-sm text-text-primary focus-ring"
        >
          {[1, 2, 3, 4].map((value) => <option key={value} value={value}>{value}</option>)}
        </select>
      </SettingRow>
      <SettingRow
        label={t("Transfer Threads")}
        description={t("Number of parallel chunks for each large file transfer")}
      >
        <select
          aria-label={t("Transfer Threads")}
          value={concurrency}
          onChange={(event) => void update({ sftpChunkConcurrency: Number(event.target.value) })}
          className="w-40 rounded-lg border border-border bg-base-900 px-3 py-2 text-sm text-text-primary focus-ring"
        >
          <option value={1}>{t("1 thread")}</option>
          <option value={2}>{t("2 threads")}</option>
          <option value={4}>{t("4 threads")}</option>
        </select>
      </SettingRow>
      <div className="select-none pb-1 pt-3 text-[10px] font-medium uppercase tracking-widest text-text-muted/70">
        {t("File types")}
      </div>
      <div className="space-y-2 border-b border-border py-3">
        <label htmlFor="sftp-file-type-mappings" className="text-sm text-text-primary">{t("Custom file types")}</label>
        <p className="text-xs text-text-muted">{t("Set one extension per line. Use English|中文 to provide language-specific names, for example .py=Python file|Python 文件. Applies to local and remote lists.")}</p>
        <textarea
          id="sftp-file-type-mappings"
          aria-label={t("Custom file types")}
          rows={4}
          spellCheck={false}
          value={fileTypeMappings}
          onChange={(event) => void update({ fileTypeMappings: event.target.value })}
          placeholder={".py=Python file|Python 文件\n.go=Go file|Go 文件\n.toml=TOML config|TOML 配置文件"}
          className="w-full resize-y rounded-lg border border-border bg-base-900 px-3 py-2 font-mono text-sm text-text-primary focus-ring"
        />
      </div>
    </div>
  );
}

function SettingRow({
  label,
  description,
  children,
}: {
  label: string;
  description: string;
  children: React.ReactNode;
}) {
  return (
    <div className="flex items-center justify-between gap-4 border-b border-border py-3">
      <div className="min-w-0">
        <div className="text-sm text-text-primary">{label}</div>
        <div className="text-xs text-text-muted">{description}</div>
      </div>
      {children}
    </div>
  );
}
