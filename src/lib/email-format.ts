export function formatSenderName(from: string) {
  const match = from.match(/^(.+?)\s*<.+>$/);
  if (match?.[1]) {
    return match[1].replace(/(^"|"$)/g, "").trim();
  }
  return from.split("@")[0] ?? from;
}

export function formatSenderInitials(from: string) {
  const name = formatSenderName(from);
  const parts = name.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0][0] ?? ""}${parts[1][0] ?? ""}`.toUpperCase();
  }
  return name.slice(0, 2).toUpperCase();
}

export function formatRelativeDate(internalDate: number, receivedAt: string) {
  if (internalDate > 0) {
    const date = new Date(internalDate);
    const now = new Date();
    const diffMs = now.getTime() - date.getTime();
    const diffDays = Math.floor(diffMs / (1000 * 60 * 60 * 24));

    if (diffDays <= 0) {
      return date.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" });
    }
    if (diffDays === 1) {
      return "Yesterday";
    }
    if (diffDays < 7) {
      return date.toLocaleDateString([], { weekday: "short" });
    }
    return date.toLocaleDateString([], { month: "short", day: "numeric" });
  }

  return receivedAt || "";
}

export function formatFullDate(internalDate: number, receivedAt: string) {
  if (internalDate > 0) {
    return new Date(internalDate).toLocaleString();
  }
  return receivedAt;
}
