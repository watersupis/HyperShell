import type { PluginWindowRendererProps } from "@hypershell/plugin-api";
import { EditorApp } from "./EditorApp";

export function SftpEditorWindow({ context, host }: PluginWindowRendererProps) {
  const sftpSessionId = context.sftpSessionId;
  if (typeof sftpSessionId !== "string" || sftpSessionId.length === 0) {
    return <main role="alert" className="p-4 text-sm text-danger">Missing SFTP session context.</main>;
  }

  const initialPayload = context.initialPayload;
  const initialRemotePath = initialPayload && typeof initialPayload === "object" && "remotePath" in initialPayload
    && typeof initialPayload.remotePath === "string"
    ? initialPayload.remotePath
    : undefined;
  return <EditorApp sftpSessionId={sftpSessionId} host={host} initialRemotePath={initialRemotePath} />;
}
