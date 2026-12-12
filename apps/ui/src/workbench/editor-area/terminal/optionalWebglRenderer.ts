import type { ITerminalAddon, Terminal } from "@xterm/xterm";

type OptionalWebglAddon = ITerminalAddon & {
  onContextLoss(listener: () => void): { dispose(): void };
};

type CreateWebglAddon = () => Promise<OptionalWebglAddon>;

const createWebglAddon: CreateWebglAddon = async () => {
  const { WebglAddon } = await import("@xterm/addon-webgl");
  return new WebglAddon();
};

export async function loadOptionalWebglRenderer(
  terminal: Pick<Terminal, "loadAddon">,
  createAddon: CreateWebglAddon = createWebglAddon
): Promise<boolean> {
  let addon: OptionalWebglAddon | undefined;

  try {
    addon = await createAddon();
    addon.onContextLoss(() => addon?.dispose());
    terminal.loadAddon(addon);
    return true;
  } catch {
    addon?.dispose();
    return false;
  }
}

export function attachOptionalWebglRenderer(
  terminal: Pick<Terminal, "loadAddon">,
  createAddon: CreateWebglAddon = createWebglAddon
): () => void {
  let cancelled = false;
  let addon: OptionalWebglAddon | undefined;
  let contextLossDisposable: { dispose(): void } | undefined;

  const disposeAddon = () => {
    contextLossDisposable?.dispose();
    contextLossDisposable = undefined;
    const current = addon;
    addon = undefined;
    if (!current) return;
    try {
      current.dispose();
    } catch {
      // Ignore double-dispose when xterm already tore down the addon.
    }
  };

  void (async () => {
    try {
      const nextAddon = await createAddon();
      if (cancelled) {
        try {
          nextAddon.dispose();
        } catch {
          // Ignore disposal errors on an unattached addon.
        }
        return;
      }
      addon = nextAddon;
      contextLossDisposable = nextAddon.onContextLoss(disposeAddon);
      terminal.loadAddon(nextAddon);
    } catch {
      disposeAddon();
    }
  })();

  return () => {
    cancelled = true;
    disposeAddon();
  };
}
