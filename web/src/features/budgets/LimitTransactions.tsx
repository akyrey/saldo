import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { ExternalLink } from "lucide-react";
import { QueryState } from "@/components/QueryState";
import { Button } from "@/components/ui/button";
import { NativeSelect } from "@/components/ui/native-select";
import { accountsQuery } from "@/features/accounts/queries";
import { categoriesQuery } from "@/features/categories/queries";
import { byId } from "@/features/shared/lookup";
import { Pager } from "@/features/transactions/Pager";
import { transactionsQuery } from "@/features/transactions/queries";
import { TransactionTable } from "@/features/transactions/TransactionTable";
import type { BudgetLimit } from "./queries";

interface LimitTransactionsProps {
  budgetId: string;
  /** Every limit of the budget, newest first; the picker lists them all. */
  limits: readonly BudgetLimit[];
  /** The limit shown, one of `limits`. */
  limit: BudgetLimit;
  page: number | undefined;
  onLimit: (limitId: string) => void;
  onPage: (page: number) => void;
}

/** The transactions booked on a budget within one limit's dates. */
export function LimitTransactions({
  budgetId,
  limits,
  limit,
  page,
  onLimit,
  onPage,
}: LimitTransactionsProps) {
  const filters = { budget_id: budgetId, from: limit.start_date, to: limit.end_date };
  const transactions = useQuery(transactionsQuery({ ...filters, page }));
  const accounts = useQuery(accountsQuery());
  const categories = useQuery(categoriesQuery);
  return (
    <section className="mt-8 flex flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-lg font-semibold">Transactions</h2>
        <div className="flex flex-wrap items-center gap-2">
          <NativeSelect
            aria-label="Limit period"
            className="w-auto"
            value={limit.id}
            onChange={(e) => onLimit(e.target.value)}
          >
            {limits.map((l) => (
              <option key={l.id} value={l.id}>
                {l.start_date} – {l.end_date}
              </option>
            ))}
          </NativeSelect>
          <Button variant="outline" size="sm" asChild>
            <Link to="/transactions" search={filters}>
              <ExternalLink /> Open in Transactions
            </Link>
          </Button>
        </div>
      </div>
      {/* The list shows whole transactions and every currency; "spent" counts
          only this budget's withdrawals, minus its deposits, in the limit's
          currency. */}
      <p className="text-xs text-muted-foreground">
        Whole transactions with a part in this budget. Their total can differ from what the limit
        counts as spent: its withdrawals minus its deposits (money paid back), in {limit.currency}{" "}
        only.
      </p>
      <QueryState isPending={transactions.isPending} error={transactions.error} />
      {transactions.data ? (
        <>
          <TransactionTable
            groups={transactions.data.data}
            accounts={byId(accounts.data)}
            categories={byId(categories.data)}
          />
          <Pager
            page={transactions.data.meta.page}
            hasNext={transactions.data.meta.has_more}
            onPage={onPage}
          />
        </>
      ) : null}
    </section>
  );
}
