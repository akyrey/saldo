import { useState } from "react";
import { cn } from "@/lib/utils";

interface ExpandableTextProps {
  text: string;
  className?: string;
}

/**
 * One truncated line of text. Hovering shows the whole text as a tooltip;
 * clicking (or tapping, where there is no hover) wraps it in place.
 */
export function ExpandableText({ text, className }: ExpandableTextProps) {
  const [expanded, setExpanded] = useState(false);
  return (
    <button
      type="button"
      aria-expanded={expanded}
      title={expanded ? undefined : text}
      onClick={() => setExpanded((open) => !open)}
      className={cn(
        "block w-full cursor-pointer text-left",
        expanded ? "whitespace-normal break-words" : "truncate",
        className,
      )}
    >
      {text}
    </button>
  );
}
