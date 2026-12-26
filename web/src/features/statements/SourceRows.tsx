import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { Amount } from "@/components/Amount";
import { ExpandableText } from "@/components/ExpandableText";
import { QueryState } from "@/components/QueryState";
import { Badge } from "@/components/ui/badge";
import { Pager } from "@/features/transactions/Pager";
import { cn } from "@/lib/utils";
import { SourceRowFilters } from "./SourceRowFilters";
import { isFiltered, rowDetails, rowTitle } from "./sources-model";
import { type SourceRow, sourceRowsQuery } from "./sources-queries";

/** The stored rows of every upload: search, filters and pages. */
export function SourceRows() {
  const { scope: _scope, ...filters } = useSearch({ from: "/app/sources" });
  const navigate = useNavigate({ from: "/sources" });
  const rows = useQuery(sourceRowsQuery(filters));

  return (
    <section aria-label="Rows" className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="text-sm font-semibold">Rows</h2>
        {rows.data ? (
          <span className="text-sm text-muted-foreground">
            {rows.data.meta.total} {isFiltered(filters) ? "found" : "in all"}
          </span>
        ) : null}
      </div>
      <SourceRowFilters
        key={filters.q ?? ""}
        value={filters}
        isSearching={rows.isPlaceholderData}
        onChange={(changes) =>
          void navigate({ search: (prev) => ({ ...prev, ...changes, page: undefined }) })
        }
      />
      <QueryState isPending={rows.isPending} error={rows.error} />
      {rows.data ? (
        <div
          aria-busy={rows.isPlaceholderData}
          className={cn("transition-opacity", rows.isPlaceholderData && "opacity-50")}
        >
          {rows.data.data.length > 0 ? (
            <ul className="divide-y rounded-md border text-sm">
              {rows.data.data.map((row) => (
                <SourceRowItem key={row.id} row={row} />
              ))}
            </ul>
          ) : (
            <p className="text-sm text-muted-foreground">
              {isFiltered(filters) ? "No rows match these filters." : "No rows here."}
            </p>
          )}
          <Pager
            page={rows.data.meta.page}
            hasNext={rows.data.meta.page * rows.data.meta.per_page < rows.data.meta.total}
            pages={Math.max(1, Math.ceil(rows.data.meta.total / rows.data.meta.per_page))}
            onPage={(page) =>
              void navigate({ search: (prev) => ({ ...prev, page: page > 1 ? page : undefined }) })
            }
          />
        </div>
      ) : null}
    </section>
  );
}

function SourceRowItem({ row }: { row: SourceRow }) {
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 px-3 py-2">
      <span className="w-24 shrink-0 text-muted-foreground">{row.date}</span>
      <div className="min-w-48 flex-1">
        <ExpandableText text={rowTitle(row)} />
        <p className="text-xs break-words text-muted-foreground">{rowDetails(row).join(" · ")}</p>
      </div>
      {row.excluded ? <Badge>never charged</Badge> : null}
      <RowUse row={row} />
      <Amount value={row.amount} currency={row.currency} />
    </li>
  );
}

/** Links a used row to its transaction; a draft import has none yet. */
function RowUse({ row }: { row: SourceRow }) {
  if (row.group_id) {
    return (
      <Link
        to="/transactions/$groupId/edit"
        params={{ groupId: row.group_id }}
        aria-label={`Open the transaction of ${rowTitle(row)}`}
        className="text-xs underline underline-offset-4"
      >
        Transaction
      </Link>
    );
  }
  return row.matched ? <Badge>in a draft import</Badge> : null;
}
