import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable, Writable } from "node:stream";
import { afterAll, describe, expect, it, vi } from "vitest";

import { createSftpTransport, type SftpConnectionOptions } from "../../../../main/sftp/sftpTransport";

type Cb = (err?: Error | null) => void;
type StatCb = (err: Error | undefined, stats: unknown) => void;

const validOptions: SftpConnectionOptions = {
  hostname: "example.com",
  port: 22,
  username: "testuser",
  authMethod: "password",
  password: "testpass",
};

/** Wires a fake SFTP session through the pool path, same as the atomicWrite tests. */
async function connectWithSession(session: Record<string, unknown>) {
  const fakeClient = {
    sftp(callback: (error: Error | undefined, sftpSession?: unknown) => void) {
      callback(undefined, session);
    },
  };
  const pool = {
    acquire: () => Promise.resolve({ connectionId: "conn-1", consumerId: "consumer-1", client: fakeClient }),
    release: () => {},
    destroy() {},
    destroyAll() {},
    getStats() {
      return [];
    },
  };

  const transport = createSftpTransport("test-session", validOptions, { pool: pool as never });
  await transport.connect();
  return transport;
}

const statMissing = (_p: string, cb: StatCb) => cb(new Error("no such file"), undefined);

/** A real Writable that collects chunks, so `pipe()` from a real fs read stream works. */
function collectingWriteStream(chunks: Buffer[]): Writable {
  return new Writable({
    write(chunk: Buffer, _encoding, callback) {
      chunks.push(chunk);
      callback();
    },
  });
}

const localDir = mkdtempSync(join(tmpdir(), "hypershell-upload-test-"));
afterAll(() => rmSync(localDir, { recursive: true, force: true }));

function localFile(name: string, content: string): string {
  const filePath = join(localDir, name);
  writeFileSync(filePath, content);
  return filePath;
}

