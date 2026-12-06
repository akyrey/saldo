import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { explain } from "@/api/errors";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import type { Account } from "@/features/accounts/queries";
import { useDebounced } from "@/lib/use-debounced";
import { type Line, linkCandidatesQuery } from "./queries";
import { isMoneyOut, referenceOptions, referenceSearch } from "./reference-model";

/** How long typing pauses before the search runs. */
const SEARCH_DELAY_MS = 300;

interface ReferencePickerProps {
  line: Line;
  accountId: string;
  accounts: readonly Account[];
  onPick: (splitId: string) => void;
  onClose: () => void;
}

/** Picks an existing transaction whose details a new one copies. */
export function ReferencePicker(props: ReferencePickerProps) {
  const { line, accountId, accounts, onPick, onClose } = props;
  const [text, setText] = useState("");
  const search = referenceSearch(accountId, useDebounced(text, SEARCH_DELAY_MS));
  const result = useQuery(linkCandidatesQuery(search));
  const options = referenceOptions(result.data ?? [], accountId, isMoneyOut(line));
  const label = `${line.booked_date} ${line.description}`;

  return (
    <span className="mt-1 flex flex-col gap-2 rounded-md bg-muted/50 p-2 text-xs">
      <span className="flex items-center gap-2">
        <Input
          className="h-8"
          aria-label={`Search a transaction to copy for ${label}`}
          placeholder="Search every account by description"
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <Button variant="ghost" size="sm" onClick={onClose}>
          Close
        </Button>
      </span>
      <span className="text-muted-foreground">
        Copies the description, counterparty, category, budget, bill and tags. The date and amount
        stay the statement&apos;s.
      </span>
      {result.error ? <span className="text-destructive">{explain(result.error)}</span> : null}
      {result.isPending ? <span>Loading…</span> : null}
      {result.data && options.length === 0 ? <span>No transaction found.</span> : null}
      <ul className="flex max-h-64 flex-col gap-1 overflow-y-auto">
        {options.map((option) => (
          <li key={option.id} className="flex items-center gap-2">
            <span className="w-20 shrink-0 text-muted-foreground">{option.date}</span>
            <span className="min-w-0 flex-1 truncate">
              {option.description}{" "}
              <span className="text-muted-foreground">
                {accounts.find((a) => a.id === option.counterpartyId)?.name}
              </span>
            </span>
            <span className="tabular-nums">
              {option.amount} {option.currency}
            </span>
            <Button
              size="sm"
              variant="outline"
              aria-label={`Create ${label} like ${option.date} ${option.description}`}
              onClick={() => onPick(option.id)}
            >
              Use
            </Button>
          </li>
        ))}
      </ul>
    </span>
  );
}
