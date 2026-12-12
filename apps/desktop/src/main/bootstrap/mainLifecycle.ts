import { ipcChannels } from "@hypershell/shared";
import type {
  IpcMainLike,
  RegisterIpcOptions
} from "../platform/ipc/registerIpc";
import { editorWindowManager } from "../windows/editorWindowManager";
import { attachWindowSecurityGuards } from "../windows/windowSecurity";
import type { TrayWindowLike } from "../windows/tray/createTray";
import { logStartupStage } from "./startupLogger";
import { performance } from "node:perf_hooks";

interface ElectronAppLike {
  whenReady(): Promise<void>;
  on(event: "activate", listener: () => void): void;
  on(event: "before-quit", listener: () => void): void;
  on(event: "will-quit", listener: () => void): void;
  quit(): void;
}

interface TrayLike {
  destroy(): void;
}

interface HostMonitorLike {
  start(): void;
  stop(): void;
}

export interface MainProcessLifecycleDeps {
  app: ElectronAppLike;
  ipcMain: IpcMainLike;
  createMainWindow: () => TrayWindowLike & {
    loadURL(url: string): Promise<void> | void;
  };
  createTray: (window: TrayWindowLike) => TrayLike;
  createHostMonitor: () => HostMonitorLike;
  registerIpc: (ipcMain: IpcMainLike, options: RegisterIpcOptions) => () => void;
  getRendererUrl: () => string;
  onWindowReadyToShow?: () => void;
  headless?: boolean;
  noTray?: boolean;
}

export interface MainProcessLifecycle {
  bootstrap(): Promise<void>;
  activate(): void;
  showOrCreateMainWindow(): void;
  beforeQuit(): void;
  willQuit(): void;
}

