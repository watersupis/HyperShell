import type { PluginUiContribution } from "@hypershell/plugin-api";
import { AGENT_BRIDGE_PLUGIN_ID } from "./types";

export const agentBridgeUiContribution: PluginUiContribution = {
  id: AGENT_BRIDGE_PLUGIN_ID,
  getSettingsPages: () => [{
    id: "agent-bridge",
    title: "MCP",
    load: () =>
      import("./ui/AgentBridgeSettingsPage").then((module) => ({
        default: module.AgentBridgeSettingsPage,
      })),
  }],
};
