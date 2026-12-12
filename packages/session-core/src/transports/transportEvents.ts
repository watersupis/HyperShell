export type SessionTransportKind = "ssh" | "serial" | "telnet" | "local";

export type SessionState =
  | "connecting"
  | "connected"
  | "reconnecting"
  | "waiting_for_network"
  | "disconnected"
  | "failed";

export type SessionTransportEvent =
  | {
      type: "data";
      sessionId: string;
      data: string;
    }
  | {
      type: "status";
      sessionId: string;
      state: SessionState;
    }
  | {
      type: "exit";
      sessionId: string;
      exitCode: number | null;
    }
  | {
      type: "error";
      sessionId: string;
      message: string;
    }
  | {
      type: "process-title";
      sessionId: string;
      name: string | null;
    };

export interface TransportHandle {
  write(data: string): void;
  resize(cols: number, rows: number): void;
  close(): void;
  onEvent(listener: (event: SessionTransportEvent) => void): () => void;
  setSignals?(signals: { dtr?: boolean; rts?: boolean }): void;
  /** OS pid of the spawned process. Only pty-backed transports have one. */
  pid?: number;
}

export interface SshConnectionOptions {
  hostname: string;
  username?: string;
  port?: number;
  identityFile?: string;
  password?: string;
  proxyJump?: string;
  keepAliveSeconds?: number;
  envVars?: Record<string, string>;
  /** False disables the shell-integration bootstrap for this host. */
  shellIntegration?: boolean;
}

export interface SerialConnectionOptions {
  path: string;
  baudRate?: number;
  dataBits?: 5 | 6 | 7 | 8;
  stopBits?: 1 | 2;
  parity?: "none" | "even" | "odd" | "mark" | "space";
  flowControl?: "none" | "hardware" | "software";
  localEcho?: boolean;
  dtr?: boolean;
  rts?: boolean;
}

export interface TelnetConnectionOptions {
  hostname: string;
  port: number;
  mode: "telnet" | "raw";
  terminalType?: string;
}

export interface LocalConnectionOptions {
  executable: string;
  args?: string[];
  cwd?: string;
  envVars?: Record<string, string>;
  /**
   * A single line typed into the shell once it reaches its first prompt. Used
   * to initialize a restored session after the shell becomes interactive; the
   * command is prepared by the owning transport plugin, never supplied raw by
   * the renderer.
   */
  startupCommand?: string;
}

export type OpenSessionRequest = {
  sessionId: string;
  transport: SessionTransportKind;
  profileId: string;
  cols: number;
  rows: number;
  sshOptions?: SshConnectionOptions;
  serialOptions?: SerialConnectionOptions;
  telnetOptions?: TelnetConnectionOptions;
  localOptions?: LocalConnectionOptions;
  /** A transport-owned command to run once the shell reaches its first prompt. */
  startupCommand?: string;
};

export type SessionTransportFactory = (request: OpenSessionRequest) => TransportHandle;
