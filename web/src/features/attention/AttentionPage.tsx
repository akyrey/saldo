import { useQuery } from "@tanstack/react-query";
import { Link, useSearch } from "@tanstack/react-router";
import type { ReactNode } from "react";
import { PageHeader } from "@/components/PageHeader";
import { QueryState } from "@/components/QueryState";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { NONE } from "@/features/transactions/search";
import { attentionQuery, type Attention } from "./queries";

const LINK = "font-medium text-primary hover:underline";

function Section(props: { title: string; count: number; children: ReactNode }) {
  return (
    <Card>
      <CardHeader>
        <CardTitle className="flex items-center gap-2 text-base">
          {props.title}
          <span className="rounded-full bg-muted px-2 py-0.5 text-xs">{props.count}</span>
        </CardTitle>
      </CardHeader>
      <CardContent className="text-sm">{props.children}</CardContent>
    </Card>
  );
}

function Nothing() {
  return <p className="text-muted-foreground">Nothing here.</p>;
}

function Uncategorised({ data }: { data: Attention["uncategorised"] }) {
  return (
    <Section title="Without a category" count={data.count}>
      {data.count === 0 ? (
        <Nothing />
      ) : (
        <p>
          {data.count} withdrawals and deposits since {data.from} have no category.{" "}
          <Link
            to="/transactions"
            search={{ category_id: NONE, from: data.from, to: data.to }}
            className={LINK}
          >
            Review them
          </Link>{" "}
          (select several to set a category at once).
        </p>
      )}
    </Section>
  );
}

type BillRows = Attention["overdue_bills"];

function BillList({ title, bills }: { title: string; bills: BillRows }) {
  return (
    <Section title={title} count={bills.length}>
      {bills.length === 0 ? <Nothing /> : null}
      <ul className="grid gap-1">
        {bills.map((bill) => (
          <li key={bill.period_id} className="flex flex-wrap justify-between gap-2">
            <Link to="/bills/$billId" params={{ billId: bill.bill_id }} className={LINK}>
              {bill.name}
            </Link>
            <span className="text-muted-foreground">
              due {bill.due_date} ·{" "}
              {bill.amount_min === bill.amount_max
                ? bill.amount_max
                : `${bill.amount_min}–${bill.amount_max}`}{" "}
              {bill.currency}
            </span>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function Drafts({ drafts }: { drafts: Attention["statement_drafts"] }) {
  return (
    <Section title="Statement imports in draft" count={drafts.length}>
      {drafts.length === 0 ? <Nothing /> : null}
      <ul className="grid gap-1">
        {drafts.map((draft) => (
          <li key={draft.id} className="flex flex-wrap justify-between gap-2">
            <Link
              to="/statement-imports/$importId"
              params={{ importId: draft.id }}
              className={LINK}
            >
              {draft.account_name}: {draft.filename}
            </Link>
            <span className="text-muted-foreground">
              {draft.line_count} lines · uploaded {draft.created_at.slice(0, 10)}
            </span>
          </li>
        ))}
      </ul>
    </Section>
  );
}

function StaleReconciliations({ stale }: { stale: Attention["stale_reconciliations"] }) {
  return (
    <Section title="Not reconciled lately" count={stale.length}>
      {stale.length === 0 ? <Nothing /> : null}
      <ul className="grid gap-1">
        {stale.map((account) => (
          <li key={account.account_id} className="flex flex-wrap justify-between gap-2">
            <Link
              to="/accounts/$accountId/reconcile"
              params={{ accountId: account.account_id }}
              search={{}}
              className={LINK}
            >
              {account.account_name}
            </Link>
            <span className="text-muted-foreground">
              last statement {account.last_statement_date} ({account.days_since} days ago)
            </span>
          </li>
        ))}
      </ul>
    </Section>
  );
}

/** Everything that wants a decision, one card per kind. */
export function AttentionPage() {
  const { scope } = useSearch({ from: "/app" });
  const attention = useQuery(attentionQuery(scope));
  const data = attention.data;
  return (
    <div>
      <PageHeader title="Needs attention" />
      <QueryState isPending={attention.isPending} error={attention.error} />
      {data ? (
        <div className="grid gap-4 md:grid-cols-2">
          {data.total === 0 ? (
            <p className="text-sm text-muted-foreground md:col-span-2">
              All caught up: nothing needs a decision.
            </p>
          ) : null}
          <Uncategorised data={data.uncategorised} />
          <BillList title="Overdue bills" bills={data.overdue_bills} />
          <Drafts drafts={data.statement_drafts} />
          <StaleReconciliations stale={data.stale_reconciliations} />
          <BillList title="Bills due this month" bills={data.bills_due_this_month} />
        </div>
      ) : null}
    </div>
  );
}
