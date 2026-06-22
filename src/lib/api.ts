import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  EmailDetail,
  GmailAccount,
  OllamaStatus,
  ProcessedEmail,
  SyncCompleteEvent,
  SyncErrorEvent,
  SyncEventHandlers,
  SyncProgressEvent,
} from "@/lib/types";

export function getGmailAccount() {
  return invoke<GmailAccount>("get_gmail_account");
}

export function connectGmailAccount() {
  return invoke<GmailAccount>("connect_gmail_account");
}

export function disconnectGmailAccount() {
  return invoke<void>("disconnect_gmail_account");
}

export function getOllamaStatus() {
  return invoke<OllamaStatus>("get_ollama_status");
}

export function isSyncRunning() {
  return invoke<boolean>("is_sync_running");
}

export function startGmailSync(maxResults?: number) {
  return invoke<void>("start_gmail_sync", { maxResults: maxResults ?? null });
}

export function listProcessedEmails() {
  return invoke<ProcessedEmail[]>("list_processed_emails");
}

export function getEmailDetail(id: string) {
  return invoke<EmailDetail>("get_email_detail", { id });
}

export function trashEmail(id: string) {
  return invoke<void>("trash_email", { id });
}

export function sendEmailReply(id: string, body: string) {
  return invoke<void>("send_email_reply", { id, body });
}

export async function subscribeSyncEvents(handlers: SyncEventHandlers): Promise<UnlistenFn> {
  const unsubs = await Promise.all([
    listen<SyncProgressEvent>("sync-progress", (event) => {
      handlers.onProgress?.(event.payload);
    }),
    listen<ProcessedEmail>("sync-email", (event) => {
      handlers.onEmail?.(event.payload);
    }),
    listen<SyncCompleteEvent>("sync-complete", (event) => {
      handlers.onComplete?.(event.payload);
    }),
    listen<SyncErrorEvent>("sync-error", (event) => {
      console.error(`[sync] ${event.payload.message}`);
      handlers.onError?.(event.payload);
    }),
  ]);

  return () => {
    for (const unlisten of unsubs) {
      unlisten();
    }
  };
}
