import { Button } from "@/components/ui/button";
import type { Account } from "@/features/accounts/queries";
import { LinkPicker } from "./LinkPicker";
import type { Line, LinePatch } from "./queries";
import { ReferencePicker } from "./ReferencePicker";

/** What a transaction is picked for: the line is it, or is created like it. */
export type PickMode = "link" | "reference";

interface LineSourceProps {
  line: Line;
  lines: readonly Line[];
  currency: string;
  accountId: string;
  accounts: readonly Account[];
  editable: boolean;
  /** The picker open on this line, if any. */
  picking: PickMode | null;
  onPicking: (mode: PickMode | null) => void;
  onChange: (position: number, patch: LinePatch) => void;
}

const linkButton = "h-auto p-0 text-xs";

/** Links a line to an existing transaction, or creates it like one. */
export function LineSource(props: LineSourceProps) {
  const { line, lines, currency, accountId, accounts, editable, picking } = props;
  const { onPicking, onChange } = props;
  const label = `${line.booked_date} ${line.description}`;
  const change = (patch: LinePatch) => {
    onChange(line.position, patch);
    onPicking(null);
  };
  const like = line.action === "create" ? line.reference_split_id : null;

  return (
    <>
      {like ? (
        <span className="flex flex-wrap items-center gap-2 text-xs">
          <span>Like “{line.reference_description}”</span>
          {editable ? (
            <Button
              variant="link"
              size="sm"
              className={linkButton}
              aria-label={`Stop creating ${label} like another transaction`}
              onClick={() => change({ reference_split_id: null })}
            >
              Remove
            </Button>
          ) : null}
        </span>
      ) : null}
      {editable && picking === "link" ? (
        <LinkPicker
          line={line}
          lines={lines}
          accountId={accountId}
          currency={currency}
          onLink={(splitId) => change({ action: "link", split_id: splitId })}
          onClose={() => onPicking(null)}
        />
      ) : null}
      {editable && picking === "reference" ? (
        <ReferencePicker
          line={line}
          accountId={accountId}
          accounts={accounts}
          onPick={(splitId) => change({ action: "create", reference_split_id: splitId })}
          onClose={() => onPicking(null)}
        />
      ) : null}
      {editable && picking === null ? (
        <span className="flex flex-wrap gap-x-3">
          <Button
            variant="link"
            size="sm"
            className={linkButton}
            aria-label={`Link ${label} to a transaction`}
            onClick={() => onPicking("link")}
          >
            {line.split_id ? "Link to another transaction…" : "Link to a transaction…"}
          </Button>
          <Button
            variant="link"
            size="sm"
            className={linkButton}
            aria-label={`Create ${label} like a transaction`}
            onClick={() => onPicking("reference")}
          >
            {like ? "Create like another one…" : "Create like a transaction…"}
          </Button>
        </span>
      ) : null}
    </>
  );
}
