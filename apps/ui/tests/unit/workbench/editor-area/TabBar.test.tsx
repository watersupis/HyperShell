import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { TabBar } from "../../../../src/workbench/editor-area/TabBar";

afterEach(() => vi.unstubAllGlobals());

describe("TabBar launcher placement", () => {
  const stubLayoutApis = () => {
    vi.stubGlobal("ResizeObserver", class {
      observe() {}
      disconnect() {}
    });
    Object.defineProperty(HTMLElement.prototype, "scrollIntoView", {
      configurable: true,
      value: vi.fn(),
    });
  };

  it("keeps the new-tab launcher outside the scrollable tab list", () => {
    stubLayoutApis();
    render(
      <TabBar
        tabs={[]}
        activeSessionId={null}
        onActivate={vi.fn()}
        onClose={vi.fn()}
        onCloseOthers={vi.fn()}
        onCloseToRight={vi.fn()}
        onSplit={vi.fn()}
        currentPaneId="pane-1"
        panes={[{ paneId: "pane-1", sessionId: null }]}
        onMoveToPane={vi.fn()}
        launcherContent={<button type="button">New tab</button>}
        rightContent={<button type="button">Workspace actions</button>}
      />
    );

    const launcher = screen.getByRole("button", { name: "New tab" });
    const actions = screen.getByRole("button", { name: "Workspace actions" });
    expect(launcher.closest('[data-testid="tab-scroll-container"]')).toBeNull();
    expect(actions.closest('[data-testid="tab-scroll-container"]')).toBeNull();
    expect(launcher.compareDocumentPosition(actions) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.getByTestId("tab-scroll-container").className).toContain("w-fit");
  });

  it("uses the host color for host tabs and sends tab color changes to the host", () => {
    stubLayoutApis();
    const onSetHostColor = vi.fn();
    const tab = {
      sessionId: "ssh-1",
      title: "Server 1",
      hostId: "host-1",
      transport: "ssh" as const,
    };
    const props = {
      tabs: [tab],
      activeSessionId: "ssh-1",
      onActivate: vi.fn(),
      onClose: vi.fn(),
      onCloseOthers: vi.fn(),
      onCloseToRight: vi.fn(),
      onSplit: vi.fn(),
      currentPaneId: "pane-1",
      panes: [{ paneId: "pane-1", sessionId: "ssh-1" }],
      onMoveToPane: vi.fn(),
      hostColors: { "host-1": "green" },
      onSetHostColor,
    };
    const view = render(<TabBar {...props} />);

    expect(screen.getByRole("button", { name: /Server 1/ }).getAttribute("data-tab-title-color")).toBe("green");
    fireEvent.contextMenu(screen.getByRole("button", { name: /Server 1/ }), { clientX: 40, clientY: 30 });
    fireEvent.click(screen.getByRole("menuitem", { name: "Change Tab Color" }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Orange" }));
    expect(onSetHostColor).toHaveBeenCalledWith("host-1", "orange");

    view.rerender(<TabBar {...props} hostColors={{ "host-1": "red" }} />);
    expect(screen.getByRole("button", { name: /Server 1/ }).getAttribute("data-tab-title-color")).toBe("red");
  });

  it("renders external plugin tab icons from the plugin contribution", () => {
    stubLayoutApis();
    render(
      <TabBar
        tabs={[{ sessionId: "plugin-1", title: "Host Monitor", type: "plugin", pluginId: "example.monitor" }]}
        activeSessionId="plugin-1"
        onActivate={vi.fn()}
        onClose={vi.fn()}
        onCloseOthers={vi.fn()}
        onCloseToRight={vi.fn()}
        onSplit={vi.fn()}
        currentPaneId="pane-1"
        panes={[{ paneId: "pane-1", sessionId: "plugin-1" }]}
        onMoveToPane={vi.fn()}
        pluginIconPaths={{ "example.monitor": "M2 12h3l2-8 4 16 2-8h5" }}
      />
    );
    expect(screen.getByRole("button", { name: /Host Monitor/ }).querySelector("svg path")?.getAttribute("d"))
      .toBe("M2 12h3l2-8 4 16 2-8h5");
  });
});
