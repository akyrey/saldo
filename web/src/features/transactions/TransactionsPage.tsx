import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { ChartColumn, ListChecks, Plus } from "lucide-react";
import { useState } from "react";
import { PageHeader } from "@/components/PageHeader";
import { QueryState } from "@/components/QueryState";
import { Button } from "@/components/ui/button";
import { accountsQuery } from "@/features/accounts/queries";
import { billsQuery } from "@/features/bills/queries";
import { budgetsQuery } from "@/features/budgets/queries";
import { categoriesQuery } from "@/features/categories/queries";
import { reportFilters } from "@/features/reports/report-model";
import type { PresetView } from "@/features/saved-views/SavedViewChips";
import { SavedViewChips } from "@/features/saved-views/SavedViewChips";
import { byId } from "@/features/shared/lookup";
import { tagsQuery } from "@/features/tags/queries";
import { cn } from "@/lib/utils";
import { TemplatePicker } from "@/features/templates/TemplatePicker";
import { BulkBar } from "./BulkBar";
import { toggled, toggledPage } from "./bulk-model";
import { Pager } from "./Pager";
import { transactionsQuery } from "./queries";
import { TransactionFilters } from "./TransactionFilters";
import { TransactionTable } from "./TransactionTable";
import { NONE, parseTransactionSearch, viewFilters } from "./search";

/** Withdrawals and deposits still waiting for a category. */
const PRESETS: readonly PresetView[] = [{ label: "Uncategorised", filters: { category_id: NONE } }];
const normalize = (raw: Record<string, unknown>) => viewFilters(parseTransactionSearch(raw));

export function TransactionsPage() {
  const search = useSearch({ from: "/app/transactions" });
  const { scope } = useSearch({ from: "/app" });
  const navigate = useNavigate({ from: "/transactions" });
  const { scope: _scope, ...filters } = search;
  const list = useQuery(transactionsQuery(filters, scope));
  const accounts = useQuery(accountsQuery());
  const categories = useQuery(categoriesQuery);
  const tags = useQuery(tagsQuery);
  const budgets = useQuery(budgetsQuery);
  const bills = useQuery(billsQuery);
  const [selecting, setSelecting] = useState(false);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  const pageIds = list.data?.data.map((g) => g.id) ?? [];
  // Actions only ever touch rows on screen: a filter change, another page or
  // a transaction deleted elsewhere drops it from what a bulk action sends.
  const visibleSelected = pageIds.filter((id) => selected.has(id));
  const selection = selecting
    ? { selected, onToggle: (id: string) => setSelected((s) => toggled(s, id)) }
    : undefined;

  return (
    <div>
      <PageHeader
        title="Transactions"
        actions={
          <div className="flex flex-wrap items-center gap-2">
            {/* Phones get it on the new-transaction page instead, to keep the header short. */}
            <div className="hidden sm:block">
              <TemplatePicker />
            </div>
            <Button size="sm" variant="outline" asChild>
              <Link
                to="/reports/$report"
                params={{ report: "by-category" }}
                search={{ from: filters.from, to: filters.to, ...reportFilters(filters) }}
              >
                <ChartColumn /> Report
              </Link>
            </Button>
            <Button
              size="sm"
              variant={selecting ? "secondary" : "outline"}
              aria-pressed={selecting}
              onClick={() => {
                setSelecting(!selecting);
                setSelected(new Set());
              }}
            >
              <ListChecks /> {selecting ? "Done" : "Select"}
            </Button>
            <Button size="sm" asChild>
              <Link to="/transactions/new">
                <Plus /> New transaction
              </Link>
            </Button>
          </div>
        }
      />
      <SavedViewChips
        page="transactions"
        current={viewFilters(filters)}
        normalize={normalize}
        presets={PRESETS}
        onApply={(next) =>
          void navigate({
            search: (prev) => ({ scope: prev.scope, ...parseTransactionSearch(next) }),
          })
        }
      />
      <TransactionFilters
        key={filters.q ?? ""}
        value={filters}
        accounts={accounts.data ?? []}
        categories={categories.data ?? []}
        tags={tags.data ?? []}
        budgets={budgets.data ?? []}
        bills={bills.data ?? []}
        isSearching={list.isFetching}
        onChange={(changes) =>
          void navigate({ search: (prev) => ({ ...prev, ...changes, page: undefined }) })
        }
      />
      {selecting ? (
        <BulkBar
          selectedIds={visibleSelected}
          categories={categories.data ?? []}
          budgets={budgets.data ?? []}
          tags={tags.data ?? []}
          onTogglePage={() => setSelected((s) => toggledPage(s, pageIds))}
          onClear={() => setSelected(new Set())}
        />
      ) : null}
      <QueryState isPending={list.isPending} error={list.error} />
      {list.data ? (
        // While new results load, the previous ones stay on screen, dimmed.
        <div
          aria-busy={list.isPlaceholderData}
          className={cn("transition-opacity", list.isPlaceholderData && "opacity-50")}
        >
          <TransactionTable
            groups={list.data.data}
            accounts={byId(accounts.data)}
            categories={byId(categories.data)}
            selection={selection}
          />
          <Pager
            page={list.data.meta.page}
            hasNext={list.data.meta.has_more}
            onPage={(page) =>
              void navigate({ search: (prev) => ({ ...prev, page: page > 1 ? page : undefined }) })
            }
          />
        </div>
      ) : null}
    </div>
  );
}
