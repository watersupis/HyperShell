import {
  ipcChannels,
  projectLogAppendRequestSchema,
  projectLogClearRequestSchema,
  projectLogEntrySchema,
  projectLogListRequestSchema,
} from "@hypershell/shared";
import type { ProjectLogAppendRequest, ProjectLogEntry, ProjectLogListRequest } from "@hypershell/shared";
import { z } from "zod";
import type { PreloadIpcRenderer, PreloadLogger } from "./types";
import { createSubscription } from "./subscription";

export interface ProjectLogsApi {
  projectLogAppend(request: ProjectLogAppendRequest): Promise<ProjectLogEntry>;
  projectLogsList(request?: ProjectLogListRequest): Promise<ProjectLogEntry[]>;
  projectLogsClear(): Promise<void>;
  onProjectLog(listener: (entry: ProjectLogEntry) => void): () => void;
}

export function createProjectLogsApi(ipcRenderer: PreloadIpcRenderer, logger: PreloadLogger): ProjectLogsApi {
  return {
    async projectLogAppend(request) {
      const raw = await ipcRenderer.invoke(ipcChannels.projectLogs.append, projectLogAppendRequestSchema.parse(request));
      return projectLogEntrySchema.parse(raw);
    },
    async projectLogsList(request = {}) {
      const raw = await ipcRenderer.invoke(ipcChannels.projectLogs.list, projectLogListRequestSchema.parse(request));
      return z.array(projectLogEntrySchema).parse(raw);
    },
    async projectLogsClear() {
      await ipcRenderer.invoke(ipcChannels.projectLogs.clear, projectLogClearRequestSchema.parse(undefined));
    },
    onProjectLog: createSubscription(ipcRenderer, logger, ipcChannels.projectLogs.event, "onProjectLog", "project log", projectLogEntrySchema),
  };
}
