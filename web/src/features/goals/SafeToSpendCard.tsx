import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Amount } from "@/components/Amount";
import { QueryState } from "@/components/QueryState";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { isBelowZero } from "@/features/reports/forecast-model";
import { cn } from "@/lib/utils";
import { ADDING_PARTS, PART_LABELS, type SafeToSpend, safeToSpendQuery } from "./queries";
import { readIncludeUsual, writeIncludeUsual } from "./usual-preference";

type Item = SafeToSpend["items"][number];

/** The part whose items can be a long list, collapsed and optional. */
const USUAL = "usual";

/** This month's safe-to-spend figure, per day, and how it is made up. */
export function SafeToSpendCard({ scope }: { scope?: string }) {
  const [includeUsual, setIncludeUsual] = useState(readIncludeUsual);
  const query = useQuery(safeToSpendQuery(scope, includeUsual));
  const data = query.data;
  const onIncludeUsual = (include: boolean) => {
    writeIncludeUsual(include);
    setIncludeUsual(include);
  };
  return (
    <Card>
      <CardHeader>
        <CardTitle>Safe to spend this month</CardTitle>
      </CardHeader>
      <CardContent className="flex flex-col gap-2">
        <QueryState isPending={query.isPending} error={query.error} />
        {data ? <SafeToSpendBody data={data} onIncludeUsual={onIncludeUsual} /> : null}
      </CardContent>
    </Card>
  );
}

interface BodyProps {
  data: SafeToSpend;
  onIncludeUsual: (include: boolean) => void;
}

function SafeToSpendBody({ data, onIncludeUsual }: BodyProps) {
  const negative = isBelowZero(data.safe_to_spend);
  return (
    <>
      <p className="flex flex-wrap items-baseline gap-x-4 gap-y-1">
        <Amount
          value={data.safe_to_spend}
          currency={data.currency}
          className={cn("text-2xl font-semibold", negative && "text-destructive")}
          data-testid="safe-to-spend"
        />
        <span className="text-sm text-muted-foreground">
          <Amount value={data.per_day} currency={data.currency} /> a day for {data.days_left}{" "}
          {data.days_left === 1 ? "day" : "days"}
          {data.usual_included ? "" : " (without usual spending)"}
        </span>
      </p>
      <details className="text-sm">
        <summary className="cursor-pointer text-muted-foreground">How this is worked out</summary>
        <ul className="mt-2 divide-y">
          {Object.entries(PART_LABELS).map(([part, label]) => (
            <PartRow
              key={part}
              part={part}
              label={label}
              data={data}
              onIncludeUsual={onIncludeUsual}
            />
          ))}
        </ul>
      </details>
    </>
  );
}

interface PartRowProps extends BodyProps {
  part: string;
  label: string;
}

function PartRow({ part, label, data, onIncludeUsual }: PartRowProps) {
  const value = data.parts[part as keyof SafeToSpend["parts"]];
  const items = data.items.filter((i) => i.part === part);
  const optional = part === USUAL;
  const counted = !optional || data.usual_included;
  return (
    <li className="py-1.5">
      <div className="flex justify-between gap-2">
        <span className="flex items-center gap-2">
          {optional ? (
            <input
              type="checkbox"
              checked={data.usual_included}
              onChange={(e) => onIncludeUsual(e.target.checked)}
              aria-label={`Count ${label.toLowerCase()} in the total`}
            />
          ) : null}
          <span className={cn(!counted && "text-muted-foreground")}>
            {ADDING_PARTS.has(part) ? "+ " : "− "}
            {label}
            {counted ? "" : " (not counted)"}
          </span>
        </span>
        <Amount
          value={value}
          currency={data.currency}
          className={cn(!counted && "text-muted-foreground line-through")}
        />
      </div>
      {items.length === 0 ? null : optional ? (
        <details className="mt-1 pl-4">
          <summary className="cursor-pointer text-xs text-muted-foreground">
            {items.length} {items.length === 1 ? "category" : "categories"}
          </summary>
          <ItemList items={items} currency={data.currency} />
        </details>
      ) : (
        <div className="pl-4">
          <ItemList items={items} currency={data.currency} />
        </div>
      )}
    </li>
  );
}

function ItemList({ items, currency }: { items: Item[]; currency: string }) {
  return (
    <ul className="mt-1 text-xs text-muted-foreground">
      {items.map((item) => (
        <li
          key={`${item.source}-${item.source_id}-${item.date ?? ""}`}
          className="flex justify-between gap-2"
        >
          <span>
            {item.title}
            {item.date ? ` (${item.date})` : ""}
          </span>
          <Amount value={item.amount} currency={currency} />
        </li>
      ))}
    </ul>
  );
}
