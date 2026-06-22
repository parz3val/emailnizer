import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { Textarea } from "@/components/ui/textarea";
import { Avatar, AvatarFallback } from "@/components/ui/avatar";
import { EmailBodyViewer } from "@/components/email-body-viewer";
import { senderInitials } from "@/components/mail-list-item";
import type { EmailDetail } from "@/lib/types";
import {
  CATEGORY_BADGE_VARIANT,
  CATEGORY_LABELS,
} from "@/lib/category-labels";
import {
  formatFullDate,
  formatSenderName,
} from "@/lib/email-format";
import {
  Loader2,
  Reply,
  Trash2,
} from "lucide-react";
import { useState } from "react";

interface MailViewerProps {
  detail: EmailDetail | null;
  loading: boolean;
  accountEmail: string;
  onDelete: (id: string) => Promise<void>;
  onReply: (id: string, body: string) => Promise<void>;
}

export function MailViewer({
  detail,
  loading,
  accountEmail,
  onDelete,
  onReply,
}: MailViewerProps) {
  const [replyBody, setReplyBody] = useState("");
  const [busy, setBusy] = useState<"reply" | "delete" | null>(null);

  if (loading) {
    return (
      <div className="flex h-full items-center justify-center text-muted-foreground">
        <Loader2 className="size-5 animate-spin" />
      </div>
    );
  }

  if (!detail) {
    return (
      <div className="flex h-full items-center justify-center px-8 text-center text-sm text-muted-foreground">
        Select an email to read the full message, reply, or delete it.
      </div>
    );
  }

  const { email, body, body_html: bodyHtml, reply_to: replyTo } = detail;
  const displayBody = body.trim() || email.snippet;

  async function handleReply() {
    setBusy("reply");
    try {
      await onReply(email.id, replyBody);
      setReplyBody("");
    } finally {
      setBusy(null);
    }
  }

  async function handleDelete() {
    setBusy("delete");
    try {
      await onDelete(email.id);
      setReplyBody("");
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center gap-2 border-b px-4 py-3">
        <Button
          variant="ghost"
          size="icon"
          onClick={() => void handleDelete()}
          disabled={busy !== null}
          title="Move to trash"
        >
          {busy === "delete" ? <Loader2 className="size-4 animate-spin" /> : <Trash2 className="size-4" />}
        </Button>
      </div>

      <ScrollArea className="flex-1">
        <div className="space-y-6 p-6">
          <div className="space-y-4">
            <div className="flex items-start gap-3">
              <Avatar className="size-10">
                <AvatarFallback>{senderInitials(email.from)}</AvatarFallback>
              </Avatar>
              <div className="min-w-0 flex-1 space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <h2 className="text-lg font-semibold">{formatSenderName(email.from)}</h2>
                  <Badge variant={CATEGORY_BADGE_VARIANT[email.analysis.category]}>
                    {CATEGORY_LABELS[email.analysis.category]}
                  </Badge>
                  {email.analysis.needs_reply && (
                    <Badge variant="outline">Needs reply</Badge>
                  )}
                </div>
                <p className="text-sm text-muted-foreground">{replyTo}</p>
                <p className="text-xs text-muted-foreground">
                  {formatFullDate(email.internal_date, email.received_at)}
                </p>
              </div>
            </div>

            <div>
              <h1 className="text-xl font-semibold tracking-tight">{email.subject}</h1>
              {email.analysis.summary && (
                <p className="mt-2 text-sm text-muted-foreground">{email.analysis.summary}</p>
              )}
              {email.analysis.reminder && (
                <p className="mt-2 rounded-md bg-muted/60 p-3 text-sm text-muted-foreground">
                  {email.analysis.reminder}
                </p>
              )}
            </div>
          </div>

          <Separator />

          <EmailBodyViewer plain={displayBody} html={bodyHtml} />
        </div>
      </ScrollArea>

      <div className="border-t p-4">
        <div className="space-y-3">
          <div className="flex items-center gap-2 text-sm text-muted-foreground">
            <Reply className="size-4" />
            <span>Reply to {formatSenderName(email.from)}</span>
          </div>
          <Textarea
            value={replyBody}
            onChange={(event) => setReplyBody(event.target.value)}
            placeholder={`Reply as ${accountEmail || "you"}...`}
            className="min-h-28 resize-none"
          />
          <div className="flex justify-end">
            <Button
              onClick={() => void handleReply()}
              disabled={busy !== null || replyBody.trim().length === 0}
            >
              {busy === "reply" ? (
                <>
                  <Loader2 className="animate-spin" />
                  Sending
                </>
              ) : (
                <>
                  <Reply />
                  Send reply
                </>
              )}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
