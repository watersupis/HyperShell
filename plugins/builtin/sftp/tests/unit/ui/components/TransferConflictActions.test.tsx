import { describe, expect, it, vi } from "vitest";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { TransferConflictActions } from "../../../../ui/components/TransferConflictActions";
import { renderWithSftpHost } from "../testUtils";

describe("TransferConflictActions", () => {
  it("offers every resolution and reports which was chosen", async () => {
    const onResolve = vi.fn();
    const onCancel = vi.fn();
    renderWithSftpHost(<TransferConflictActions transferId="t1" onResolve={onResolve} onCancel={onCancel} />);

    await userEvent.click(screen.getByRole("button", { name: "Overwrite" }));
    expect(onResolve).toHaveBeenCalledWith("t1", "overwrite", false);

    await userEvent.click(screen.getByRole("button", { name: "Skip" }));
    expect(onResolve).toHaveBeenCalledWith("t1", "skip", false);

    await userEvent.click(screen.getByRole("button", { name: "Rename" }));
    expect(onResolve).toHaveBeenCalledWith("t1", "rename", false);

    await userEvent.click(screen.getByRole("button", { name: "Cancel transfer" }));
    expect(onCancel).toHaveBeenCalledWith("t1");
  });

  it("marks the apply-to-all variants distinctly", async () => {
    const onResolve = vi.fn();
    const onCancel = vi.fn();
    renderWithSftpHost(<TransferConflictActions transferId="t1" onResolve={onResolve} onCancel={onCancel} />);

    await userEvent.click(screen.getByRole("button", { name: "Overwrite all" }));
    expect(onResolve).toHaveBeenCalledWith("t1", "overwrite", true);

    await userEvent.click(screen.getByRole("button", { name: "Skip all" }));
    expect(onResolve).toHaveBeenCalledWith("t1", "skip", true);
  });
});
