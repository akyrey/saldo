import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { explain } from "@/api/errors";
import { Amount } from "@/components/Amount";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useDebounced } from "@/lib/use-debounced";
import { LINK_WINDOW_DAYS, linkableSplits, linkedElsewhere, linkSearch } from "./link-model";
import { type Line, linkCandidatesQuery } from "./queries";

/** How long typing pauses before the search runs. */
const SEARCH_DELAY_MS = 300;

interface LinkPickerProps {
  line: Line;
  lines: readonly Line[];
  accountId: string;
  currency: string;
  onLink: (splitId: string) => void;
  onClose: () => void;
}

/** Picks an existing transaction of the account for a line to link to. */
export function LinkPicker({ line, lines, accountId, currency, onLink, onClose }: LinkPickerProps) {
  const [text, setText] = useState("");
  const search = linkSearch(line, accountId, currency, useDebounced(text, SEARCH_DELAY_MS));
  const result = useQuery(linkCandidatesQuery(search));
  const splits = linkableSplits(
    result.data ?? [],
    accountId,
    line.booked_date,
    linkedElsewhere(lines, line.position),
  );
  const label = `${line.booked_date} ${line.description}`;

  return (
    <span className="mt-1 flex flex-col gap-2 rounded-md bg-muted/50 p-2 text-xs">
      <span className="flex items-center gap-2">
        <Input
          className="h-8"
          aria-label={`Search transactions for ${label}`}
          placeholder="Any amount: search the description"
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <Button variant="ghost" size="sm" onClick={onClose}>
          Close
        </Button>
      </span>
      <span className="text-muted-foreground">
        {text.trim() ? "Matching the text" : "Same amount"}, within {LINK_WINDOW_DAYS} days
      </span>
      {result.error ? <span className="text-destructive">{explain(result.error)}</span> : null}
      {result.isPending ? <span>Loading…</span> : null}
      {result.data && splits.length === 0 ? <span>No transaction found.</span> : null}
      <ul className="flex flex-col gap-1">
        {splits.map((split) => (
          <li key={split.id} className="flex items-center gap-2">
            <span className="w-20 shrink-0 text-muted-foreground">{split.date}</span>
            <span className="min-w-0 flex-1 truncate">{split.description}</span>
            <Amount value={split.amount} currency={currency} />
            <Button
              size="sm"
              variant="outline"
              aria-label={`Link ${label} to ${split.date} ${split.description}`}
              onClick={() => onLink(split.id)}
            >
              Link
            </Button>
          </li>
        ))}
      </ul>
    </span>
  );
}
