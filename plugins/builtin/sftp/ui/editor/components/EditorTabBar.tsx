import { useStore } from "zustand";
import type { EditorState } from "../stores/editorStore";
import type { StoreApi } from "zustand/vanilla";

interface EditorTabBarProps {
  store: StoreApi<EditorState>;
  onCloseTab: (tabId: string) => void;
  t: (key: string) => string;
}

export function EditorTabBar({ store, onCloseTab, t }: EditorTabBarProps) {
  const tabs = useStore(store, (s) => s.tabs);
  const activeTabId = useStore(store, (s) => s.activeTabId);
  const setActiveTab = useStore(store, (s) => s.setActiveTab);

  return (
    <div className="flex items-center overflow-x-auto border-b border-base-700 bg-base-800">
      {tabs.map((tab) => (
        <div
          key={tab.id}
          className={`group flex items-center border-r border-base-700 transition-colors ${
            tab.id === activeTabId
              ? "bg-base-900 text-text-primary"
              : "text-text-secondary hover:bg-base-700/50 hover:text-text-primary"
          }`}
        >
          <button type="button" className="flex min-w-0 items-center gap-2 px-3 py-2 text-sm" onClick={() => setActiveTab(tab.id)}>
            <span className="max-w-[160px] truncate font-mono text-xs">{tab.fileName}</span>
          </button>
          {tab.dirty && (
            <span className="h-2 w-2 rounded-full bg-yellow-400" title={t("Modified")} />
          )}
          <button
            type="button"
            aria-label={`${t("Close")} ${tab.fileName}`}
            className="mr-2 rounded px-1 opacity-0 group-hover:opacity-100 hover:bg-base-700 hover:text-red-400 focus:opacity-100"
            onClick={(e) => {
              e.stopPropagation();
              onCloseTab(tab.id);
            }}
            title={t("Close")}
          >
            &times;
          </button>
        </div>
      ))}
    </div>
  );
}
