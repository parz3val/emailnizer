export type EmailCategory =
  | "important"
  | "marketing"
  | "promotion"
  | "updates"
  | "useless";

export interface EmailAnalysis {
  category: EmailCategory;
  summary: string;
  needs_reply: boolean;
  reminder: string | null;
}

export interface ProcessedEmail {
  id: string;
  thread_id: string;
  subject: string;
  from: string;
  snippet: string;
  received_at: string;
  internal_date: number;
  analysis: EmailAnalysis;
}

export interface GmailAccount {
  email: string;
  connected: boolean;
}

export interface OllamaStatus {
  reachable: boolean;
  model: string;
  models: string[];
}

export interface EmailDetail {
  email: ProcessedEmail;
  body: string;
  body_html: string | null;
  reply_to: string;
  message_id_header: string | null;
}

export interface SyncProgressEvent {
  current: number;
  total: number;
  subject: string;
}

export interface SyncCompleteEvent {
  fetched: number;
  processed: number;
}

export interface SyncErrorEvent {
  message: string;
}

export interface SyncEventHandlers {
  onProgress?: (event: SyncProgressEvent) => void;
  onEmail?: (email: ProcessedEmail) => void;
  onComplete?: (event: SyncCompleteEvent) => void;
  onError?: (event: SyncErrorEvent) => void;
}
