import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { api, call } from "@/api/client";
import { errorMessage } from "@/api/errors";
import { confirmDialog } from "@/components/confirm-dialog";
import { Button } from "@/components/ui/button";
import { Combobox, type ComboboxOption } from "@/components/Combobox";
import type { Budget } from "@/features/budgets/queries";
import type { Category } from "@/features/categories/queries";
import type { Tag } from "@/features/tags/queries";
import { bulkRequest, bulkSummary, CLEAR, MAX_BULK, type BulkAction } from "./bulk-model";

interface BulkBarProps {
  selectedIds: readonly string[];
  categories: readonly Category[];
  budgets: readonly Budget[];
  tags: readonly Tag[];
  /** Selects the current page, or clears it when it is all selected. */
  onTogglePage: () => void;
  /** Empties the selection (after an action, or by hand). */
  onClear: () => void;
}

/** Everything a bulk change touches on screen. */
const AFFECTED = [
  ["transactions"],
  ["balances"],
  ["accounts"],
  ["budgets"],
  ["bills"],
  ["reports"],
  ["attention"],
];

/**
 * One searchable picker (like the transaction editor's) that fires its
 * action as soon as an option is chosen, then empties itself again.
 */
function ActionSelect(props: {
  label: string;
  disabled: boolean;
  options: readonly ComboboxOption[];
  onPick: (value: string) => void;
}) {
  return (
    <Combobox
      aria-label={props.label}
      placeholder={`${props.label}…`}
      disabled={props.disabled}
      options={props.options}
      value=""
      onChange={(value) => {
        if (value) props.onPick(value);
      }}
      className="w-full sm:w-44"
    />
  );
}

/** The bar shown while selecting transactions: one change for all of them. */
export function BulkBar(props: BulkBarProps) {
  const queryClient = useQueryClient();
  const [message, setMessage] = useState<string | null>(null);
  const count = props.selectedIds.length;
  const refresh = () =>
    Promise.all(AFFECTED.map((queryKey) => queryClient.invalidateQueries({ queryKey })));

  const update = useMutation({
    mutationFn: async (action: BulkAction) =>
      (
        await call(
          api.POST("/api/v1/transactions/bulk-update", {
            body: bulkRequest(props.selectedIds, action),
          }),
        )
      ).data,
    onSuccess: async (result) => {
      setMessage(bulkSummary(result));
      props.onClear();
      await refresh();
    },
    onError: (error) => setMessage(errorMessage(error)),
  });
  const remove = useMutation({
    mutationFn: async () =>
      (
        await call(
          api.POST("/api/v1/transactions/bulk-delete", {
            body: { group_ids: [...props.selectedIds] },
          }),
        )
      ).data,
    onSuccess: async (result) => {
      setMessage(`Deleted ${result.deleted} transactions.`);
      props.onClear();
      await refresh();
    },
    onError: (error) => setMessage(errorMessage(error)),
  });

  const busy = update.isPending || remove.isPending;
  const tooMany = count > MAX_BULK;
  const disabled = busy || count === 0 || tooMany;
  const tagOptions = props.tags.map((t) => ({ value: t.id, label: t.name }));
  return (
    <div
      role="region"
      aria-label="Bulk edit"
      className="sticky top-14 z-[5] mb-3 flex flex-wrap items-center gap-2 rounded-md border bg-background p-2 shadow-sm"
    >
      <span className="text-sm font-medium" aria-live="polite">
        {count} selected
      </span>
      <Button size="sm" variant="outline" onClick={props.onTogglePage}>
        Select page
      </Button>
      <Button size="sm" variant="ghost" onClick={props.onClear} disabled={count === 0}>
        Clear
      </Button>
      <ActionSelect
        label="Set category"
        disabled={disabled}
        options={[
          { value: CLEAR, label: "No category" },
          ...props.categories.map((c) => ({ value: c.id, label: c.name })),
        ]}
        onPick={(value) => update.mutate({ kind: "category", value })}
      />
      <ActionSelect
        label="Set budget"
        disabled={disabled}
        options={[
          { value: CLEAR, label: "No budget" },
          ...props.budgets.filter((b) => b.active).map((b) => ({ value: b.id, label: b.name })),
        ]}
        onPick={(value) => update.mutate({ kind: "budget", value })}
      />
      <ActionSelect
        label="Add tag"
        disabled={disabled}
        options={tagOptions}
        onPick={(tagId) => update.mutate({ kind: "add_tag", tagId })}
      />
      <ActionSelect
        label="Remove tag"
        disabled={disabled}
        options={tagOptions}
        onPick={(tagId) => update.mutate({ kind: "remove_tag", tagId })}
      />
      <Button
        size="sm"
        variant="destructive"
        disabled={disabled}
        onClick={async () => {
          const question = `Delete ${count} transactions? This cannot be undone.`;
          if (await confirmDialog(question, "Delete")) {
            remove.mutate();
          }
        }}
      >
        Delete
      </Button>
      {tooMany ? (
        <span className="text-sm text-destructive">At most {MAX_BULK} at once.</span>
      ) : null}
      {message ? (
        <span role="status" className="text-sm text-muted-foreground">
          {message}
        </span>
      ) : null}
    </div>
  );
}
