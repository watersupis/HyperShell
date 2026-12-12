export type SortColumn = "name" | "size" | "modifiedAt" | "permissions";
export type SortDirection = "asc" | "desc";

export interface SortableEntry {
  name: string;
  size: number;
  modifiedAt: string;
  isDirectory: boolean;
  permissions?: number;
}

export interface TypedFileEntry {
  name: string;
  isDirectory: boolean;
  permissions?: number;
  entryType?: "symlink" | "fifo" | "socket" | "block-device" | "character-device";
}

export function getSftpEntryType(entry: TypedFileEntry, customMappings = "", locale: "en" | "zh-CN" = "en"): string {
  if (entry.entryType) return entry.entryType;
  if (entry.isDirectory) return "directory";
  const fileName = entry.name.toLowerCase();
  const customType = customMappings.split(/\r?\n/).map((line) => {
    const separator = line.indexOf("=");
    if (separator < 0) return null;
    const mappedExtension = line.slice(0, separator).trim().replace(/^\*?\./, "").toLowerCase();
    const labels = line.slice(separator + 1).split("|").map((part) => part.trim());
    const label = locale === "zh-CN" ? (labels[1] || labels[0]) : labels[0];
    return mappedExtension && fileName.endsWith(`.${mappedExtension}`) && label
      ? { extension: mappedExtension, label }
      : null;
  }).filter((mapping): mapping is { extension: string; label: string } => mapping !== null)
    .sort((left, right) => right.extension.length - left.extension.length)[0]?.label;
  if (customType) return customType;

  const extension = fileName.split(".").pop() ?? "";
  if ((entry.permissions ?? 0) & 0o111) return "executable";
  if (["part", "tmp", "swp", "bak", "temp"].includes(extension)) return "temporary file";
  if (["zip", "7z", "rar", "tar", "gz", "bz2", "xz", "zst", "tgz"].includes(extension)) return "archive";
  if (["png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "tif", "tiff"].includes(extension)) return "image";
  if (["mp4", "mkv", "mov", "avi", "webm", "m4v", "wmv"].includes(extension)) return "video";
  if (["mp3", "wav", "flac", "aac", "ogg", "m4a", "opus"].includes(extension)) return "audio";
  if (["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "rtf"].includes(extension)) return "document";
  if (["ts", "tsx", "js", "jsx", "mjs", "cjs", "py", "go", "rs", "c", "h", "cpp", "hpp", "java", "kt", "swift", "sh", "bash", "zsh", "php", "rb", "lua", "sql", "html", "css", "scss", "json", "yaml", "yml", "toml", "xml"].includes(extension)) return "code";
  if (["txt", "md", "log", "csv", "ini", "cfg", "conf", "env"].includes(extension)) return "text file";
  return "file";
}

export function formatFileSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return "0 B";
  }

  const units = ["B", "KB", "MB", "GB", "TB"];
  const unitIndex = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1
  );
  const size = bytes / Math.pow(1024, unitIndex);
  const precision = unitIndex === 0 ? 0 : 1;

  return `${size.toFixed(precision)} ${units[unitIndex]}`;
}

export function formatDate(isoDate: string): string {
  const date = new Date(isoDate);
  if (Number.isNaN(date.getTime())) {
    return isoDate;
  }

  return date.toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit"
  });
}

const FILE_ICON_MAP: Record<string, string> = {
  ts: "file-code",
  tsx: "file-code",
  js: "file-code",
  jsx: "file-code",
  json: "file-code",
  yaml: "file-text",
  yml: "file-text",
  toml: "file-code",
  xml: "file-code",
  html: "file-code",
  css: "file-code",
  md: "file-text",
  txt: "file-text",
  log: "file-text",
  csv: "file-text",
  ini: "file-text",
  cfg: "file-text",
  conf: "file-text",
  png: "file-image",
  jpg: "file-image",
  jpeg: "file-image",
  gif: "file-image",
  svg: "file-image",
  webp: "file-image",
  ico: "file-image",
  bmp: "file-image",
  zip: "file-archive",
  tar: "file-archive",
  gz: "file-archive",
  "7z": "file-archive",
  rar: "file-archive",
  bz2: "file-archive",
  xz: "file-archive",
  py: "file-code",
  go: "file-code",
  rs: "file-code",
  c: "file-code",
  cpp: "file-code",
  h: "file-code",
  java: "file-code",
  sh: "file-code",
  bash: "file-code",
  zsh: "file-code",
  rb: "file-code",
  php: "file-code",
  sql: "file-code",
  r: "file-code",
  lua: "file-code",
  pdf: "file-text"
};

export function getFileIcon(name: string, isDirectory: boolean): string {
  if (isDirectory) {
    return "folder";
  }

  const extension = name.split(".").pop()?.toLowerCase() ?? "";
  return FILE_ICON_MAP[extension] ?? "file";
}

function toTimeValue(value: string): number {
  const time = new Date(value).getTime();
  return Number.isNaN(time) ? 0 : time;
}

function compareValues(
  left: SortableEntry,
  right: SortableEntry,
  column: SortColumn
): number {
  switch (column) {
    case "name":
      return left.name.localeCompare(right.name, undefined, {
        sensitivity: "base",
        numeric: true
      });
    case "size":
      return left.size - right.size;
    case "modifiedAt":
      return toTimeValue(left.modifiedAt) - toTimeValue(right.modifiedAt);
    case "permissions":
      return (left.permissions ?? 0) - (right.permissions ?? 0);
    default:
      return 0;
  }
}

export function sortEntries<T extends SortableEntry>(
  entries: T[],
  column: SortColumn,
  direction: SortDirection
): T[] {
  const sorted = [...entries].sort((left, right) => {
    if (left.isDirectory !== right.isDirectory) {
      return left.isDirectory ? -1 : 1;
    }

    const comparison = compareValues(left, right, column);
    if (comparison !== 0) {
      return direction === "asc" ? comparison : -comparison;
    }

    const fallback = left.name.localeCompare(right.name, undefined, {
      sensitivity: "base",
      numeric: true
    });
    return direction === "asc" ? fallback : -fallback;
  });

  return sorted;
}

export function getParentPath(path: string): string {
  if (!path) {
    return "/";
  }

  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
  if (normalized.length === 0) {
    return "/";
  }

  if (/^[a-zA-Z]:$/.test(normalized)) {
    return `${normalized}\\`;
  }

  const lastSeparator = normalized.lastIndexOf("/");
  if (lastSeparator <= 0) {
    return normalized.startsWith("/") ? "/" : "";
  }

  return normalized.slice(0, lastSeparator);
}

export function compactPath(path: string, visibleSegments = 4): string {
  const normalized = path.replace(/\\/g, "/");
  const drive = normalized.match(/^([a-zA-Z]:)\//)?.[1];
  const absolute = normalized.startsWith("/");
  const pathWithoutDrive = drive ? normalized.slice(drive.length + 1) : normalized;
  const segments = pathWithoutDrive.split("/").filter(Boolean);
  if (segments.length <= visibleSegments) return path;

  const headCount = Math.max(1, visibleSegments - 2);
  const compacted = [...segments.slice(0, headCount), "…", ...segments.slice(-2)].join("/");
  if (drive) return `${drive}/${compacted}`;
  return absolute ? `/${compacted}` : compacted;
}

export function decodeBase64Utf8(value: string): string {
  const binary = atob(value);
  const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

export function joinRemotePath(base: string, name: string): string {
  const normalizedBase = base.replace(/\\/g, "/").replace(/\/+$/, "");
  if (!normalizedBase) {
    return `/${name}`;
  }

  return `${normalizedBase}/${name}`;
}
