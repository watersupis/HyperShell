import { beforeEach, describe, expect, it, vi } from "vitest";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import type { TransferJob } from "@hypershell/plugin-api";
import { TransferPopup } from "../../../../ui/components/TransferPopup";
import { transferStore } from "../../../../ui/transferStore";
import { renderWithSftpHost, sftpTestHost } from "../testUtils";

function transfer(transferId: string, groupId: string, localPath: string): TransferJob {
  return {
    transferId,
    groupId,
    type: "upload",
    localPath,
    remotePath: `/remote/${localPath.split("/").pop()}`,
    status: "active",
    bytesTransferred: 5,
    totalBytes: 10,
    speed: 1
  };
}

describe("TransferPopup", () => {
  beforeEach(() => {
    transferStore.getState().setTransfers([]);
    transferStore.getState().setCurrentGroupId(null);
    transferStore.getState().setPanelOpen(false);
    transferStore.getState().clearConflict("a2");
    sftpTestHost.sftp.transferCancel = async () => {};
    sftpTestHost.sftp.transferPause = async () => {};
    sftpTestHost.sftp.transferResume = async () => {};
  });

  it("shows only the current batch and its aggregate progress", async () => {
    transferStore.getState().setTransfers([
      transfer("a1", "batch-a", "/local/one.txt"),
      transfer("a2", "batch-a", "/local/two.txt"),
      transfer("b1", "batch-b", "/local/other.txt")
    ]);
    transferStore.getState().setCurrentGroupId("batch-a");
    transferStore.getState().setPanelOpen(true);

    renderWithSftpHost(<TransferPopup host={sftpTestHost} />);

    expect(screen.getByText(/0\/2 completed/)).toBeTruthy();
    expect(screen.queryByText("one.txt")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Details" }));
    expect(screen.getByText("one.txt")).toBeTruthy();
    expect(screen.getByText("two.txt")).toBeTruthy();
    expect(screen.queryByText("other.txt")).toBeNull();
  });

  it("cancels only the current batch", async () => {
    const cancel = vi.fn(async () => {});
    sftpTestHost.sftp.transferCancel = cancel;
    transferStore.getState().setTransfers([
      transfer("a1", "batch-a", "/local/one.txt"),
      transfer("b1", "batch-b", "/local/other.txt")
    ]);
    transferStore.getState().setCurrentGroupId("batch-a");
    transferStore.getState().setPanelOpen(true);

    renderWithSftpHost(<TransferPopup host={sftpTestHost} />);
    await userEvent.click(screen.getByRole("button", { name: "Details" }));
    await userEvent.click(screen.getByRole("button", { name: "Cancel batch" }));

    expect(cancel).toHaveBeenCalledTimes(1);
    expect(cancel).toHaveBeenCalledWith({ transferId: "a1" });
  });

  it("pauses the batch with a single manager request", async () => {
    const pause = vi.fn(async () => {});
    sftpTestHost.sftp.transferPause = pause;
    transferStore.getState().setTransfers([
      transfer("a1", "batch-a", "/local/one.txt"),
      transfer("a2", "batch-a", "/local/two.txt")
    ]);
    transferStore.getState().setCurrentGroupId("batch-a");
    transferStore.getState().setPanelOpen(true);

    renderWithSftpHost(<TransferPopup host={sftpTestHost} />);
    await userEvent.click(screen.getByRole("button", { name: "Pause batch" }));

    expect(pause).toHaveBeenCalledTimes(1);
    expect(pause).toHaveBeenCalledWith({ transferId: "a1" });
  });

  it("does not resume a conflict-waiting row as if it were user-paused", async () => {
    const resume = vi.fn(async () => {});
    sftpTestHost.sftp.transferResume = resume;
    const userPaused = { ...transfer("a1", "batch-a", "/local/one.txt"), status: "paused" as const, userInitiated: true };
    const conflict = { ...transfer("a2", "batch-a", "/local/two.txt"), status: "paused" as const, userInitiated: false };
    transferStore.getState().setTransfers([userPaused, conflict]);
    transferStore.getState().setConflict("a2");
    transferStore.getState().setCurrentGroupId("batch-a");
    transferStore.getState().setPanelOpen(true);

    renderWithSftpHost(<TransferPopup host={sftpTestHost} />);
    await userEvent.click(screen.getByRole("button", { name: "Resume batch" }));

    expect(resume).toHaveBeenCalledTimes(1);
    expect(resume).toHaveBeenCalledWith({ transferId: "a1" });
  });
});
