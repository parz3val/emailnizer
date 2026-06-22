import type { EmailAnalysis, EmailCategory } from "@/lib/types";
import type { VariantProps } from "class-variance-authority";
import { badgeVariants } from "@/components/ui/badge";

type BadgeVariant = NonNullable<VariantProps<typeof badgeVariants>["variant"]>;

export const CATEGORY_LABELS: Record<EmailCategory, string> = {
  important: "Important",
  marketing: "Marketing",
  promotion: "Promotion",
  updates: "Updates",
  useless: "Useless",
};

export const CATEGORY_BADGE_VARIANT: Record<EmailCategory, BadgeVariant> = {
  important: "default",
  marketing: "secondary",
  promotion: "outline",
  updates: "secondary",
  useless: "outline",
};

export function normalizeCategory(value: unknown): EmailCategory {
  if (typeof value !== "string") {
    return "useless";
  }

  switch (value) {
    case "important":
    case "marketing":
    case "promotion":
    case "updates":
    case "useless":
      return value;
    case "not_important":
      return "useless";
    default:
      return "useless";
  }
}

export function normalizeEmailAnalysis(
  analysis: Partial<EmailAnalysis> & Record<string, unknown>,
): EmailAnalysis {
  const category = normalizeCategory(
    analysis.category ??
      (analysis.importance === "important" ? "important" : "useless"),
  );

  return {
    category,
    summary: typeof analysis.summary === "string" ? analysis.summary : "",
    needs_reply: Boolean(analysis.needs_reply),
    reminder:
      typeof analysis.reminder === "string" && analysis.reminder.length > 0
        ? analysis.reminder
        : null,
  };
}
