import { getBuiltinPluginDefinition } from "../../../../../plugins/builtin/catalog";

export function PluginIcon({ pluginId, iconPath, size = 16 }: { pluginId?: string; iconPath?: string; size?: number }) {
  const path = iconPath ?? (pluginId ? getBuiltinPluginDefinition(pluginId)?.icon : undefined);
  return <svg width={size} height={size} viewBox="0 0 24 24" fill="none" aria-hidden="true" className="shrink-0">
    <path d={path ?? "M9 3h6v5h5v7h-5v6H9v-6H3V8h6z"} stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
  </svg>;
}
