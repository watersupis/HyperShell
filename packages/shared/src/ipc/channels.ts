export const sessionChannels = {
  open: "session:open",
  resize: "session:resize",
  write: "session:write",
  close: "session:close",
  list: "session:list",
  event: "session:event",
  setSignals: "session:set-signals",
  hostStats: "session:host-stats",
  saveState: "session:save-state",
  loadSavedState: "session:load-saved-state",
  clearSavedState: "session:clear-saved-state"
} as const;

export const hostChannels = {
  list: "hosts:list",
  upsert: "hosts:upsert",
  remove: "hosts:remove",
  importSshConfig: "hosts:import-ssh-config",
  reorder: "hosts:reorder",
  exportHosts: "hosts:export",
  scanPutty: "hosts:scan-putty",
  scanSshManager: "hosts:scan-ssh-manager",
  importSshManager: "hosts:import-ssh-manager",
  setStatusTargets: "hosts:set-status-targets",
  status: "hosts:status",
  getConnectionInfo: "hosts:get-connection-info",
} as const;

export const settingsChannels = {
  get: "settings:get",
  update: "settings:update"
} as const;

export const trayChannels = {
  show: "tray:show",
  hide: "tray:hide",
  quickConnect: "tray:quick-connect"
} as const;

export const portForwardChannels = {
  start: "port-forward:start",
  stop: "port-forward:stop",
  list: "port-forward:list"
} as const;

export const groupChannels = {
  list: "groups:list",
  upsert: "groups:upsert",
  remove: "groups:remove"
} as const;

export const tagChannels = {
  list: "tags:list",
  upsert: "tags:upsert",
  remove: "tags:remove",
  getHostTags: "tags:get-host-tags",
  setHostTags: "tags:set-host-tags",
} as const;

export const serialProfileChannels = {
  list: "serial-profiles:list",
  upsert: "serial-profiles:upsert",
  remove: "serial-profiles:remove",
  listPorts: "serial-profiles:list-ports"
} as const;

export const localProfileChannels = {
  list: "local-profiles:list",
  upsert: "local-profiles:upsert",
  remove: "local-profiles:remove",
  setHidden: "local-profiles:set-hidden",
  reorder: "local-profiles:reorder",
  rescan: "local-profiles:rescan",
  getEnvVars: "local-profiles:get-env-vars"
} as const;

export const hostProfileChannels = {
  list: "host-profiles:list",
  upsert: "host-profiles:upsert",
  remove: "host-profiles:remove",
} as const;

export const hostEnvVarChannels = {
  list: "host-env-vars:list",
  replace: "host-env-vars:replace",
} as const;

export const workspaceChannels = {
  save: "workspace:save",
  load: "workspace:load",
  list: "workspace:list",
  remove: "workspace:remove",
  saveLast: "workspace:save-last",
  loadLast: "workspace:load-last",
} as const;

export const sshKeyChannels = {
  list: "ssh-keys:list",
  generate: "ssh-keys:generate",
  getFingerprint: "ssh-keys:get-fingerprint",
  remove: "ssh-keys:remove",
  convertPpk: "ssh-keys:convert-ppk",
} as const;

export const fsChannels = {
  list: "fs:list",
  stat: "fs:stat",
  getHome: "fs:get-home",
  getDrives: "fs:get-drives",
  listSshKeys: "fs:list-ssh-keys",
  showSaveDialog: "fs:show-save-dialog",
  showOpenDialog: "fs:show-open-dialog",
  openItem: "fs:open-item",
  openTerminalDirectory: "fs:open-terminal-directory",
  showInFolder: "fs:show-in-folder",
  trash: "fs:trash",
  rename: "fs:rename",
  copy: "fs:copy",
} as const;

export const hostPortForwardChannels = {
  list: "host-port-forward:list",
  upsert: "host-port-forward:upsert",
  remove: "host-port-forward:remove",
  reorder: "host-port-forward:reorder",
} as const;

export const connectionPoolChannels = {
  stats: "connection-pool:stats",
} as const;

export const networkChannels = {
  status: "network:status",
} as const;

export const opChannels = {
  listVaults: "op:list-vaults",
  listItems: "op:list-items",
  getItemFields: "op:get-item-fields",
} as const;

export const editorChannels = {
  openEditor: "editor:open",
  openFile: "editor:open-file",
  sessionClosed: "editor:session-closed",
} as const;

export const pluginChannels = {
  list: "plugins:list",
  install: "plugins:install",
  installSelected: "plugins:install-selected",
  cancelInstall: "plugins:cancel-install",
  update: "plugins:update",
  restart: "plugins:restart",
  setEnabled: "plugins:set-enabled",
  setPermissions: "plugins:set-permissions",
  uninstall: "plugins:uninstall",
  runtime: "plugins:runtime",
  invoke: "plugins:invoke",
} as const;

export const internalPluginChannels = {
  list: "internal-plugins:list",
  setEnabled: "internal-plugins:set-enabled",
  invoke: "internal-plugins:invoke",
} as const;

export const loggingChannels = {
  start: "logging:start",
  stop: "logging:stop",
  getState: "logging:get-state",
} as const;

export const projectLogChannels = {
  append: "project-logs:append",
  list: "project-logs:list",
  clear: "project-logs:clear",
  event: "project-logs:event",
} as const;

export const recordingChannels = {
  start: "recording:start",
  stop: "recording:stop",
  getState: "recording:get-state",
  list: "recording:list",
  delete: "recording:delete",
  getFrames: "recording:get-frames",
  export: "recording:export",
} as const;

export const hostFingerprintChannels = {
  lookup: "host-fingerprint:lookup",
  trust: "host-fingerprint:trust",
  remove: "host-fingerprint:remove",
} as const;

export const backupChannels = {
  create: "backup:create",
  restore: "backup:restore",
  list: "backup:list",
  showOpenDialog: "backup:show-open-dialog",
} as const;

export const tmuxChannels = {
  probe: "tmux:probe",
} as const;

export const appChannels = {
  setTheme: "app:set-theme",
  setMenuLocale: "app:set-menu-locale",
  closeConfirmation: "app:close-confirmation",
  closeConfirmationResponse: "app:close-confirmation-response",
} as const;

export const updateChannels = {
  check: "updates:check",
  download: "updates:download",
  install: "updates:install",
  openRelease: "updates:open-release",
  getState: "updates:get-state",
  state: "updates:state",
} as const;

export const ipcChannels = {
  session: sessionChannels,
  hosts: hostChannels,
  settings: settingsChannels,
  tray: trayChannels,
  portForward: portForwardChannels,
  groups: groupChannels,
  tags: tagChannels,
  serialProfiles: serialProfileChannels,
  localProfiles: localProfileChannels,
  hostProfiles: hostProfileChannels,
  hostEnvVars: hostEnvVarChannels,
  workspace: workspaceChannels,
  fs: fsChannels,
  sshKeys: sshKeyChannels,
  hostPortForward: hostPortForwardChannels,
  connectionPool: connectionPoolChannels,
  network: networkChannels,
  op: opChannels,
  editor: editorChannels,
  plugins: pluginChannels,
  internalPlugins: internalPluginChannels,
  logging: loggingChannels,
  projectLogs: projectLogChannels,
  recording: recordingChannels,
  hostFingerprint: hostFingerprintChannels,
  backup: backupChannels,
  tmux: tmuxChannels,
  app: appChannels,
  update: updateChannels,
} as const;
