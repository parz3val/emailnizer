import DOMPurify from "dompurify";
import { useMemo } from "react";

const URL_PATTERN = /((?:https?:\/\/|www\.)[^\s<]+)/gi;
const URL_TEST = /^(?:https?:\/\/|www\.)[^\s<]+$/i;

interface EmailBodyViewerProps {
  plain: string;
  html: string | null | undefined;
}

export function EmailBodyViewer({ plain, html }: EmailBodyViewerProps) {
  const sanitizedHtml = useMemo(() => {
    if (!html?.trim()) {
      return null;
    }

    return DOMPurify.sanitize(html, {
      ADD_ATTR: ["target", "rel"],
      ALLOWED_URI_REGEXP: /^(?:(?:https?|mailto|tel):|[^a-z]|[a-z+.\-]+(?:[^a-z+.\-:]|$))/i,
    });
  }, [html]);

  if (sanitizedHtml) {
    return (
      <div
        className="email-body prose prose-sm max-w-none text-foreground/90 [&_a]:break-all [&_a]:text-primary [&_a]:underline [&_img]:max-w-full [&_table]:block [&_table]:max-w-full [&_table]:overflow-x-auto"
        dangerouslySetInnerHTML={{ __html: sanitizedHtml }}
      />
    );
  }

  return (
    <div className="whitespace-pre-wrap text-sm leading-7 text-foreground/90">
      {linkifyPlainText(plain)}
    </div>
  );
}

function linkifyPlainText(text: string) {
  const parts = text.split(URL_PATTERN);

  return parts.map((part, index) => {
    if (!URL_TEST.test(part)) {
      return part;
    }

    const href = part.startsWith("http") ? part : `https://${part}`;
    return (
      <a
        key={`${href}-${index}`}
        href={href}
        target="_blank"
        rel="noopener noreferrer"
        className="break-all text-primary underline"
      >
        {part}
      </a>
    );
  });
}
