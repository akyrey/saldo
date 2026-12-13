import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { List } from "lucide-react";
import { Button } from "@/components/ui/button";
import { accountsQuery } from "@/features/accounts/queries";
import { billsQuery } from "@/features/bills/queries";
import { budgetsQuery } from "@/features/budgets/queries";
import { categoriesQuery } from "@/features/categories/queries";
import { tagsQuery } from "@/features/tags/queries";
import { TransactionFilters } from "@/features/transactions/TransactionFilters";
import { REPORT_FILTERS, type ReportFilters } from "./report-model";

interface ReportFilterPanelProps {
  /** The report's span, so "Show transactions" lists the same splits. */
  from: string;
  to: string;
  value: ReportFilters;
  onChange: (changes: Partial<ReportFilters>) => void;
}

/** The transaction list's filters, narrowing a report that sums transactions. */
export function ReportFilterPanel({ from, to, value, onChange }: ReportFilterPanelProps) {
  const accounts = useQuery(accountsQuery());
  const categories = useQuery(categoriesQuery);
  const tags = useQuery(tagsQuery);
  const budgets = useQuery(budgetsQuery);
  const bills = useQuery(billsQuery);
  return (
    <div>
      <TransactionFilters
        // Remounts the search box when the URL's text changes elsewhere.
        key={value.q ?? ""}
        value={value}
        fields={REPORT_FILTERS}
        accounts={accounts.data ?? []}
        categories={categories.data ?? []}
        tags={tags.data ?? []}
        budgets={budgets.data ?? []}
        bills={bills.data ?? []}
        onChange={onChange}
      />
      <div className="-mt-2 flex justify-end">
        <Button variant="link" size="sm" asChild>
          <Link to="/transactions" search={{ from, to, ...value }}>
            <List /> Show transactions
          </Link>
        </Button>
      </div>
    </div>
  );
}
