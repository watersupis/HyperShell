import type { PluginTabRequest } from "@hypershell/plugin-api";

export function findSftpTabForHost(
  tabs: readonly PluginTabRequest[],
  hostId: string,
): PluginTabRequest | undefined {
  return tabs.find((tab) =>
    (tab.hostId === hostId || (tab.transport === "sftp" && tab.profileId === hostId)) &&
    (tab.pluginId === "sftp" || tab.transport === "sftp")
  );
}

const pendingConnections = new Map<string, Promise<string | null>>();

export function activateExistingSftpTab(
  tabs: readonly PluginTabRequest[],
  hostId: string,
  allowMultiple: boolean,
  activateTab: (sessionId: string) => void,
): boolean {
  if (allowMultiple) return false;
  const existing = findSftpTabForHost(tabs, hostId);
  if (!existing) return false;
  activateTab(existing.sessionId);
  return true;
}

export function connectSftpOncePerHost(
  hostId: string,
  allowMultiple: boolean,
  connect: () => Promise<string | null>,
): Promise<string | null> {
  if (allowMultiple) return connect();
  const pending = pendingConnections.get(hostId);
  if (pending) return pending;
  const connection = connect().finally(() => {
    if (pendingConnections.get(hostId) === connection) pendingConnections.delete(hostId);
  });
  pendingConnections.set(hostId, connection);
  return connection;
}
