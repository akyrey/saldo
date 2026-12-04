import { useQuery } from "@tanstack/react-query";
import { Link, useSearch } from "@tanstack/react-router";
import { Inbox } from "lucide-react";
import { Button } from "@/components/ui/button";
import { attentionQuery, badgeText } from "./queries";

/** The header button to "Needs attention", with the count as a badge. */
export function AttentionLink() {
  const { scope } = useSearch({ from: "/app" });
  const attention = useQuery(attentionQuery(scope));
  const badge = badgeText(attention.data?.total ?? 0);
  const label = badge ? `Needs attention (${badge})` : "Needs attention";
  return (
    <Button variant="ghost" size="icon" asChild>
      <Link to="/attention" aria-label={label} title={label} className="relative">
        <Inbox />
        {badge ? (
          <span
            aria-hidden
            data-testid="attention-badge"
            className="absolute -top-0.5 -right-0.5 min-w-4 rounded-full bg-destructive px-1 text-center text-[10px] leading-4 font-semibold text-white"
          >
            {badge}
          </span>
        ) : null}
      </Link>
    </Button>
  );
}
