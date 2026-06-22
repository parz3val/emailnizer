import type { ProcessedEmail } from "@/lib/types";
import {
  CATEGORY_BADGE_VARIANT,
  CATEGORY_LABELS,
} from "@/lib/category-labels";
import { formatRelativeDate, formatSenderInitials, formatSenderName } from "@/lib/email-format";
import { Badge } from "@/components/ui/badge";
import { cn } from "@/lib/utils";

interface MailListItemProps {
  email: ProcessedEmail;
  selected: boolean;
  onSelect: (email: ProcessedEmail) => void;
}

export function MailListItem({ email, selected, onSelect }: MailListItemProps) {
  const important = email.analysis.category === "important";

  return (
    <button
      type="button"
      onClick={() => onSelect(email)}
      className={cn(
        "flex w-full flex-col gap-2 border-b px-4 py-3 text-left transition-colors hover:bg-muted/50",
        selected && "bg-muted",
      )}
    >
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <span className={cn("truncate text-sm", important && "font-semibold")}>
              {formatSenderName(email.from)}
            </span>
            {important && <span className="size-2 shrink-0 rounded-full bg-primary" />}
          </div>
          <p className={cn("truncate text-sm", important ? "font-medium" : "text-foreground/90")}>
            {email.subject}
          </p>
          <p className="truncate text-xs text-muted-foreground">
            {email.analysis.summary || email.snippet}
          </p>
        </div>
        <span className="shrink-0 text-xs text-muted-foreground">
          {formatRelativeDate(email.internal_date, email.received_at)}
        </span>
      </div>
      <div className="flex flex-wrap gap-1">
        <Badge variant={CATEGORY_BADGE_VARIANT[email.analysis.category]}>
          {CATEGORY_LABELS[email.analysis.category]}
        </Badge>
        {email.analysis.needs_reply && <Badge variant="outline">Needs reply</Badge>}
      </div>
    </button>
  );
}

export function senderInitials(from: string) {
  return formatSenderInitials(from);
}
