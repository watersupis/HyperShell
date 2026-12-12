import type {
  StartLoggingRequest,
  StopLoggingRequest,
  GetLoggingStateRequest,
  LoggingStateResponse,
  StartRecordingRequest,
  StopRecordingRequest,
  GetRecordingStateRequest,
  RecordingStateResponse,
  SessionRecordingRecord,
  DeleteRecordingRequest,
  DeleteRecordingResponse,
  GetRecordingFramesRequest,
  RecordingFramesResponse,
  ExportRecordingRequest,
  ExportRecordingResponse,
  ProjectLogAppendRequest,
  ProjectLogEntry,
  ProjectLogListRequest,
  SavedSessionRecord,
  SessionSaveStateRequest,
  SessionSaveStateResponse,
  SessionClearSavedStateResponse,
  CloseSessionRequest,
  PortForwardRecord,
  StartPortForwardRequest,
  StopPortForwardRequest,
  FsEntry,
  FsGetDrivesResponse,
  FsListRequest,
  FsListResponse,
  FsPathRequest,
  GetSettingRequest,
  HostRecord,
  HostStatusTargetsRequest,
  HostStatusEvent,
  HostStatsRequest,
  HostStatsResponse,
  OpenSessionRequest,
  OpenSessionResponse,
  ReorderHostsRequest,
  RemoveHostRequest,
  ResizeSessionRequest,
  SerialPortInfo,
  SerialProfileRecord,
  RemoveSerialProfileRequest,
  SessionEvent,
  SettingRecord,
  SetSignalsRequest,
  SftpBookmark,
  SftpBookmarkListRequest,
  SftpBookmarkRemoveRequest,
  SftpBookmarkReorderRequest,
  SftpBookmarkUpsertRequest,
  SftpConnectRequest,
  SftpConnectResponse,
  SftpChmodRequest,
  SftpDeleteRequest,
  SftpDeleteWithBackupRequest,
  SftpDeleteWithBackupCancelRequest,
  SftpDeleteWithBackupResponse,
  SftpRestoreDeleteBackupRequest,
  SftpOperationLog,
  SftpDisconnectRequest,
  SftpEvent,
  SftpListRequest,
  SftpListResponse,
  SftpMkdirRequest,
  SftpReadFileRequest,
  SftpReadFileResponse,
  SftpRenameRequest,
  SftpCopyRequest,
  SftpExtractArchiveRequest,
  SftpEntry,
  SftpStatRequest,
  SftpTransferCancelRequest,
  SftpTransferListResponse,
  SftpTransferPauseRequest,
  SftpTransferResolveConflictRequest,
  SftpTransferResumeRequest,
  SftpTransferRetryRequest,
  SftpTransferStartRequest,
  SftpWriteFileRequest,
  SftpWriteFileResponse,
  TransferJob,
  UpdateSettingRequest,
  UpsertHostRequest,
  HostProfileRecord,
  UpsertHostProfileRequest,
  RemoveHostProfileRequest,
  HostEnvVarRecord,
  ListHostEnvVarsRequest,
  ReplaceHostEnvVarsRequest,
  TagRecord,
  UpsertTagRequest,
  RemoveTagRequest,
  GetHostTagsRequest,
  SetHostTagsRequest,
  UpsertSerialProfileRequest,
  WriteSessionRequest,
  SaveWorkspaceRequest,
  LoadWorkspaceRequest,
  RemoveWorkspaceRequest,
  WorkspaceLayout,
  WorkspaceRecord,
  SshKeyInfo,
  GenerateSshKeyRequest,
  RemoveSshKeyRequest,
  GetFingerprintRequest,
  SftpSyncStartRequest,
  SftpSyncStopRequest,
  SftpSyncStatus,
  SftpSyncEvent,
  HostPortForwardRecord,
  UpsertHostPortForwardRequest,
  ListHostPortForwardsRequest,
  RemoveHostPortForwardRequest,
  ReorderHostPortForwardsRequest,
  ConnectionPoolStats,
  OpListVaultsResponse,
  OpListItemsRequest,
  OpListItemsResponse,
  OpGetItemFieldsRequest,
  OpGetItemFieldsResponse,
  EditorOpenRequest,
  EditorOpenFile,
  EditorSessionClosed,
  ConvertPpkRequest,
  ConvertPpkResponse,
  ExportHostsRequest,
  ScanSshManagerResponse,
  ImportSshManagerRequest,
  ImportSshManagerResponse,
  HostFingerprintRecord,
  HostConnectionInfo,
  HostFingerprintLookupRequest,
  HostFingerprintTrustRequest,
  HostFingerprintRemoveRequest,
  KeyboardInteractiveRequest,
  KeyboardInteractiveResponse,
  ScanPuttyResponse,
  CreateBackupRequest,
  CreateBackupResponse,
  RestoreBackupRequest,
  RestoreBackupResponse,
  ListBackupsResponse,
  SftpDragOutRequest,
  SftpDragOutResponse,
  UpdateState,
  LocalProfileEnvVar,
  LocalProfileRecord,
  UpsertLocalProfileRequest,
} from "@hypershell/shared";

