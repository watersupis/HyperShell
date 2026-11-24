import { create } from "zustand";
import type { PluginSidebarHeaderControl } from "@hypershell/plugin-api";

export interface PluginSidebarHeaderContribution {
  pluginId: string;
  registrationId: string;
  controls: PluginSidebarHeaderControl[];
  onAction: (id: string, value?: string) => void;
}

interface SecondarySidebarLayoutState {
  width: number;
  setWidth: (width: number) => void;
  headerContribution: PluginSidebarHeaderContribution | null;
  setHeaderContribution: (contribution: PluginSidebarHeaderContribution | null) => void;
}

export const useSecondarySidebarLayoutStore = create<SecondarySidebarLayoutState>((set) => ({
  width: 380,
  setWidth: (width) => set({ width: Math.max(280, Math.min(720, width)) }),
  headerContribution: null,
  setHeaderContribution: (headerContribution) => set({ headerContribution }),
}));