export function createMainProcessLifecycle(
  deps: MainProcessLifecycleDeps
): MainProcessLifecycle {
  let mainWindow:
    | (TrayWindowLike & { loadURL(url: string): Promise<void> | void })
    | null = null;
  let mainTray: TrayLike | null = null;
  let unregisterIpc: (() => void) | null = null;
  let hostMonitor: HostMonitorLike | null = null;
  let isWired = false;
  let isBootstrapped = false;
  let isCleaningUp = false;

  function isIgnorableRendererSendError(error: unknown): boolean {
    const message = error instanceof Error ? error.message : String(error ?? "");
    return (
      message.includes("Render frame was disposed before WebFrameMain could be accessed")
      || message.includes("WebContents was destroyed")
    );
  }

  function sendToMainWindow(channel: string, event: unknown): void {
    if (!mainWindow || mainWindow.isDestroyed()) {
      return;
    }

    try {
      mainWindow.webContents.send(channel, event);
    } catch (error) {
      if (isIgnorableRendererSendError(error)) {
        return;
      }

      console.error(`[main] Failed to send IPC event on channel ${channel}`, error);
    }
  }

  function createAndLoadMainWindow(): TrayWindowLike & {
    loadURL(url: string): Promise<void> | void;
  } {
    const window = deps.createMainWindow();
    const rendererUrlStartedAt = performance.now();
    const rendererUrl = deps.getRendererUrl();
    logStartupStage("window.renderer-url-resolved", performance.now() - rendererUrlStartedAt);
    const securityStartedAt = performance.now();
    attachWindowSecurityGuards(window as unknown as Electron.BrowserWindow, rendererUrl);
    logStartupStage("window.security-configured", performance.now() - securityStartedAt);
    const rendererLoadStartedAt = performance.now();
    const webContents = window.webContents as unknown as Partial<import("electron").WebContents> | undefined;
    webContents?.once?.("did-finish-load", () => {
      logStartupStage("renderer.loaded", performance.now() - rendererLoadStartedAt);
    });
    webContents?.once?.("dom-ready", () => {
      logStartupStage("renderer.dom-ready", performance.now() - rendererLoadStartedAt);
    });
    (window as unknown as Partial<Electron.BrowserWindow>).once?.("ready-to-show", () => {
      logStartupStage("window.ready-to-show", performance.now() - rendererLoadStartedAt);
      deps.onWindowReadyToShow?.();
    });
    webContents?.once?.("did-fail-load", (_event, errorCode, errorDescription, validatedURL, isMainFrame) => {
      if (isMainFrame) {
        logStartupStage(`renderer.load.failed:${errorCode}:${errorDescription}:${validatedURL}`);
      }
    });
    const loadStartedAt = performance.now();
    void window.loadURL(rendererUrl);
    logStartupStage("window.load-url-dispatched", performance.now() - loadStartedAt);
    mainWindow = window;
    return window;
  }

  function stopCurrentResources(): void {
    hostMonitor?.stop();
    hostMonitor = null;
    mainTray?.destroy();
    mainTray = null;
    editorWindowManager.closeAll();
    mainWindow = null;
    isBootstrapped = false;
  }

  function showOrCreateMainWindow(): void {
    if (!mainWindow || mainWindow.isDestroyed()) {
      const nextWindow = createAndLoadMainWindow();
      editorWindowManager.setParentWindow(nextWindow as unknown as import("electron").BrowserWindow);
      editorWindowManager.setRendererUrl(deps.getRendererUrl());
      if (!hostMonitor) {
        hostMonitor = deps.createHostMonitor();
        hostMonitor.start();
      }
      if (!deps.noTray) {
        mainTray?.destroy();
        mainTray = deps.createTray(nextWindow);
      }
      return;
    }
    mainWindow.show();
  }

  function activate(): void {
    showOrCreateMainWindow();
  }

  function beforeQuit(): void {
    if (isCleaningUp) {
      return;
    }

    isCleaningUp = true;
    stopCurrentResources();
  }

  function willQuit(): void {
    unregisterIpc?.();
    unregisterIpc = null;
  }

  async function bootstrap(): Promise<void> {
    const bootstrapStartedAt = performance.now();
    const readyStartedAt = performance.now();
    await deps.app.whenReady();
    logStartupStage("electron.ready", performance.now() - readyStartedAt);

    if (!isWired) {
      deps.app.on("activate", activate);
      deps.app.on("before-quit", beforeQuit);
      deps.app.on("will-quit", willQuit);
      isWired = true;
    }

    if (isBootstrapped) {
      beforeQuit();
    }

    unregisterIpc?.();
    unregisterIpc = null;

    isCleaningUp = false;

    const ipcStartedAt = performance.now();
    unregisterIpc = deps.registerIpc(deps.ipcMain, {
      emitSessionEvent: (event: unknown) => {
        sendToMainWindow(ipcChannels.session.event, event);
      },
      emitPluginEvent: (channel: string, event: unknown) => {
        sendToMainWindow(channel, event);
      },
      emitHostStatusEvent: (event: unknown) => {
        sendToMainWindow(ipcChannels.hosts.status, event);
      },
      emitUpdateState: (event: unknown) => {
        sendToMainWindow(ipcChannels.update.state, event);
      },
      emitProjectLog: (event: unknown) => {
        sendToMainWindow(ipcChannels.projectLogs.event, event);
      },
    });
    logStartupStage("ipc.registered", performance.now() - ipcStartedAt);

    if (deps.headless) {
      if (!deps.noTray) {
        const lazyTrayWindow: TrayWindowLike = {
          show: () => showOrCreateMainWindow(),
          hide: () => {
            if (mainWindow && !mainWindow.isDestroyed()) {
              mainWindow.hide();
            }
          },
          isVisible: () => Boolean(mainWindow && !mainWindow.isDestroyed() && mainWindow.isVisible()),
          isDestroyed: () => !mainWindow || mainWindow.isDestroyed(),
          webContents: {
            isDestroyed: () => !mainWindow || mainWindow.isDestroyed() || mainWindow.webContents.isDestroyed(),
            send: (channel, ...args) => {
              if (!mainWindow || mainWindow.isDestroyed()) {
                showOrCreateMainWindow();
                return;
              }
              if (!mainWindow.webContents.isDestroyed()) {
                mainWindow.webContents.send(channel, ...args);
              }
            },
          },
        };
        mainTray = deps.createTray(lazyTrayWindow);
        logStartupStage("tray.created");
      }
      isBootstrapped = true;
      logStartupStage("lifecycle.finished.headless", performance.now() - bootstrapStartedAt);
      return;
    }

    const hostMonitorStartedAt = performance.now();
    hostMonitor = deps.createHostMonitor();
    logStartupStage("host-monitor.created", performance.now() - hostMonitorStartedAt);

    const windowStartedAt = performance.now();
    const window = createAndLoadMainWindow();
    logStartupStage("renderer.load.dispatched", performance.now() - windowStartedAt);
    editorWindowManager.setParentWindow(window as unknown as import("electron").BrowserWindow);
    editorWindowManager.setRendererUrl(deps.getRendererUrl());
    if (!deps.noTray) {
      mainTray = deps.createTray(window);
      logStartupStage("tray.created");
    }
    hostMonitor.start();
    logStartupStage("host-monitor.started");
    isBootstrapped = true;
    logStartupStage("lifecycle.finished", performance.now() - bootstrapStartedAt);
  }

  return {
    bootstrap,
    activate,
    showOrCreateMainWindow,
    beforeQuit,
    willQuit
  };
}