declare global {
  const __APP_VERSION__: string;

  interface Window {
    hypershell?: {
      openSession?: (request: OpenSessionRequest) => Promise<OpenSessionResponse>;
      resizeSession?: (request: ResizeSessionRequest) => Promise<void>;
      writeSession?: (request: WriteSessionRequest) => Promise<void>;
      closeSession?: (request: CloseSessionRequest) => Promise<void>;
      sessionSaveState?: (
        request: SessionSaveStateRequest
      ) => Promise<SessionSaveStateResponse>;
      sessionLoadSavedState?: () => Promise<SavedSessionRecord[]>;
      sessionClearSavedState?: () => Promise<SessionClearSavedStateResponse>;
      onSessionEvent?: (listener: (event: SessionEvent) => void) => () => void;
      onQuickConnect?: (listener: () => void) => () => void;
      listHosts?: () => Promise<HostRecord[]>;
      getHostConnectionInfo?: (request: { hostId: string }) => Promise<HostConnectionInfo | null>;
      setHostStatusTargets?: (request: HostStatusTargetsRequest) => Promise<void>;
      onHostStatus?: (listener: (event: HostStatusEvent) => void) => () => void;
      projectLogAppend?: (request: ProjectLogAppendRequest) => Promise<ProjectLogEntry>;
      projectLogsList?: (request?: ProjectLogListRequest) => Promise<ProjectLogEntry[]>;
      projectLogsClear?: () => Promise<void>;
      onProjectLog?: (listener: (entry: ProjectLogEntry) => void) => () => void;
      upsertHost?: (request: UpsertHostRequest) => Promise<HostRecord>;
      removeHost?: (request: RemoveHostRequest) => Promise<void>;
      reorderHosts?: (request: ReorderHostsRequest) => Promise<void>;
      getSetting?: (request: GetSettingRequest) => Promise<SettingRecord | null>;
      updateSetting?: (request: UpdateSettingRequest) => Promise<SettingRecord>;
      listSerialProfiles?: () => Promise<SerialProfileRecord[]>;
      listTags?: () => Promise<TagRecord[]>;
      upsertTag?: (request: UpsertTagRequest) => Promise<TagRecord>;
      removeTag?: (request: RemoveTagRequest) => Promise<void>;
      tagsGetHostTags?: (request: GetHostTagsRequest) => Promise<TagRecord[]>;
      tagsSetHostTags?: (request: SetHostTagsRequest) => Promise<TagRecord[]>;
      listHostProfiles?: () => Promise<HostProfileRecord[]>;
      upsertHostProfile?: (request: UpsertHostProfileRequest) => Promise<HostProfileRecord>;
      removeHostProfile?: (request: RemoveHostProfileRequest) => Promise<void>;
      listHostEnvVars?: (request: ListHostEnvVarsRequest) => Promise<HostEnvVarRecord[]>;
      replaceHostEnvVars?: (
        request: ReplaceHostEnvVarsRequest
      ) => Promise<HostEnvVarRecord[]>;
      upsertSerialProfile?: (request: UpsertSerialProfileRequest) => Promise<SerialProfileRecord>;
      removeSerialProfile?: (request: RemoveSerialProfileRequest) => Promise<void>;
      listSerialPorts?: () => Promise<SerialPortInfo[]>;
      listLocalProfiles?(): Promise<LocalProfileRecord[]>;
      upsertLocalProfile?(request: UpsertLocalProfileRequest): Promise<LocalProfileRecord>;
      removeLocalProfile?(request: { id: string }): Promise<void>;
      setLocalProfileHidden?(request: { id: string; hidden: boolean }): Promise<void>;
      reorderLocalProfiles?(request: {
        items: Array<{ id: string; sortOrder: number }>;
      }): Promise<void>;
      rescanLocalProfiles?(): Promise<LocalProfileRecord[]>;
      getLocalProfileEnvVars?(request: { id: string }): Promise<LocalProfileEnvVar[]>;
      setSessionSignals?: (request: SetSignalsRequest) => Promise<void>;
      getHostStats?: (request: HostStatsRequest) => Promise<HostStatsResponse>;
      sftpConnect?: (request: SftpConnectRequest) => Promise<SftpConnectResponse>;
      sftpDisconnect?: (request: SftpDisconnectRequest) => Promise<void>;
      sftpList?: (request: SftpListRequest) => Promise<SftpListResponse>;
      sftpStat?: (request: SftpStatRequest) => Promise<SftpEntry | null>;
      sftpChmod?: (request: SftpChmodRequest) => Promise<void>;
      sftpMkdir?: (request: SftpMkdirRequest) => Promise<void>;
      sftpRename?: (request: SftpRenameRequest) => Promise<void>;
      sftpCopy?: (request: SftpCopyRequest) => Promise<void>;
      sftpExtractArchive?: (request: SftpExtractArchiveRequest) => Promise<void>;
      sftpDelete?: (request: SftpDeleteRequest) => Promise<void>;
      sftpDeleteWithBackup?: (request: SftpDeleteWithBackupRequest) => Promise<SftpDeleteWithBackupResponse>;
      sftpDeleteWithBackupCancel?: (request: SftpDeleteWithBackupCancelRequest) => Promise<void>;
      sftpRestoreDeleteBackup?: (request: SftpRestoreDeleteBackupRequest) => Promise<TransferJob[]>;
      sftpOperationLogsList?: (request: { hostId: string }) => Promise<SftpOperationLog[]>;
      sftpOperationLogAppend?: (request: { hostId: string; log: SftpOperationLog }) => Promise<void>;
      sftpOperationLogsClear?: (request: { hostId: string }) => Promise<void>;
      sftpReadFile?: (request: SftpReadFileRequest) => Promise<SftpReadFileResponse>;
      sftpWriteFile?: (request: SftpWriteFileRequest) => Promise<SftpWriteFileResponse>;
      sftpTransferStart?: (request: SftpTransferStartRequest) => Promise<TransferJob[]>;
      sftpTransferCancel?: (request: SftpTransferCancelRequest) => Promise<void>;
      sftpTransferPause?: (request: SftpTransferPauseRequest) => Promise<void>;
      sftpTransferResume?: (request: SftpTransferResumeRequest) => Promise<void>;
      sftpTransferRetry?: (request: SftpTransferRetryRequest) => Promise<TransferJob>;
      sftpTransferList?: () => Promise<SftpTransferListResponse>;
      sftpTransferResolveConflict?: (request: SftpTransferResolveConflictRequest) => Promise<void>;
      onSftpEvent?: (listener: (event: SftpEvent) => void) => () => void;
      sftpBookmarksList?: (request: SftpBookmarkListRequest) => Promise<SftpBookmark[]>;
      sftpBookmarksUpsert?: (request: SftpBookmarkUpsertRequest) => Promise<SftpBookmark>;
      sftpBookmarksRemove?: (request: SftpBookmarkRemoveRequest) => Promise<void>;
      sftpBookmarksReorder?: (request: SftpBookmarkReorderRequest) => Promise<void>;
      fsList?: (request: FsListRequest) => Promise<FsListResponse>;
      fsStat?: (request: FsPathRequest) => Promise<FsEntry>;
      fsGetHome?: () => Promise<{ path: string }>;
      fsGetDrives?: () => Promise<FsGetDrivesResponse>;
      fsListSshKeys?: () => Promise<string[]>;
      fsShowSaveDialog?: (options?: { defaultPath?: string; filters?: Array<{ name: string; extensions: string[] }> }) => Promise<string | null>;
      fsShowOpenDialog?: (options?: { title?: string; defaultPath?: string; filters?: Array<{ name: string; extensions: string[] }>; directory?: boolean }) => Promise<string | null>;
      fsOpenItem?: (request: { path: string }) => Promise<void>;
      fsOpenTerminalDirectory?: (request: { kind: "logs" | "recordings" | "sftp-delete-backups"; path?: string }) => Promise<void>;
      fsShowInFolder?: (request: { path: string }) => Promise<void>;
      fsTrash?: (request: { path: string }) => Promise<void>;
      fsRename?: (request: { oldPath: string; newPath: string }) => Promise<void>;
      fsCopy?: (request: { paths: string[]; targetDirectory: string }) => Promise<void>;
      workspaceSave?: (request: SaveWorkspaceRequest) => Promise<{ success: boolean }>;
      workspaceLoad?: (request: LoadWorkspaceRequest) => Promise<WorkspaceRecord | null>;
      workspaceList?: () => Promise<WorkspaceRecord[]>;
      workspaceRemove?: (request: RemoveWorkspaceRequest) => Promise<void>;
      workspaceSaveLast?: (layout: WorkspaceLayout) => Promise<void>;
      workspaceLoadLast?: () => Promise<WorkspaceRecord | null>;
      sshKeysList?: () => Promise<SshKeyInfo[]>;
      sshKeysGenerate?: (request: GenerateSshKeyRequest) => Promise<{ path: string }>;
      sshKeysGetFingerprint?: (request: GetFingerprintRequest) => Promise<{ fingerprint: string | null }>;
      sshKeysRemove?: (request: RemoveSshKeyRequest) => Promise<void>;
      sshKeysConvertPpk?: (request: ConvertPpkRequest) => Promise<ConvertPpkResponse>;
      sftpSyncStart?: (request: SftpSyncStartRequest) => Promise<{ syncId: string }>;
      sftpSyncStop?: (request: SftpSyncStopRequest) => Promise<void>;
      sftpSyncList?: () => Promise<{ syncs: SftpSyncStatus[] }>;
      onSftpSyncEvent?: (listener: (event: SftpSyncEvent) => void) => () => void;
      hostPortForwardList?: (request: ListHostPortForwardsRequest) => Promise<HostPortForwardRecord[]>;
      hostPortForwardUpsert?: (request: UpsertHostPortForwardRequest) => Promise<HostPortForwardRecord>;
      hostPortForwardRemove?: (request: RemoveHostPortForwardRequest) => Promise<boolean>;
      hostPortForwardReorder?: (request: ReorderHostPortForwardsRequest) => Promise<void>;
      connectionPoolStats?: () => Promise<ConnectionPoolStats[]>;
      startPortForward?: (request: StartPortForwardRequest) => Promise<{ id: string }>;
      stopPortForward?: (request: StopPortForwardRequest) => Promise<void>;
      listPortForwards?: () => Promise<PortForwardRecord[]>;
      opListVaults?: () => Promise<OpListVaultsResponse>;
      opListItems?: (request: OpListItemsRequest) => Promise<OpListItemsResponse>;
      opGetItemFields?: (request: OpGetItemFieldsRequest) => Promise<OpGetItemFieldsResponse>;
      editorOpen?: (request: EditorOpenRequest) => Promise<void>;
      onEditorOpenFile?: (listener: (event: EditorOpenFile) => void) => () => void;
      onEditorSessionClosed?: (listener: (event: EditorSessionClosed) => void) => () => void;
      pluginsList?: () => Promise<Array<{
        manifest: {
          formatVersion: 1; id: string; name: string; version: string; apiVersion: string; entrypoint: string; description: string;
          permissions: string[]; contributions: string[]; dataImports?: string[];
          ui?: { placement?: "workspace.tab" | "workspace.secondarySidebar" | "workspace.panel"; slots?: Array<"sidebar.navigation" | "terminal.toolbar" | "workspace.tab" | "workspace.secondarySidebar" | "workspace.panel" | "workspace.header">; icon?: string; workspaceToolbar?: boolean; hostContextMenu?: boolean };
        };
        installedAt: string;
        grantedPermissions: string[];
        enabled: boolean;
        runtimeAvailable: true;
      }>>;
      internalPluginsList?: () => Promise<Array<{ id: string; enabled: boolean; kind: "core" | "optional" }>>;
      internalPluginsSetEnabled?: (request: { id: string; enabled: boolean }) => Promise<{ restartRequired: boolean }>;
      internalPluginsInvoke?: (request: { pluginId: string; method: string; payload: unknown }) => Promise<unknown>;
      pluginsInstall?: (locale?: "en" | "zh-CN") => Promise<{
        token: string;
        action: "install" | "update";
        manifest: {
          formatVersion: 1; id: string; name: string; version: string; apiVersion: string; entrypoint: string; description: string;
          permissions: string[]; contributions: string[];
        };
      } | null>;
      pluginsInstallSelected?: (token: string) => Promise<{
        manifest: { formatVersion: 1; id: string; name: string; version: string; apiVersion: string; entrypoint: string; description: string; permissions: string[]; contributions: string[] };
        installedAt: string; grantedPermissions: string[]; enabled: boolean; runtimeAvailable: true;
      }>;
      pluginsCancelInstall?: (token: string) => Promise<void>;
      pluginsSetEnabled?: (request: { id: string; enabled: boolean }) => Promise<{ restartRequired: boolean }>;
      pluginsUpdate?: (id: string) => Promise<{
        manifest: { formatVersion: 1; id: string; name: string; version: string; apiVersion: string; entrypoint: string; description: string; permissions: string[]; contributions: string[] };
        installedAt: string; grantedPermissions: string[]; enabled: boolean; runtimeAvailable: true;
      } | null>;
      pluginsRestart?: () => Promise<void>;
      pluginsRuntime?: (id: string) => Promise<{
        manifest: {
          id: string; name: string; version: string; description: string;
          apiVersion: string; entrypoint: string; permissions: string[]; contributions: string[]; dataImports?: string[];
          ui?: { placement?: "workspace.tab" | "workspace.secondarySidebar" | "workspace.panel"; slots?: Array<"sidebar.navigation" | "terminal.toolbar" | "workspace.tab" | "workspace.secondarySidebar" | "workspace.panel" | "workspace.header">; icon?: string; workspaceToolbar?: boolean; hostContextMenu?: boolean };
        };
        grantedPermissions: string[];
        source: string;
      }>;
      pluginsInvoke?: (request: { id: string; method: string; args: unknown[] }) => Promise<unknown>;
      pluginsSetPermissions?: (request: { id: string; permissions: string[] }) => Promise<void>;
      pluginsUninstall?: (id: string) => Promise<void>;
      loggingStart?: (request: StartLoggingRequest) => Promise<void>;
      loggingStop?: (request: StopLoggingRequest) => Promise<void>;
      loggingGetState?: (request: GetLoggingStateRequest) => Promise<LoggingStateResponse>;
      recordingStart?: (request: StartRecordingRequest) => Promise<SessionRecordingRecord>;
      recordingStop?: (request: StopRecordingRequest) => Promise<SessionRecordingRecord | null>;
      recordingGetState?: (request: GetRecordingStateRequest) => Promise<RecordingStateResponse>;
      recordingList?: () => Promise<SessionRecordingRecord[]>;
      recordingDelete?: (request: DeleteRecordingRequest) => Promise<DeleteRecordingResponse>;
      recordingGetFrames?: (request: GetRecordingFramesRequest) => Promise<RecordingFramesResponse>;
      recordingExport?: (request: ExportRecordingRequest) => Promise<ExportRecordingResponse>;
      exportHosts?: (request: ExportHostsRequest) => Promise<{ exported: number }>;
      scanPuttySessions?: () => Promise<ScanPuttyResponse>;
      scanSshManager?: () => Promise<ScanSshManagerResponse>;
      importSshManager?: (request: ImportSshManagerRequest) => Promise<ImportSshManagerResponse>;
      hostFingerprintLookup?: (request: HostFingerprintLookupRequest) => Promise<HostFingerprintRecord | null>;
      hostFingerprintTrust?: (request: HostFingerprintTrustRequest) => Promise<HostFingerprintRecord>;
      hostFingerprintRemove?: (request: HostFingerprintRemoveRequest) => Promise<void>;
      onKeyboardInteractive?: (listener: (request: KeyboardInteractiveRequest) => void) => () => void;
      keyboardInteractiveRespond?: (response: KeyboardInteractiveResponse) => Promise<void>;
      backupCreate?: (request: CreateBackupRequest) => Promise<CreateBackupResponse>;
      backupRestore?: (request: RestoreBackupRequest) => Promise<RestoreBackupResponse>;
      backupList?: () => Promise<ListBackupsResponse>;
      backupShowOpenDialog?: () => Promise<string | null>;
      sftpDragOut?: (request: SftpDragOutRequest) => Promise<SftpDragOutResponse>;
      sftpStartNativeDragOut?: (request: SftpDragOutRequest) => void;
      tmuxProbe?: (request: { hostId: string }) => Promise<{ sessions: Array<{ name: string; windowCount: number; createdAt: string; attached: boolean }> }>;
      setAppTheme?: (theme: "light" | "dark") => Promise<void>;
      setAppMenuLocale?: (locale: "en" | "zh-CN") => Promise<void>;
      onCloseConfirmation?: (listener: (event: { count: number }) => void) => () => void;
      respondToCloseConfirmation?: (shouldClose: boolean) => void;
      checkForUpdates?: () => Promise<void>;
      downloadUpdate?: () => Promise<void>;
      installUpdate?: () => Promise<void>;
      openUpdateRelease?: () => Promise<void>;
      getUpdateState?: () => Promise<UpdateState>;
      onUpdateState?: (listener: (state: UpdateState) => void) => () => void;
      getPathForFile?: (file: File) => string;
    };
  }
}

export {};
