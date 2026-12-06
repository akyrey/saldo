import { Amount } from "@/components/Amount";
import { ExpandableText } from "@/components/ExpandableText";
import { Button } from "@/components/ui/button";
import { findingLabel, summaryNotes } from "./review-model";

interface Recheck {
  run: () => void;
  disabled: boolean;
  running: boolean;
}

/**
 * What the statement says about existing transactions, and the rows it
 * skipped. `recheck` looks for those transactions again, after linking lines
 * or changing transactions; `null` when the import is closed.
 */
export function ReviewNotes({
  summary,
  currency,
  recheck,
}: {
  summary: unknown;
  currency: string;
  recheck: Recheck | null;
}) {
  const { findings, unsupported, more } = summaryNotes(summary);
  return (
    <div className="grid gap-4 sm:grid-cols-2">
      {findings.length > 0 || recheck ? (
        <section aria-label="Findings" className="flex flex-col gap-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-sm font-semibold">Existing transactions to check</h2>
            {recheck ? (
              <Button variant="outline" size="sm" disabled={recheck.disabled} onClick={recheck.run}>
                {recheck.running ? "Checking…" : "Check again"}
              </Button>
            ) : null}
          </div>
          {findings.length === 0 ? (
            <p className="text-sm text-muted-foreground">Nothing to check.</p>
          ) : (
            <ul className="divide-y rounded-md border text-sm">
              {findings.map((finding, index) => (
                <li key={index} className="flex flex-wrap items-center gap-2 px-3 py-2">
                  <span className="font-medium">{findingLabel(finding.kind)}</span>
                  <span className="text-muted-foreground">{finding.date}</span>
                  <ExpandableText text={finding.description} className="min-w-0 flex-1" />
                  <Amount value={finding.amount} currency={currency} />
                </li>
              ))}
            </ul>
          )}
        </section>
      ) : null}
      {unsupported.length > 0 ? (
        <section aria-label="Rows not imported" className="flex flex-col gap-2">
          <h2 className="text-sm font-semibold">Rows not imported</h2>
          <ul className="rounded-md border px-3 py-2 text-sm text-muted-foreground">
            {unsupported.map((row) => (
              <li key={row.row}>
                Row {row.row}: {row.reason}
              </li>
            ))}
            {more > 0 ? <li>and {more} more</li> : null}
          </ul>
        </section>
      ) : null}
    </div>
  );
}
