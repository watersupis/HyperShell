import type { PluginContextMenuAction as ContextMenuAction } from "@hypershell/plugin-api";

export interface EditorContextSnapshot {
  hasSelection: boolean;
  canUndo: boolean;
  canRedo: boolean;
  canSave: boolean;
}

export interface EditorContextHandlers {
  onCut: () => void;
  onCopy: () => void;
  onPaste: () => void;
  onSelectAll: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onFind: () => void;
  onGotoLine: () => void;
  onSave: () => void;
}

const separator: ContextMenuAction = { separator: true, label: "", action: () => {} };

export function buildEditorContextActions(
  snapshot: EditorContextSnapshot,
  handlers: EditorContextHandlers,
  t: (key: string) => string = (key) => key
): ContextMenuAction[] {
  return [
    { label: t("Cut"), shortcut: "Ctrl+X", action: handlers.onCut, disabled: !snapshot.hasSelection },
    { label: t("Copy"), shortcut: "Ctrl+C", action: handlers.onCopy, disabled: !snapshot.hasSelection },
    { label: t("Paste"), shortcut: "Ctrl+V", action: handlers.onPaste },
    separator,
    { label: t("Select All"), shortcut: "Ctrl+A", action: handlers.onSelectAll },
    separator,
    { label: t("Undo"), shortcut: "Ctrl+Z", action: handlers.onUndo, disabled: !snapshot.canUndo },
    { label: t("Redo"), shortcut: "Ctrl+Y", action: handlers.onRedo, disabled: !snapshot.canRedo },
    separator,
    { label: t("Find / Replace"), shortcut: "Ctrl+F", action: handlers.onFind },
    { label: t("Go to Line"), action: handlers.onGotoLine },
    separator,
    { label: t("Save"), shortcut: "Ctrl+S", action: handlers.onSave, disabled: !snapshot.canSave },
  ];
}
