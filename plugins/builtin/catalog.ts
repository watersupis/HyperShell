export interface BuiltinPluginDefinition {
  id: string;
  title: string;
  description: string;
  rendererEntry: string;
  ipcOwner: string;
  icon: string;
  kind: "core" | "optional";
  featureIds: readonly string[];
  transports?: readonly string[];
  legacyTabTypes?: readonly string[];
}

export const builtinPluginCatalog: readonly BuiltinPluginDefinition[] = [
  {
    id: "ssh",
    title: "SSH",
    description: "Connect to remote hosts with interactive SSH terminals.",
    rendererEntry: "workbench/editor-area/terminal/TerminalPane",
    ipcOwner: "ssh",
    icon: "M4 6h16v12H4z M7 9l3 3-3 3m6 0h4",
    kind: "core",
    featureIds: ["sshTransport", "hosts"],
    transports: ["ssh"],
  },
  {
    id: "sftp",
    title: "SFTP",
    description: "Browse, transfer, synchronize, and edit remote files.",
    rendererEntry: "plugins/builtin/sftp/ui/SftpTab",
    ipcOwner: "sftp",
    icon: "M3 7h7l2 2h9v11H3z M3 7V4h7l2 3",
    kind: "optional",
    featureIds: ["sftp"],
    transports: ["sftp"],
    legacyTabTypes: ["sftp"],
  },
  {
    id: "local-terminal",
    title: "Local Terminal",
    description: "Launch local shells and WSL distributions.",
    rendererEntry: "workbench/editor-area/terminal/TerminalPane",
    ipcOwner: "local-terminal",
    icon: "M3 5h18v14H3z M6 9l3 3-3 3m6 0h5",
    kind: "optional",
    featureIds: ["localProfiles", "localShellTransport"],
    transports: ["local"],
  },
  {
    id: "serial",
    title: "Serial",
    description: "Connect to serial ports and manage serial profiles.",
    rendererEntry: "plugins/builtin/serial/ui/SerialSidebar",
    ipcOwner: "serial",
    icon: "M4 7h16v10H4z M7 4v3m5-3v3m5-3v3M7 17v3m5-3v3m5-3v3",
    kind: "optional",
    featureIds: ["serialProfiles", "serialTransport"],
    transports: ["serial"],
  },
  {
    id: "recording",
    title: "Session Recording",
    description: "Record terminal sessions and browse or replay saved recordings.",
    rendererEntry: "plugins/builtin/session-recording/ui/RecordingPluginContribution",
    ipcOwner: "recording",
    icon: "M4 4h16v16H4z M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
    kind: "core",
    featureIds: ["sessionRecording"],
  },
  {
    id: "tunnels",
    title: "Tunnels",
    description: "Create and manage SSH port forwards.",
    rendererEntry: "plugins/builtin/tunnels/ui/TunnelManagerPanel",
    ipcOwner: "tunnels",
    icon: "M3 7h7m4 10h7M7 3l-4 4 4 4m10 2 4 4-4 4M10 7v10h4",
    kind: "optional",
    featureIds: ["portForward"],
  },
  {
    id: "quick-command-center",
    title: "Quick Command Center",
    description: "Manage reusable commands and send them to terminal sessions.",
    rendererEntry: "plugins/builtin/quick-command-center/ui/QuickCommandCenter",
    ipcOwner: "quick-command-center",
    icon: "M4 5h16v14H4z M7 9l3 3-3 3m7-6-2 6",
    kind: "optional",
    featureIds: ["quickCommandCenter"],
  },
  {
    id: "agent-bridge",
    title: "MCP",
    description: "Expose saved SSH hosts to Claude Code, Codex, and Antigravity via a local MCP server without revealing IPs or passwords.",
    rendererEntry: "plugins/builtin/agent-bridge/ui/AgentBridgeSettingsPage",
    ipcOwner: "agent-bridge",
    icon: "M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3zm0 9l8-4.5M12 12v9M12 12L4 7.5",
    kind: "optional",
    featureIds: ["agentBridge"],
  },
];

export function getBuiltinPluginDefinition(id: string): BuiltinPluginDefinition | undefined {
  return builtinPluginCatalog.find((plugin) => plugin.id === id);
}

export function isBuiltinPluginTab(tab: { pluginId?: string; type?: string }): boolean {
  return builtinPluginCatalog.some((plugin) =>
    tab.pluginId === plugin.id || Boolean(tab.type && plugin.legacyTabTypes?.includes(tab.type))
  );
}
