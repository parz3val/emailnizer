import { MailListItem } from "@/components/mail-list-item";
import { MailViewer } from "@/components/mail-viewer";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { TooltipProvider } from "@/components/ui/tooltip";
import {
  connectGmailAccount,
  disconnectGmailAccount,
  getEmailDetail,
  getGmailAccount,
  getOllamaStatus,
  isSyncRunning,
  listProcessedEmails,
  sendEmailReply,
  startGmailSync,
  subscribeSyncEvents,
  trashEmail,
} from "@/lib/api";
import type {
  EmailAnalysis,
  EmailCategory,
  EmailDetail,
  GmailAccount,
  OllamaStatus,
  ProcessedEmail,
} from "@/lib/types";
import { normalizeEmailAnalysis } from "@/lib/category-labels";
import { cn } from "@/lib/utils";
import {
  AlertCircle,
  Brain,
  Inbox,
  Loader2,
  Mail,
  Megaphone,
  MessageSquareReply,
  Newspaper,
  RefreshCw,
  Star,
  Tag,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";

type Folder =
  | "inbox"
  | "important"
  | "marketing"
  | "promotion"
  | "updates"
  | "useless"
  | "replies";

function filterEmails(emails: ProcessedEmail[], folder: Folder) {
  switch (folder) {
    case "important":
      return emails.filter((email) => email.analysis.category === "important");
    case "marketing":
      return emails.filter((email) => email.analysis.category === "marketing");
    case "promotion":
      return emails.filter((email) => email.analysis.category === "promotion");
    case "updates":
      return emails.filter((email) => email.analysis.category === "updates");
    case "useless":
      return emails.filter((email) => email.analysis.category === "useless");
    case "replies":
      return emails.filter((email) => email.analysis.needs_reply);
    default:
      return emails;
  }
}

function upsertEmail(list: ProcessedEmail[], email: ProcessedEmail) {
  const without = list.filter((entry) => entry.id !== email.id);
  return [...without, email].sort(
    (left, right) => right.internal_date - left.internal_date,
  );
}

function folderLabel(folder: Folder) {
  switch (folder) {
    case "important":
      return "Important";
    case "marketing":
      return "Marketing";
    case "promotion":
      return "Promotion";
    case "updates":
      return "Updates";
    case "useless":
      return "Useless";
    case "replies":
      return "Needs reply";
    default:
      return "Inbox";
  }
}

function countByCategory(emails: ProcessedEmail[], category: EmailCategory) {
  return emails.filter((email) => email.analysis.category === category).length;
}

export default function App() {
  const [account, setAccount] = useState<GmailAccount | null>(null);
  const [ollama, setOllama] = useState<OllamaStatus | null>(null);
  const [emails, setEmails] = useState<ProcessedEmail[]>([]);
  const [folder, setFolder] = useState<Folder>("inbox");
  const [search, setSearch] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [detail, setDetail] = useState<EmailDetail | null>(null);
  const [detailLoading, setDetailLoading] = useState(false);
  const [loading, setLoading] = useState(true);
  const [syncing, setSyncing] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [syncProgress, setSyncProgress] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [nextAccount, nextOllama, cachedEmails, running] = await Promise.all([
        getGmailAccount(),
        getOllamaStatus(),
        listProcessedEmails(),
        isSyncRunning(),
      ]);
      setAccount(nextAccount);
      setOllama(nextOllama);
      setEmails(
        cachedEmails.map((email) => ({
          ...email,
          analysis: normalizeEmailAnalysis(email.analysis as EmailAnalysis & Record<string, unknown>),
        })),
      );
      setSyncing(running);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  useEffect(() => {
    let mounted = true;
    let unlisten: (() => void) | undefined;

    void subscribeSyncEvents({
      onProgress: (event) => {
        if (!mounted) return;
        setSyncProgress(`${event.current}/${event.total}`);
      },
      onEmail: (email) => {
        if (!mounted) return;
        setEmails((current) =>
          upsertEmail(current, {
            ...email,
            analysis: normalizeEmailAnalysis(
              email.analysis as EmailAnalysis & Record<string, unknown>,
            ),
          }),
        );
      },
      onComplete: () => {
        if (!mounted) return;
        setSyncing(false);
        setSyncProgress(null);
      },
      onError: (event) => {
        if (!mounted) return;
        setError(event.message);
        setSyncing(false);
        setSyncProgress(null);
      },
    }).then((fn) => {
      if (mounted) {
        unlisten = fn;
      } else {
        fn();
      }
    });

    return () => {
      mounted = false;
      unlisten?.();
    };
  }, []);

  const folderEmails = useMemo(() => filterEmails(emails, folder), [emails, folder]);
  const visibleEmails = useMemo(() => {
    const query = search.trim().toLowerCase();
    if (!query) return folderEmails;
    return folderEmails.filter(
      (email) =>
        email.subject.toLowerCase().includes(query) ||
        email.from.toLowerCase().includes(query) ||
        email.snippet.toLowerCase().includes(query) ||
        email.analysis.summary.toLowerCase().includes(query),
    );
  }, [folderEmails, search]);

  const counts = useMemo(
    () => ({
      inbox: emails.length,
      important: countByCategory(emails, "important"),
      marketing: countByCategory(emails, "marketing"),
      promotion: countByCategory(emails, "promotion"),
      updates: countByCategory(emails, "updates"),
      useless: countByCategory(emails, "useless"),
      replies: emails.filter((email) => email.analysis.needs_reply).length,
    }),
    [emails],
  );

  useEffect(() => {
    if (!selectedId) {
      setDetail(null);
      return;
    }

    let cancelled = false;
    setDetailLoading(true);
    void getEmailDetail(selectedId)
      .then((nextDetail) => {
        if (!cancelled) {
          setDetail(nextDetail);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
          setDetail(null);
        }
      })
      .finally(() => {
        if (!cancelled) {
          setDetailLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [selectedId]);

  useEffect(() => {
    if (selectedId && !visibleEmails.some((email) => email.id === selectedId)) {
      setSelectedId(null);
    }
  }, [selectedId, visibleEmails]);

  async function handleConnect() {
    setBusy("connect");
    setError(null);
    try {
      const nextAccount = await connectGmailAccount();
      setAccount(nextAccount);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
    }
  }

  async function handleDisconnect() {
    setBusy("disconnect");
    setError(null);
    try {
      await disconnectGmailAccount();
      setAccount({ email: "", connected: false });
      setEmails([]);
      setSelectedId(null);
      setDetail(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(null);
    }
  }

  async function handleSync() {
    setError(null);
    setSyncing(true);
    setSyncProgress(null);
    try {
      await startGmailSync();
    } catch (err) {
      setSyncing(false);
      setError(err instanceof Error ? err.message : String(err));
    }
  }

  async function handleDelete(id: string) {
    await trashEmail(id);
    setEmails((current) => current.filter((email) => email.id !== id));
    setSelectedId(null);
    setDetail(null);
  }

  async function handleReply(id: string, body: string) {
    await sendEmailReply(id, body);
  }

  if (loading) {
    return (
      <div className="flex h-screen items-center justify-center">
        <Loader2 className="size-6 animate-spin text-muted-foreground" />
      </div>
    );
  }

  if (!account?.connected) {
    return (
      <TooltipProvider>
        <div className="flex min-h-screen items-center justify-center bg-background p-6">
          <div className="w-full max-w-md space-y-6 rounded-xl border bg-card p-8 shadow-sm">
            <div className="space-y-2 text-center">
              <div className="mx-auto flex size-12 items-center justify-center rounded-full bg-muted">
                <Mail className="size-6" />
              </div>
              <h1 className="text-2xl font-semibold tracking-tight">Emailnizer</h1>
              <p className="text-sm text-muted-foreground">
                Connect Gmail to sync, summarize, reply, and delete mail locally with Ollama.
              </p>
            </div>
            {error && (
              <Alert variant="destructive">
                <AlertCircle className="size-4" />
                <AlertTitle>Connection failed</AlertTitle>
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}
            <Button className="w-full" onClick={() => void handleConnect()} disabled={busy !== null}>
              {busy === "connect" ? (
                <>
                  <Loader2 className="animate-spin" />
                  Waiting for Google sign-in
                </>
              ) : (
                "Connect Gmail"
              )}
            </Button>
            <p className="text-center text-xs text-muted-foreground">
              After reconnecting, Gmail will ask for permission to read, modify, and send mail.
            </p>
          </div>
        </div>
      </TooltipProvider>
    );
  }

  return (
    <TooltipProvider>
      <div className="flex h-screen flex-col bg-background">
        {error && (
          <div className="border-b bg-destructive/5 px-4 py-2">
            <Alert variant="destructive" className="border-none bg-transparent py-0 shadow-none">
              <AlertCircle className="size-4" />
              <AlertTitle>Something went wrong</AlertTitle>
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          </div>
        )}

        <div className="flex min-h-0 flex-1">
          <aside className="flex w-64 shrink-0 flex-col border-r bg-muted/20">
            <div className="border-b px-4 py-4">
              <div className="flex items-center gap-2">
                <Mail className="size-5" />
                <div className="min-w-0">
                  <p className="truncate text-sm font-semibold">Emailnizer</p>
                  <p className="truncate text-xs text-muted-foreground">{account.email}</p>
                </div>
              </div>
            </div>

            <nav className="flex-1 space-y-1 p-3">
              <FolderButton
                active={folder === "inbox"}
                icon={<Inbox className="size-4" />}
                label="Inbox"
                count={counts.inbox}
                onClick={() => setFolder("inbox")}
              />
              <FolderButton
                active={folder === "important"}
                icon={<Star className="size-4" />}
                label="Important"
                count={counts.important}
                onClick={() => setFolder("important")}
              />
              <FolderButton
                active={folder === "marketing"}
                icon={<Megaphone className="size-4" />}
                label="Marketing"
                count={counts.marketing}
                onClick={() => setFolder("marketing")}
              />
              <FolderButton
                active={folder === "promotion"}
                icon={<Tag className="size-4" />}
                label="Promotion"
                count={counts.promotion}
                onClick={() => setFolder("promotion")}
              />
              <FolderButton
                active={folder === "updates"}
                icon={<Newspaper className="size-4" />}
                label="Updates"
                count={counts.updates}
                onClick={() => setFolder("updates")}
              />
              <FolderButton
                active={folder === "useless"}
                icon={<Trash2 className="size-4" />}
                label="Useless"
                count={counts.useless}
                onClick={() => setFolder("useless")}
              />
              <FolderButton
                active={folder === "replies"}
                icon={<MessageSquareReply className="size-4" />}
                label="Needs reply"
                count={counts.replies}
                onClick={() => setFolder("replies")}
              />
            </nav>

            <div className="space-y-2 border-t p-3">
              <div className="flex flex-wrap gap-2">
                <Badge variant={ollama?.reachable ? "default" : "destructive"} className="gap-1">
                  <Brain className="size-3" />
                  {ollama?.reachable ? ollama.model : "Ollama offline"}
                </Badge>
                {syncing && (
                  <Badge variant="outline" className="gap-1">
                    <Loader2 className="size-3 animate-spin" />
                    {syncProgress ?? "Syncing"}
                  </Badge>
                )}
              </div>
              <Button
                className="w-full"
                onClick={() => void handleSync()}
                disabled={syncing || busy !== null || !ollama?.reachable}
              >
                {syncing ? (
                  <>
                    <Loader2 className="animate-spin" />
                    Syncing
                  </>
                ) : (
                  <>
                    <RefreshCw />
                    Sync inbox
                  </>
                )}
              </Button>
              <Button
                variant="outline"
                className="w-full"
                onClick={() => void handleDisconnect()}
                disabled={syncing || busy !== null}
              >
                Disconnect
              </Button>
            </div>
          </aside>

          <section className="flex w-[380px] shrink-0 flex-col border-r">
            <div className="space-y-3 border-b px-4 py-4">
              <div className="flex items-center justify-between">
                <h2 className="text-lg font-semibold">{folderLabel(folder)}</h2>
                <Badge variant="secondary">{visibleEmails.length}</Badge>
              </div>
              <Input
                value={search}
                onChange={(event) => setSearch(event.target.value)}
                placeholder="Search mail"
              />
            </div>

            <ScrollArea className="flex-1">
              {visibleEmails.length === 0 ? (
                <div className="flex h-full min-h-[320px] flex-col items-center justify-center gap-2 px-6 text-center text-sm text-muted-foreground">
                  <Inbox className="size-8 opacity-40" />
                  <p>{syncing ? "Syncing new mail..." : "No messages in this folder yet."}</p>
                </div>
              ) : (
                visibleEmails.map((email) => (
                  <MailListItem
                    key={email.id}
                    email={email}
                    selected={selectedId === email.id}
                    onSelect={(entry) => setSelectedId(entry.id)}
                  />
                ))
              )}
            </ScrollArea>
          </section>

          <main className="min-w-0 flex-1">
            <MailViewer
              key={selectedId ?? "empty"}
              detail={detail}
              loading={detailLoading}
              accountEmail={account.email}
              onDelete={handleDelete}
              onReply={handleReply}
            />
          </main>
        </div>
      </div>
    </TooltipProvider>
  );
}

function FolderButton({
  active,
  icon,
  label,
  count,
  onClick,
}: {
  active: boolean;
  icon: ReactNode;
  label: string;
  count: number;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={cn(
        "flex w-full items-center justify-between rounded-md px-3 py-2 text-sm transition-colors",
        active ? "bg-primary text-primary-foreground" : "hover:bg-muted",
      )}
    >
      <span className="flex items-center gap-2">
        {icon}
        {label}
      </span>
      <span className={cn("text-xs", active ? "text-primary-foreground/80" : "text-muted-foreground")}>
        {count}
      </span>
    </button>
  );
}
