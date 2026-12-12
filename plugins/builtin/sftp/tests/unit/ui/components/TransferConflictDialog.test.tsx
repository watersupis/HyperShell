import { describe, expect, it, vi } from "vitest";
import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import { TransferConflictDialog } from "../../../../ui/components/TransferConflictDialog";
import { renderWithSftpHost } from "../testUtils";

const candidates = [
  { id: "/target/a.txt", source: "C:/source/a.txt", destination: "/target/a.txt" },
  { id: "/target/b.txt", source: "C:/source/b.txt", destination: "/target/b.txt" }
];

describe("TransferConflictDialog", () => {
  it("offers a batch policy before listing individual conflicts", async () => {
    const onResolve = vi.fn();
    renderWithSftpHost(<TransferConflictDialog candidates={candidates} direction="Uploading" onCancel={vi.fn()} onResolve={onResolve} />);

    expect(screen.getByText("2 file conflicts")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Replace the files in the destination" }));
    expect(onResolve).toHaveBeenCalledWith({ "/target/a.txt": "overwrite", "/target/b.txt": "overwrite" });
  });

  it("requires a decision for every item before continuing", async () => {
    const onResolve = vi.fn();
    renderWithSftpHost(<TransferConflictDialog candidates={candidates} direction="Moving" onCancel={vi.fn()} onResolve={onResolve} />);

    await userEvent.click(screen.getByRole("button", { name: "Let me decide for each file" }));
    expect(screen.getByText("a.txt")).toBeTruthy();
    const continueButton = screen.getByRole("button", { name: "Continue" }) as HTMLButtonElement;
    expect(continueButton.disabled).toBe(true);
    await userEvent.click(screen.getAllByRole("button", { name: "Rename copy" })[0]);
    await userEvent.click(screen.getAllByRole("button", { name: "Skip" })[1]);
    expect(continueButton.disabled).toBe(false);
    await userEvent.click(continueButton);
    expect(onResolve).toHaveBeenCalledWith({ "/target/a.txt": "rename", "/target/b.txt": "skip" });
  });
});
