import { describe, expect, it } from "vitest";

import {
  compactPath,
  formatDate,
  formatFileSize,
  getSftpEntryType,
  getFileIcon,
  sortEntries
} from "../../../../ui/utils/fileUtils";

describe("fileUtils", () => {
  it("compacts the middle of long paths while preserving their endpoints", () => {
    expect(compactPath("C:\\Users\\Admin\\AppData\\Roaming\\profile\\file.dat"))
      .toBe("C:/Users/Admin/…/profile/file.dat");
    expect(compactPath("/www/file.txt")).toBe("/www/file.txt");
  });

  it("formats file sizes", () => {
    expect(formatFileSize(0)).toBe("0 B");
    expect(formatFileSize(1024)).toBe("1.0 KB");
    expect(formatFileSize(1048576)).toBe("1.0 MB");
    expect(formatFileSize(1073741824)).toBe("1.0 GB");
  });

  it("classifies remote entries consistently for lists and properties", () => {
    expect(getSftpEntryType({ name: "notes.txt", isDirectory: false })).toBe("text file");
    expect(getSftpEntryType({ name: "archive.tar.gz", isDirectory: false })).toBe("archive");
    expect(getSftpEntryType({ name: "upload.bin.part", isDirectory: false })).toBe("temporary file");
    expect(getSftpEntryType({ name: "tool", isDirectory: false, permissions: 0o755 })).toBe("executable");
    expect(getSftpEntryType({ name: "link", isDirectory: false, entryType: "symlink" })).toBe("symlink");
  });

  it("uses configured display types for local and remote filenames", () => {
    const mappings = ".py=Python file|Python 文件\n.tar.gz=archive|压缩包\n.go=Go 文件";
    expect(getSftpEntryType({ name: "script.py", isDirectory: false }, mappings, "en")).toBe("Python file");
    expect(getSftpEntryType({ name: "script.py", isDirectory: false }, mappings, "zh-CN")).toBe("Python 文件");
    expect(getSftpEntryType({ name: "script.py", isDirectory: false, permissions: 0o755 }, mappings, "zh-CN")).toBe("Python 文件");
    expect(getSftpEntryType({ name: "backup.tar.gz", isDirectory: false }, mappings, "en")).toBe("archive");
    expect(getSftpEntryType({ name: "backup.tar.gz", isDirectory: false }, mappings, "zh-CN")).toBe("压缩包");
    expect(getSftpEntryType({ name: "main.go", isDirectory: false }, mappings, "en")).toBe("Go 文件");
    expect(getSftpEntryType({ name: "script.py", isDirectory: true }, mappings)).toBe("directory");
    expect(getSftpEntryType({ name: "notes.txt", isDirectory: false }, mappings)).toBe("text file");
  });

  it("formats dates", () => {
    const date = "2026-04-06T12:00:00.000Z";
    const result = formatDate(date);
    expect(result).toContain("2026");
  });

  it("returns correct file icons", () => {
    expect(getFileIcon("test.ts", false)).toBe("file-code");
    expect(getFileIcon("photo.png", false)).toBe("file-image");
    expect(getFileIcon("docs", true)).toBe("folder");
  });

  it("sorts entries by name ascending", () => {
    const entries = [
      { name: "banana", path: "/banana", size: 0, modifiedAt: "", isDirectory: false },
      { name: "apple", path: "/apple", size: 0, modifiedAt: "", isDirectory: true }
    ];
    const sorted = sortEntries(entries, "name", "asc");

    expect(sorted[0].name).toBe("apple");
    expect(sorted[1].name).toBe("banana");
  });
});
