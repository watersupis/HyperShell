import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { PathBreadcrumb } from "../../../../ui/components/PathBreadcrumb";

describe("PathBreadcrumb", () => {
  it("keeps the root and last directories visible for long paths", () => {
    const onNavigate = vi.fn();
    const path = "C:\\Users\\ADMIN\\Documents\\Projects\\HyperShell";
    const { container } = render(<PathBreadcrumb path={path} onNavigate={onNavigate} separator="\\" editable />);

    expect(container.textContent).toContain("C:");
    expect(container.textContent).toContain("…");
    expect(screen.getByRole("button", { name: "Projects" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "HyperShell" })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "HyperShell" }));
    expect(onNavigate).toHaveBeenCalledWith("C:\\Users\\ADMIN\\Documents\\Projects\\HyperShell");
  });

  it("keeps short paths fully navigable", () => {
    const onNavigate = vi.fn();
    render(<PathBreadcrumb path="/home/user" onNavigate={onNavigate} />);
    expect(screen.getByRole("button", { name: "home" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "user" })).toBeTruthy();
  });
});
