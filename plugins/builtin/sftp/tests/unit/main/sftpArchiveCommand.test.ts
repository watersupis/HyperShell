import { describe, expect, it } from "vitest";
import { buildExtractCommand } from "../../../main/sftpIpc";

describe("buildExtractCommand", () => {
  it.each(["backup.tar", "backup.tar.gz", "backup.tgz", "backup.tar.bz2", "backup.tbz2", "backup.tar.xz", "backup.txz", "backup.tar.zst", "backup.tar.lzma", "backup.tar.lz", "backup.tar.lz4", "backup.tar.br", "backup.zip", "backup.lzma", "backup.lz", "backup.lz4", "backup.br"])("supports %s", (name) => {
    expect(buildExtractCommand(`/var/tmp/${name}`)).toContain("mkdir -p -- '/var/tmp'");
  });

  it("quotes paths and refuses to overwrite existing single-stream decompression output", () => {
    const command = buildExtractCommand("/tmp/a' b.txt.gz", "/tmp/out dir");
    expect(command).toContain("'/tmp/a'\\'' b.txt.gz'");
    expect(command).toContain("test ! -e '/tmp/out dir/a'\\'' b.txt'");
  });

  it("rejects unknown archive formats", () => {
    expect(() => buildExtractCommand("/tmp/file.rar")).toThrow("Unsupported archive format");
  });
});
