import { useMemo, useState } from "react";
import {
  DndContext,
  closestCenter,
  KeyboardSensor,
  PointerSensor,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import {
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import type { LocalProfileRecord } from "@hypershell/shared";
import type { PluginContextMenuAction, PluginUiHostServices } from "@hypershell/plugin-api";
import { LocalProfileIcon } from "./LocalProfileIcon";

export interface SidebarLocalListProps {
  profiles: LocalProfileRecord[];
  onConnect: (profile: LocalProfileRecord) => void;
  onReorder: (items: Array<{ id: string; sortOrder: number }>) => void;
  onRescan: () => void;
  showHidden: boolean;
  onToggleShowHidden: () => void;
  onToggleHidden: (profile: LocalProfileRecord, hidden: boolean) => void;
  onNew: () => void;
  onEdit: (profile: LocalProfileRecord) => void;
  onDelete: (profile: LocalProfileRecord) => void;
  ContextMenuComponent: PluginUiHostServices["ui"]["ContextMenu"];
  ConfirmDialogComponent: PluginUiHostServices["ui"]["ConfirmDialog"];
  translate: (key: string) => string;
}

function SortableLocalItem({
  profile,
  showHidden,
  selected,
  onConnect,
  onSelect,
  onContextMenu,
}: {
  profile: LocalProfileRecord;
  showHidden: boolean;
  selected: boolean;
  onConnect: (profile: LocalProfileRecord) => void;
  onSelect: (profile: LocalProfileRecord) => void;
  onContextMenu: (event: React.MouseEvent, profile: LocalProfileRecord) => void;
}) {
  const { attributes, listeners, setNodeRef, setActivatorNodeRef, transform, transition, isDragging } = useSortable({
    id: profile.id,
  });

  const style = {
    transform: CSS.Transform.toString(transform),
    transition,
    opacity: isDragging ? 0.4 : 1,
  };

  const rowContent = (
    <>
      <LocalProfileIcon icon={profile.icon} className="h-3.5 w-3.5 shrink-0 text-text-muted" />
      <div className="min-w-0 flex-1 flex items-center gap-1.5">
        <span className="truncate text-[13px] font-medium leading-tight text-text-primary">
          {profile.name}
        </span>
        {/* `color` is a palette key ("red", "blue", …), not a CSS colour — the
            .color-swatch-* classes resolve it against the active theme's
            --host-* variables, exactly as the host list does. */}
        {profile.color && (
          <span
            className={`color-swatch color-swatch-${profile.color} h-2 w-2 shrink-0 rounded-full`}
          />
        )}
        {showHidden && profile.isHidden && (
          <span className="shrink-0 rounded-full border border-border px-1.5 py-0 text-[10px] leading-4 text-text-muted">
            hidden
          </span>
        )}
      </div>
    </>
  );

  return (
    <div
      ref={setNodeRef}
      style={style}
      className="group relative flex items-center gap-1 px-1 py-0.5"
      onContextMenu={(event) => onContextMenu(event, profile)}
    >
      <button
        type="button"
        ref={setActivatorNodeRef}
        {...attributes}
        {...listeners}
        onClick={() => onSelect(profile)}
        onDoubleClick={() => profile.isAvailable && onConnect(profile)}
        aria-pressed={selected}
        aria-disabled={!profile.isAvailable}
        aria-label={profile.name}
        className={`relative flex min-w-0 flex-1 touch-none cursor-grab items-center gap-2.5 rounded-md border-l-2 px-2 py-1.5 text-left text-sm transition-all duration-150 active:cursor-grabbing ${
          selected
            ? "border-accent bg-accent/10"
            : "border-transparent hover:border-accent/50 hover:bg-base-700/60"
        } ${profile.isAvailable ? "" : "opacity-50"} ${isDragging ? "z-10 shadow-raised" : ""}`}
        title={profile.isAvailable ? profile.executable : `${profile.executable} — unavailable`}
      >
        {rowContent}
      </button>
    </div>
  );
}

export function SidebarLocalList({
  profiles,
  onConnect,
  onReorder,
  onRescan,
  showHidden,
  onToggleShowHidden,
  onToggleHidden,
  onNew,
  onEdit,
  onDelete,
  ContextMenuComponent,
  ConfirmDialogComponent,
  translate: t,
}: SidebarLocalListProps) {
  const [selectedProfileId, setSelectedProfileId] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    profile: LocalProfileRecord;
  } | null>(null);
  const [pendingDelete, setPendingDelete] = useState<LocalProfileRecord | null>(null);
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates })
  );

  const visibleProfiles = useMemo(() => {
    const list = showHidden ? profiles : profiles.filter((p) => !p.isHidden);
    return [...list].sort((a, b) => a.sortOrder - b.sortOrder);
  }, [profiles, showHidden]);

  const itemIds = useMemo(() => visibleProfiles.map((p) => p.id), [visibleProfiles]);

  function handleDragEnd(event: DragEndEvent) {
    const { active, over } = event;
    if (!over || active.id === over.id) return;

    const oldIndex = visibleProfiles.findIndex((p) => p.id === active.id);
    const newIndex = visibleProfiles.findIndex((p) => p.id === over.id);
    if (oldIndex === -1 || newIndex === -1) return;

    const reordered = [...visibleProfiles];
    const [moved] = reordered.splice(oldIndex, 1);
    reordered.splice(newIndex, 0, moved);

    onReorder(reordered.map((p, i) => ({ id: p.id, sortOrder: i })));
  }

  const contextActions = (profile: LocalProfileRecord): PluginContextMenuAction[] => [
    {
      label: t("Connect"),
      disabled: !profile.isAvailable,
      action: () => onConnect(profile),
      icon: (
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path d="M5 3l8 5-8 5V3Z" fill="currentColor" />
        </svg>
      ),
    },
    { label: "", action: () => {}, separator: true },
    {
      label: t("Edit local profile"),
      action: () => onEdit(profile),
      icon: (
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path d="M11.5 2.5 13.5 4.5 5 13H3v-2l8.5-8.5Z" stroke="currentColor" strokeWidth="1.3" strokeLinejoin="round" />
        </svg>
      ),
    },
    {
      label: t(profile.isHidden ? "Show local profile" : "Hide local profile"),
      action: () => onToggleHidden(profile, !profile.isHidden),
    },
    {
      label: t("Delete"),
      action: () => setPendingDelete(profile),
      danger: true,
    },
  ];

  return (
    <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={handleDragEnd}>
      <div className="flex items-center gap-1 px-1 pb-1 shrink-0">
        <button
          type="button"
          onClick={onNew}
          className="h-7 rounded-md border border-border bg-base-750/70 px-2 text-[11px] text-text-secondary hover:border-accent/35 hover:text-text-primary transition-colors"
          title={t("New local profile")}
        >
          {t("New")}
        </button>
        <button
          type="button"
          onClick={onRescan}
          className="h-7 rounded-md border border-border bg-base-750/70 px-2 text-[11px] text-text-secondary hover:border-accent/35 hover:text-text-primary transition-colors"
          title={t("Rescan for local shells")}
        >
          {t("Rescan")}
        </button>
        <button
          type="button"
          onClick={onToggleShowHidden}
          aria-pressed={showHidden}
          className={`h-7 rounded-md border px-2 text-[11px] transition-colors ${
            showHidden
              ? "border-accent/45 bg-accent/15 text-text-primary"
              : "border-border bg-base-750/70 text-text-secondary hover:border-accent/35 hover:text-text-primary"
          }`}
          title={t(showHidden ? "Hide hidden profiles" : "Show hidden profiles")}
        >
          {t(showHidden ? "Hide hidden" : "Show hidden")}
        </button>
      </div>

      <div className="space-y-0.5 px-1">
        <SortableContext items={itemIds} strategy={verticalListSortingStrategy}>
          {visibleProfiles.map((profile) => (
            <SortableLocalItem
              key={profile.id}
              profile={profile}
              showHidden={showHidden}
              selected={selectedProfileId === profile.id}
              onConnect={onConnect}
              onSelect={(item) => setSelectedProfileId(item.id)}
              onContextMenu={(event, item) => {
                event.preventDefault();
                setSelectedProfileId(item.id);
                setContextMenu({ x: event.clientX, y: event.clientY, profile: item });
              }}
            />
          ))}
        </SortableContext>

        {visibleProfiles.length === 0 && (
          <div className="px-2 py-6 text-xs text-text-muted text-center">
            No local shells found
          </div>
        )}
      </div>
      {contextMenu && (
        <ContextMenuComponent
          x={contextMenu.x}
          y={contextMenu.y}
          actions={contextActions(contextMenu.profile)}
          onClose={() => setContextMenu(null)}
        />
      )}
      <ConfirmDialogComponent
        open={pendingDelete !== null}
        title={t("Delete local profile")}
        message={pendingDelete ? t("Delete local profile {name}?").replace("{name}", pendingDelete.name) : ""}
        description={pendingDelete?.source === "detected" ? t("Detected shells are removed from this list and can be restored by rescanning.") : undefined}
        confirmLabel={t("Delete")}
        cancelLabel={t("Cancel")}
        variant="danger"
        onConfirm={() => {
          if (pendingDelete) onDelete(pendingDelete);
          setPendingDelete(null);
        }}
        onCancel={() => setPendingDelete(null)}
      />
    </DndContext>
  );
}