describe("upload", () => {
  it("streams through a random-suffix sibling temp file and renames it into place", async () => {
    const writeStreamPaths: string[] = [];
    const chunks: Buffer[] = [];
    const renameCalls: Array<{ from: string; to: string }> = [];
    const session = {
      lstat: statMissing,
      stat: statMissing,
      createWriteStream: (path: string) => {
        writeStreamPaths.push(path);
        return collectingWriteStream(chunks);
      },
      rename: (from: string, to: string, cb: Cb) => {
        renameCalls.push({ from, to });
        cb(null);
      },
      unlink: (_p: string, cb: Cb) => cb(null),
    };

    const transport = await connectWithSession(session);
    await transport.upload(localFile("plain.txt", "hello world"), "/dir/plain.txt");

    expect(writeStreamPaths).toHaveLength(1);
    expect(writeStreamPaths[0]).toMatch(/^\/dir\/\.plain\.txt\.hypershell-[0-9a-f]{12}\.tmp$/);
    expect(Buffer.concat(chunks).toString()).toBe("hello world");
    expect(renameCalls).toEqual([{ from: writeStreamPaths[0], to: "/dir/plain.txt" }]);
  });

  it("uses a deterministic temp name when the caller opts into resume", async () => {
    const writeStreamPaths: string[] = [];
    const session = {
      lstat: statMissing,
      stat: statMissing,
      createWriteStream: (path: string) => {
        writeStreamPaths.push(path);
        return collectingWriteStream([]);
      },
      rename: (_f: string, _t: string, cb: Cb) => cb(null),
      unlink: (_p: string, cb: Cb) => cb(null),
    };

    const transport = await connectWithSession(session);
    await transport.upload(localFile("det.txt", "data"), "/dir/det.txt", { resumeOffset: 0 });

    expect(writeStreamPaths).toEqual(["/dir/.det.txt.hypershell-upload.tmp"]);
  });

  it("continues an interrupted upload when the partial temp file matches resumeOffset", async () => {
    const openCalls: Array<{ path: string; options?: { start?: number; flags?: string } }> = [];
    const chunks: Buffer[] = [];
    const progress: number[] = [];
    const session = {
      lstat: statMissing,
      stat: (path: string, cb: StatCb) =>
        path.endsWith(".hypershell-upload.tmp")
          ? cb(undefined, { size: 4, mode: 0o100644, mtime: 0 })
          : cb(new Error("no such file"), undefined),
      createWriteStream: (path: string, options?: { start?: number; flags?: string }) => {
        openCalls.push({ path, options });
        return collectingWriteStream(chunks);
      },
      rename: (_f: string, _t: string, cb: Cb) => cb(null),
      unlink: (_p: string, cb: Cb) => cb(null),
    };

    const transport = await connectWithSession(session);
    await transport.upload(localFile("resume.txt", "0123456789"), "/dir/resume.txt", {
      resumeOffset: 4,
      onProgress: (bytes) => progress.push(bytes),
    });

    expect(openCalls).toEqual([
      { path: "/dir/.resume.txt.hypershell-upload.tmp", options: { start: 4, flags: "r+" } },
    ]);
    expect(Buffer.concat(chunks).toString()).toBe("456789");
    // Progress is cumulative — it includes the bytes the previous attempt wrote.
    expect(progress.at(-1)).toBe(10);
  });

  it("starts over from zero when the partial temp file does not match resumeOffset", async () => {
    const openCalls: Array<{ path: string; options?: unknown }> = [];
    const chunks: Buffer[] = [];
    const session = {
      lstat: statMissing,
      stat: (path: string, cb: StatCb) =>
        path.endsWith(".hypershell-upload.tmp")
          ? cb(undefined, { size: 7, mode: 0o100644, mtime: 0 })
          : cb(new Error("no such file"), undefined),
      createWriteStream: (path: string, options?: unknown) => {
        openCalls.push({ path, options });
        return collectingWriteStream(chunks);
      },
      rename: (_f: string, _t: string, cb: Cb) => cb(null),
      unlink: (_p: string, cb: Cb) => cb(null),
    };

    const transport = await connectWithSession(session);
    await transport.upload(localFile("stale.txt", "0123456789"), "/dir/stale.txt", { resumeOffset: 4 });

    expect(openCalls).toHaveLength(1);
    expect(openCalls[0].options).toBeUndefined();
    expect(Buffer.concat(chunks).toString()).toBe("0123456789");
  });

  it("carries the original file's mode onto the temp file before the rename", async () => {
    const chmodCalls: Array<{ path: string; mode: number }> = [];
    const session = {
      lstat: statMissing,
      stat: (path: string, cb: StatCb) =>
        path === "/dir/mode.txt"
          ? cb(undefined, { size: 3, mode: 0o100600, mtime: 0 })
          : cb(new Error("no such file"), undefined),
      chmod: (path: string, mode: number, cb: Cb) => {
        chmodCalls.push({ path, mode });
        cb(null);
      },
      createWriteStream: () => collectingWriteStream([]),
      rename: (_f: string, _t: string, cb: Cb) => cb(null),
      unlink: (_p: string, cb: Cb) => cb(null),
    };

    const transport = await connectWithSession(session);
    await transport.upload(localFile("mode.txt", "abc"), "/dir/mode.txt");

    expect(chmodCalls).toHaveLength(1);
    expect(chmodCalls[0].mode).toBe(0o600);
    expect(chmodCalls[0].path).toMatch(/\.hypershell-[0-9a-f]{12}\.tmp$/);
  });

  it("removes the temp file when a non-resumable upload fails mid-stream", async () => {
    const unlinkCalls: string[] = [];
    const session = {
      lstat: statMissing,
      stat: statMissing,
      createWriteStream: () =>
        new Writable({
          write(_chunk, _encoding, callback) {
            callback(new Error("quota exceeded"));
          },
        }),
      unlink: (path: string, cb: Cb) => {
        unlinkCalls.push(path);
        cb(null);
      },
    };

    const transport = await connectWithSession(session);

    await expect(
      transport.upload(localFile("fail.txt", "data"), "/dir/fail.txt")
    ).rejects.toThrow("quota exceeded");
    expect(unlinkCalls).toHaveLength(1);
    expect(unlinkCalls[0]).toMatch(/^\/dir\/\.fail\.txt\.hypershell-[0-9a-f]{12}\.tmp$/);
  });

  it("keeps the partial temp file when a resumable upload fails mid-stream", async () => {
    const unlinkCalls: string[] = [];
    const session = {
      lstat: statMissing,
      stat: statMissing,
      createWriteStream: () =>
        new Writable({
          write(_chunk, _encoding, callback) {
            callback(new Error("connection reset"));
          },
        }),
      unlink: (path: string, cb: Cb) => {
        unlinkCalls.push(path);
        cb(null);
      },
    };

    const transport = await connectWithSession(session);

    await expect(
      transport.upload(localFile("keep.txt", "data"), "/dir/keep.txt", { resumeOffset: 0 })
    ).rejects.toThrow("connection reset");
    expect(unlinkCalls).toHaveLength(0);
  });

  it("removes the resumable temp file when the local source is missing", async () => {
    const unlinked: string[] = [];
    const session = {
      lstat: statMissing,
      stat: statMissing,
      createWriteStream: () => collectingWriteStream([]),
      rename: (_from: string, _to: string, cb: Cb) => cb(new Error("unexpected rename")),
      unlink: (path: string, cb: Cb) => {
        unlinked.push(path);
        cb(null);
      },
    };

    const transport = await connectWithSession(session);
    await expect(transport.upload(join(localDir, "missing-source.txt"), "/dir/missing-source.txt", {
      resumeOffset: 0,
    })).rejects.toMatchObject({ code: "ENOENT" });

    expect(unlinked).toContain("/dir/.missing-source.txt.hypershell-upload.tmp");
  });

  it("cleans stale resumable artifacts when a parallel upload source is missing during preflight", async () => {
    const unlinked: string[] = [];
    const session = {
      lstat: statMissing,
      stat: statMissing,
      unlink: (path: string, cb: Cb) => {
        unlinked.push(path);
        cb(null);
      },
    };

    const transport = await connectWithSession(session);
    await expect(transport.upload(join(localDir, "missing-parallel-source.txt"), "/dir/missing-parallel-source.txt", {
      resumeOffset: 0,
      chunkConcurrency: 2,
    })).rejects.toMatchObject({ code: "ENOENT" });

    expect(unlinked).toContain("/dir/.missing-parallel-source.txt.hypershell-upload.tmp");
    expect(unlinked.some((path) => /\.hypershell-upload-[0-9a-f]{12}\.manifest$/.test(path))).toBe(true);
  });

  it("rejects on abort and keeps a resumable partial for the next attempt", async () => {
    const unlinkCalls: string[] = [];
    const abortController = new AbortController();
    const session = {
      lstat: statMissing,
      stat: statMissing,
      createWriteStream: () =>
        new Writable({
          write(_chunk, _encoding, _callback) {
            // Never complete the write — abort lands mid-flight.
            abortController.abort();
          },
        }),
      unlink: (path: string, cb: Cb) => {
        unlinkCalls.push(path);
        cb(null);
      },
    };

    const transport = await connectWithSession(session);

    await expect(
      transport.upload(localFile("abort.txt", "data"), "/dir/abort.txt", {
        resumeOffset: 0,
        signal: abortController.signal,
      })
    ).rejects.toThrow("Upload aborted");
    expect(unlinkCalls).toHaveLength(0);
  });

  it("writes independent file ranges concurrently before the final rename", async () => {
    const content = "0123456789".repeat(20000);
    const path = localFile("parallel.txt", content);
    const writes: Array<{ position: number; length: number }> = [];
    const remoteBytes = Buffer.alloc(content.length);
    let activeWrites = 0;
    let maxActiveWrites = 0;
    const session = {
      lstat: statMissing,
      stat: (filePath: string, cb: StatCb) => filePath !== "/dir/parallel.txt"
        ? cb(undefined, { size: content.length, mode: 0o100644, mtime: 0 })
        : cb(new Error("no such file"), undefined),
      createWriteStream: () => collectingWriteStream([]),
      open: (filePath: string, mode: string, cb: (err: Error | undefined, handle: Buffer) => void) => cb(undefined, Buffer.from(`${filePath}|${mode}`)),
      write: (_handle: Buffer, buffer: Buffer, offset: number, length: number, position: number, cb: Cb) => {
        writes.push({ position, length });
        activeWrites += 1;
        maxActiveWrites = Math.max(maxActiveWrites, activeWrites);
        setTimeout(() => {
          buffer.copy(remoteBytes, position, offset, offset + length);
          activeWrites -= 1;
          cb(null);
        }, 5);
      },
      read: (handle: Buffer, buffer: Buffer, offset: number, length: number, position: number, cb: (error: Error | null, bytesRead: number) => void) => {
        if (!handle.toString().endsWith("|r")) {
          cb(new Error("handle is not open for reading"), 0);
          return;
        }
        const bytesRead = Math.max(0, Math.min(length, remoteBytes.length - position));
        remoteBytes.copy(buffer, offset, position, position + bytesRead);
        cb(null, bytesRead);
      },
      close: (_handle: Buffer, cb: Cb) => cb(null),
      rename: (_from: string, _to: string, cb: Cb) => cb(null),
      unlink: (_path: string, cb: Cb) => cb(null)
    };

    const transport = await connectWithSession(session);
    await transport.upload(path, "/dir/parallel.txt", { chunkConcurrency: 4, chunkSize: 64 * 1024 });

    expect(writes.length).toBeGreaterThan(1);
    expect(maxActiveWrites).toBeGreaterThan(1);
    expect(Buffer.compare(remoteBytes, Buffer.from(content))).toBe(0);
  });

  it("refuses to commit a parallel upload when final read-back verification fails", async () => {
    const content = Buffer.from("verified payload");
    const path = localFile("parallel-corrupt.txt", content.toString());
    const remoteBytes = Buffer.alloc(content.length);
    const rename = vi.fn((_from: string, _to: string, cb: Cb) => cb(null));
    const session = {
      lstat: statMissing,
      stat: (filePath: string, cb: StatCb) => filePath.endsWith(".hypershell-upload.tmp")
        ? cb(undefined, { size: remoteBytes.length, mode: 0o100644, mtime: 0 })
        : cb(new Error("no such file"), undefined),
      createWriteStream: () => collectingWriteStream([]),
      open: (filePath: string, mode: string, cb: (error: Error | undefined, handle: Buffer) => void) => cb(undefined, Buffer.from(`${filePath}|${mode}`)),
      write: (_handle: Buffer, buffer: Buffer, offset: number, length: number, position: number, cb: Cb) => {
        buffer.copy(remoteBytes, position, offset, offset + length);
        remoteBytes[0] ^= 0xff;
        cb(null);
      },
      read: (handle: Buffer, buffer: Buffer, offset: number, length: number, position: number, cb: (error: Error | null, bytesRead: number) => void) => {
        if (!handle.toString().endsWith("|r")) {
          cb(new Error("handle is not open for reading"), 0);
          return;
        }
        const bytesRead = Math.max(0, Math.min(length, remoteBytes.length - position));
        remoteBytes.copy(buffer, offset, position, position + bytesRead);
        cb(null, bytesRead);
      },
      close: (_handle: Buffer, cb: Cb) => cb(null),
      rename,
      unlink: (_filePath: string, cb: Cb) => cb(null)
    };

    const transport = await connectWithSession(session);
    await expect(transport.upload(path, "/dir/parallel-corrupt.txt", { resumeOffset: 0, chunkConcurrency: 2, chunkSize: 64 * 1024 }))
      .rejects.toThrow("Parallel upload final verification failed");
    expect(rename.mock.calls.some(([, targetPath]) => targetPath === "/dir/parallel-corrupt.txt")).toBe(false);
  });

  it("resumes parallel uploads from manifest-confirmed ranges", async () => {
    const content = Buffer.from("0123456789".repeat(20000));
    const path = localFile("parallel-resume.txt", content.toString());
    const files = new Map<string, Buffer>();
    const firstAttemptPositions: number[] = [];
    const retriedPositions: number[] = [];
    let failOnce = true;
    const stat = (filePath: string, cb: StatCb) => {
      const value = files.get(filePath);
      if (!value) return cb(new Error("no such file"), undefined);
      cb(undefined, { size: value.length, mode: 0o100644, mtime: 0 });
    };
    const createWriteStream = (filePath: string, options?: { start?: number }) => {
      let position = options?.start ?? 0;
      return new Writable({
        write(chunk: Buffer, _encoding, callback) {
          const previous = files.get(filePath) ?? Buffer.alloc(0);
          const next = Buffer.alloc(Math.max(previous.length, position + chunk.length));
          previous.copy(next);
          chunk.copy(next, position);
          files.set(filePath, next);
          position += chunk.length;
          callback();
        }
      });
    };
    const session = {
      lstat: statMissing,
      stat,
      createWriteStream,
      createReadStream: (filePath: string, options?: { start?: number }) => {
        const value = files.get(filePath) ?? Buffer.alloc(0);
        return Readable.from(value.subarray(options?.start ?? 0));
      },
      open: (filePath: string, _mode: string, cb: (err: Error | undefined, handle: Buffer) => void) => {
        if (!files.has(filePath)) files.set(filePath, Buffer.alloc(0));
        cb(undefined, Buffer.from(filePath));
      },
      write: (handle: Buffer, buffer: Buffer, offset: number, length: number, position: number, cb: Cb) => {
        const targetPath = handle.toString();
        const positions = failOnce ? firstAttemptPositions : retriedPositions;
        positions.push(position);
        if (failOnce && position === 65536) {
          failOnce = false;
          cb(new Error("connection reset"));
          return;
        }
        const previous = files.get(targetPath) ?? Buffer.alloc(0);
        const next = Buffer.alloc(Math.max(previous.length, position + length));
        previous.copy(next);
        buffer.copy(next, position, offset, offset + length);
        files.set(targetPath, next);
        cb(null);
      },
      read: (handle: Buffer, buffer: Buffer, offset: number, length: number, position: number, cb: (error: Error | null, bytesRead: number) => void) => {
        const value = files.get(handle.toString()) ?? Buffer.alloc(0);
        const bytesRead = Math.max(0, Math.min(length, value.length - position));
        value.copy(buffer, offset, position, position + bytesRead);
        cb(null, bytesRead);
      },
      close: (_handle: Buffer, cb: Cb) => cb(null),
      rename: (from: string, to: string, cb: Cb) => {
        const value = files.get(from);
        if (!value) return cb(new Error("no such file"));
        files.set(to, value);
        files.delete(from);
        cb(null);
      },
      unlink: (filePath: string, cb: Cb) => {
        files.delete(filePath);
        cb(null);
      }
    };

    const transport = await connectWithSession(session);
    await expect(transport.upload(path, "/dir/parallel-resume.txt", {
      resumeOffset: 0,
      chunkConcurrency: 2,
      chunkSize: 65536
    })).rejects.toThrow("connection reset");
    const persistedBeforeRetry = new Set(firstAttemptPositions.filter((position) => position !== 65536));
    await transport.upload(path, "/dir/parallel-resume.txt", {
      resumeOffset: 0,
      chunkConcurrency: 2,
      chunkSize: 65536
    });

    expect(retriedPositions.some((position) => persistedBeforeRetry.has(position))).toBe(false);
    expect(files.get("/dir/parallel-resume.txt")).toEqual(content);
  });
});
