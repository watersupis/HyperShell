import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Readable } from "node:stream";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { createTransferManager } from "../../../../main/sftp/transferManager";

describe("TransferManager", () => {
  let manager: ReturnType<typeof createTransferManager>;
  const mockSftpTransport = {
    stat: vi.fn().mockResolvedValue({ size: 1024, isDirectory: false }),
    createReadStream: vi.fn(),
    upload: vi.fn().mockResolvedValue(undefined),
    list: vi.fn().mockResolvedValue([])
  };

  beforeEach(() => {
    manager = createTransferManager();
  });

  it("queues transfer jobs", () => {
    const jobs = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "upload",
        localPath: "C:\\file.txt",
        remotePath: "/file.txt",
        isDirectory: false
      }
    ]);

    expect(jobs).toHaveLength(1);
    expect(jobs[0].status).toBe("queued");
  });

  it("runs multiple upload jobs concurrently when configured", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-concurrency-test-"));
    const paths = [join(dir, "one.txt"), join(dir, "two.txt")];
    paths.forEach((path) => writeFileSync(path, "payload"));

    let activeUploads = 0;
    let maxActiveUploads = 0;
    let releaseUploads!: () => void;
    const uploadsReleased = new Promise<void>((resolve) => { releaseUploads = resolve; });
    const transport = {
      ...mockSftpTransport,
      stat: vi.fn().mockRejectedValue(new Error("missing")),
      upload: vi.fn(async () => {
        activeUploads += 1;
        maxActiveUploads = Math.max(maxActiveUploads, activeUploads);
        if (maxActiveUploads === 2) releaseUploads();
        await uploadsReleased;
        activeUploads -= 1;
      })
    };
    manager = createTransferManager({ autoStart: true, maxConcurrent: 2 });

    try {
      const jobs = manager.enqueue("sftp-1", transport as any, paths.map((localPath, index) => ({
        type: "upload" as const,
        localPath,
        remotePath: `/file-${index}.txt`,
        isDirectory: false
      })));
      await uploadsReleased;
      await vi.waitFor(() => expect(manager.list().filter((job) => job.status === "completed")).toHaveLength(2));
      expect(maxActiveUploads).toBe(2);
      expect(jobs).toHaveLength(2);
    } finally {
      releaseUploads();
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("renames a conflicting upload with a copy suffix", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-copy-test-"));
    const localPath = join(dir, "file.txt");
    writeFileSync(localPath, "payload");
    const uploadedPaths: string[] = [];
    const transport = {
      ...mockSftpTransport,
      stat: vi.fn(async (remotePath: string) => {
        if (remotePath === "/file.txt") return { size: 7, isDirectory: false };
        throw new Error("missing");
      }),
      upload: vi.fn(async (_path: string, remotePath: string) => { uploadedPaths.push(remotePath); })
    };
    manager = createTransferManager({ autoStart: true, maxConcurrent: 1 });
    const [job] = manager.enqueue("sftp-1", transport as any, [
      { type: "upload", localPath, remotePath: "/file.txt", isDirectory: false }
    ]);

    try {
      await vi.waitFor(() => expect(manager.list()[0]?.status).toBe("paused"));
      expect(manager.list()[0]?.userInitiated).toBe(false);
      manager.resolveConflict(job.transferId, "rename");
      await vi.waitFor(() => expect(manager.list()[0]?.status).toBe("completed"));
      expect(uploadedPaths).toEqual(["/file - 副本.txt"]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("scopes apply-to-all conflict decisions to one batch", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-conflict-scope-test-"));
    const localPath = join(dir, "file.txt");
    writeFileSync(localPath, "payload");
    const transport = {
      ...mockSftpTransport,
      stat: vi.fn().mockResolvedValue({ size: 7, isDirectory: false }),
      upload: vi.fn().mockResolvedValue(undefined)
    };
    manager = createTransferManager({ autoStart: true, maxConcurrent: 1 });

    try {
      const [first] = manager.enqueue("sftp-1", transport as any, [
        { type: "upload", localPath, remotePath: "/file.txt", isDirectory: false }
      ]);
      await vi.waitFor(() => expect(manager.list()[0]?.status).toBe("paused"));
      manager.resolveConflict(first.transferId, "overwrite", true);
      await vi.waitFor(() => expect(manager.list()[0]?.status).toBe("completed"));

      const [second] = manager.enqueue("sftp-1", transport as any, [
        { type: "upload", localPath, remotePath: "/file.txt", isDirectory: false }
      ]);
      await vi.waitFor(() => expect(manager.list().find((job) => job.transferId === second.transferId)?.status).toBe("paused"));
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("uses a preflight conflict choice without opening a runtime conflict prompt", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-preflight-test-"));
    const localPath = join(dir, "file.txt");
    writeFileSync(localPath, "payload");
    const transport = {
      ...mockSftpTransport,
      stat: vi.fn().mockResolvedValue({ size: 7, isDirectory: false }),
      upload: vi.fn().mockResolvedValue(undefined)
    };
    manager = createTransferManager({ autoStart: true, maxConcurrent: 1 });
    const events: string[] = [];
    manager.onEvent((event) => { if (event.kind === "transfer-conflict") events.push(event.transferId); });

    try {
      const [job] = manager.enqueue("sftp-1", transport as any, [{
        type: "upload", localPath, remotePath: "/file.txt", isDirectory: false, conflictResolution: "overwrite"
      }]);
      await vi.waitFor(() => expect(manager.list().find((item) => item.transferId === job.transferId)?.status).toBe("completed"));
      expect(events).toEqual([]);
      expect(transport.upload).toHaveBeenCalledOnce();
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("keeps the preflight overwrite choice when a transfer is paused and resumed", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-pause-conflict-choice-"));
    const localPath = join(dir, "file.txt");
    writeFileSync(localPath, "payload");
    let uploadAttempts = 0;
    const transport = {
      ...mockSftpTransport,
      stat: vi.fn().mockResolvedValue({ size: 7, isDirectory: false }),
      upload: vi.fn(async (_local: string, _remote: string, options?: { signal?: AbortSignal }) => {
        uploadAttempts += 1;
        if (uploadAttempts === 1) {
          await new Promise<void>((resolve, reject) => {
            if (options?.signal?.aborted) return reject(new Error("Upload aborted"));
            options?.signal?.addEventListener("abort", () => reject(new Error("Upload aborted")), { once: true });
          });
        }
      })
    };
    manager = createTransferManager({ autoStart: true, maxConcurrent: 1 });
    const conflicts: string[] = [];
    manager.onEvent((event) => { if (event.kind === "transfer-conflict") conflicts.push(event.transferId); });

    try {
      const [job] = manager.enqueue("sftp-1", transport as any, [{
        type: "upload", localPath, remotePath: "/file.txt", isDirectory: false, conflictResolution: "overwrite"
      }]);
      await vi.waitFor(() => expect(uploadAttempts).toBe(1));
      manager.pause(job.transferId);
      await vi.waitFor(() => expect(manager.list()[0]?.status).toBe("paused"));
      manager.resume(job.transferId);
      await vi.waitFor(() => expect(["completed", "failed"]).toContain(manager.list()[0]?.status));

      expect(manager.list()[0]?.error).toBeUndefined();
      expect(manager.list()[0]?.status).toBe("completed");
      expect(uploadAttempts).toBe(2);
      expect(conflicts).toEqual([]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("reports upload file size while the job is queued", () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-queue-test-"));
    const localPath = join(dir, "file.txt");
    writeFileSync(localPath, "payload");

    try {
      const [job] = manager.enqueue("sftp-1", mockSftpTransport as any, [
        { type: "upload", localPath, remotePath: "/file.txt", isDirectory: false }
      ]);

      expect(job.totalBytes).toBe(7);
      expect(job.status).toBe("queued");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("cleans resumable artifacts when the upload source is already missing", async () => {
    const cleanupUploadArtifacts = vi.fn().mockResolvedValue(undefined);
    const transport = { ...mockSftpTransport, cleanupUploadArtifacts };
    manager = createTransferManager({ autoStart: true, maxConcurrent: 1 });

    manager.enqueue("sftp-1", transport as any, [
      {
        type: "upload",
        localPath: join(tmpdir(), `missing-${Date.now()}-source.txt`),
        remotePath: "/missing-source.txt",
        isDirectory: false
      }
    ]);

    await vi.waitFor(() => expect(manager.list()[0]?.status).toBe("failed"));
    expect(cleanupUploadArtifacts).toHaveBeenCalledWith("/missing-source.txt");
    expect(manager.list()[0]?.bytesTransferred).toBe(0);
  });

  it("lists all transfers", () => {
    manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "upload",
        localPath: "C:\\a.txt",
        remotePath: "/a.txt",
        isDirectory: false
      },
      {
        type: "download",
        localPath: "C:\\b.txt",
        remotePath: "/b.txt",
        isDirectory: false
      }
    ]);

    const all = manager.list();
    expect(all).toHaveLength(2);
  });

  it("cancels a transfer", () => {
    const jobs = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "upload",
        localPath: "C:\\file.txt",
        remotePath: "/file.txt",
        isDirectory: false
      }
    ]);

    manager.cancel(jobs[0].transferId);

    const all = manager.list();
    expect(all[0]?.status).toBe("failed");
  });

  it("removes resumable upload artifacts and download partials when cancelled", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-cancel-cleanup-"));
    const localPath = join(dir, "download.bin");
    writeFileSync(`${localPath}.part`, "partial");
    const cleanupUploadArtifacts = vi.fn(async () => {});
    const transport = { ...mockSftpTransport, cleanupUploadArtifacts };
    const jobs = manager.enqueue("sftp-1", transport as any, [
      { type: "upload", localPath: join(dir, "upload.bin"), remotePath: "/upload.bin", isDirectory: false },
      { type: "download", localPath, remotePath: "/download.bin", isDirectory: false }
    ]);

    try {
      manager.cancel(jobs[0].transferId);
      await vi.waitFor(() => expect(cleanupUploadArtifacts).toHaveBeenCalledWith("/upload.bin"));
      expect(existsSync(`${localPath}.part`)).toBe(false);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("pauses and resumes all jobs in a batch", () => {
    const batchJobs = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "upload",
        localPath: "C:\\batch\\a.txt",
        remotePath: "/batch/a.txt",
        isDirectory: false
      },
      {
        type: "upload",
        localPath: "C:\\batch\\b.txt",
        remotePath: "/batch/b.txt",
        isDirectory: false
      }
    ]);
    const otherBatch = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "upload",
        localPath: "C:\\other\\c.txt",
        remotePath: "/other/c.txt",
        isDirectory: false
      }
    ]);

    manager.pause(batchJobs[0].transferId);
    let all = manager.list();
    const firstPaused = all.find((job) => job.transferId === batchJobs[0].transferId);
    const secondPaused = all.find((job) => job.transferId === batchJobs[1].transferId);
    const otherQueued = all.find((job) => job.transferId === otherBatch[0].transferId);
    expect(firstPaused?.status).toBe("paused");
    expect(firstPaused?.error).toBe("Paused by user");
    expect(secondPaused?.status).toBe("paused");
    expect(secondPaused?.error).toBe("Paused by user");
    expect(otherQueued?.status).toBe("queued");

    manager.resume(batchJobs[1].transferId);
    all = manager.list();
    const firstQueued = all.find((job) => job.transferId === batchJobs[0].transferId);
    const secondQueued = all.find((job) => job.transferId === batchJobs[1].transferId);
    expect(firstQueued?.status).toBe("queued");
    expect(firstQueued?.error).toBeUndefined();
    expect(secondQueued?.status).toBe("queued");
    expect(secondQueued?.error).toBeUndefined();
  });

  it("does not throw when a transfer event listener throws", () => {
    manager.onEvent(() => {
      throw new Error("listener failure");
    });

    expect(() =>
      manager.enqueue("sftp-1", mockSftpTransport as any, [
        {
          type: "upload",
          localPath: "C:\\file.txt",
          remotePath: "/file.txt",
          isDirectory: false
        }
      ])
    ).not.toThrow();
  });

  it("cancels directory descendants that are already queued", () => {
    const jobs = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "download",
        localPath: "C:\\target\\folder",
        remotePath: "/folder",
        isDirectory: true
      },
      {
        type: "download",
        localPath: "C:\\target\\folder\\a.txt",
        remotePath: "/folder/a.txt",
        isDirectory: false
      }
    ]);
    const unrelatedJobs = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "download",
        localPath: "C:\\target\\other\\b.txt",
        remotePath: "/other/b.txt",
        isDirectory: false
      }
    ]);

    manager.cancel(jobs[0].transferId);

    const all = manager.list();
    const root = all.find((job) => job.transferId === jobs[0].transferId);
    const child = all.find((job) => job.transferId === jobs[1].transferId);
    const unrelated = all.find((job) => job.transferId === unrelatedJobs[0].transferId);

    expect(root?.status).toBe("failed");
    expect(child?.status).toBe("failed");
    expect(unrelated?.status).toBe("queued");
  });

  it("enqueues a resume job with starting offset", () => {
    const job = manager.enqueueResume("sftp-1", mockSftpTransport as any, {
      type: "download",
      localPath: "C:\\file.bin",
      remotePath: "/file.bin",
      bytesTransferred: 500_000,
      totalBytes: 1_000_000,
      batchId: "batch-1",
    });

    expect(job.status).toBe("queued");
    expect(job.bytesTransferred).toBe(500_000);
    expect(job.totalBytes).toBe(1_000_000);
  });

  it("lists resumed jobs alongside regular jobs", () => {
    manager.enqueue("sftp-1", mockSftpTransport as any, [
      { type: "upload", localPath: "C:\\a.txt", remotePath: "/a.txt", isDirectory: false },
    ]);
    manager.enqueueResume("sftp-1", mockSftpTransport as any, {
      type: "download",
      localPath: "C:\\b.bin",
      remotePath: "/b.bin",
      bytesTransferred: 100,
      totalBytes: 200,
      batchId: "batch-2",
    });

    expect(manager.list()).toHaveLength(2);
  });

  it("cancels all jobs in the same batch when cancelling one job", () => {
    const batchJobs = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "download",
        localPath: "C:\\batch\\one.txt",
        remotePath: "/batch/one.txt",
        isDirectory: false
      },
      {
        type: "download",
        localPath: "C:\\batch\\two.txt",
        remotePath: "/batch/two.txt",
        isDirectory: false
      }
    ]);
    const otherBatchJobs = manager.enqueue("sftp-1", mockSftpTransport as any, [
      {
        type: "download",
        localPath: "C:\\other\\three.txt",
        remotePath: "/other/three.txt",
        isDirectory: false
      }
    ]);

    manager.cancel(batchJobs[0].transferId);

    const all = manager.list();
    const first = all.find((job) => job.transferId === batchJobs[0].transferId);
    const second = all.find((job) => job.transferId === batchJobs[1].transferId);
    const other = all.find((job) => job.transferId === otherBatchJobs[0].transferId);

    expect(first?.status).toBe("failed");
    expect(second?.status).toBe("failed");
    expect(other?.status).toBe("queued");
  });

  it("downloads through the authenticated SFTP stream into the final file", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-download-test-"));
    const localPath = join(dir, "download.txt");
    const content = Buffer.from("downloaded payload");
    const transport = {
      stat: vi.fn().mockResolvedValue({ size: content.length, isDirectory: false }),
      createReadStream: vi.fn(() => Readable.from([content])),
      upload: vi.fn(),
      list: vi.fn().mockResolvedValue([])
    };

    try {
      manager = createTransferManager({ autoStart: true, maxConcurrent: 1 });
      const completed = new Promise<void>((resolve, reject) => {
        manager.onEvent((event) => {
          if (event.kind !== "transfer-complete") return;
          if (event.status === "completed") resolve();
          else reject(new Error(event.error ?? "download failed"));
        });
      });
      manager.enqueue("sftp-1", transport as any, [
        { type: "download", localPath, remotePath: "/download.txt", isDirectory: false }
      ]);

      await completed;
      expect(readFileSync(localPath)).toEqual(content);
      expect(manager.list()[0]?.status).toBe("completed");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("runs upload jobs through transport.upload with a resume offset", async () => {
    const dir = mkdtempSync(join(tmpdir(), "hypershell-transfer-test-"));
    const localPath = join(dir, "file.txt");
    writeFileSync(localPath, "payload");
    const transport = {
      stat: vi.fn().mockRejectedValue(new Error("no such file")),
      upload: vi.fn().mockResolvedValue(undefined),
      createReadStream: vi.fn(),
      list: vi.fn().mockResolvedValue([])
    };

    try {
      const autoManager = createTransferManager({ autoStart: true });
      const completed = new Promise<void>((resolve) => {
        autoManager.onEvent((event) => {
          if (event.kind === "transfer-complete") resolve();
        });
      });
      autoManager.enqueue("sftp-1", transport as any, [
        { type: "upload", localPath, remotePath: "/dir/file.txt", isDirectory: false }
      ], undefined, null, 4);
      await completed;

      // Atomicity (temp-and-rename, mode preservation) is the transport's
      // guarantee now — the queue only states intent and passes resume state.
      expect(transport.upload).toHaveBeenCalledTimes(1);
      const [calledLocal, calledRemote, options] = transport.upload.mock.calls[0];
      expect(calledLocal).toBe(localPath);
      expect(calledRemote).toBe("/dir/file.txt");
      expect(options.resumeOffset).toBe(0);
      expect(options.chunkConcurrency).toBe(4);
      expect(autoManager.list()[0].status).toBe("completed");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
