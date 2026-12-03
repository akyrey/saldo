import type { components } from "@/api/schema";

export type BulkUpdateRequest = components["schemas"]["BulkUpdateRequest"];
export type BulkUpdateResult = components["schemas"]["BulkUpdateView"];

/** The most groups one bulk request may name (the server's limit). */
export const MAX_BULK = 200;

/** Picker value meaning "clear it" (a category or budget set to null). */
export const CLEAR = "__clear";

/** What a bulk action changes; one at a time, like a menu choice. */
export type BulkAction =
  | { kind: "category"; value: string }
  | { kind: "budget"; value: string }
  | { kind: "add_tag"; tagId: string }
  | { kind: "remove_tag"; tagId: string };

/** A new set with `id` added or removed. */
export function toggled(selected: ReadonlySet<string>, id: string): Set<string> {
  const next = new Set(selected);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  return next;
}

/** A new set with every id of the page added, or removed when all were already in. */
export function toggledPage(
  selected: ReadonlySet<string>,
  pageIds: readonly string[],
): Set<string> {
  const allIn = pageIds.length > 0 && pageIds.every((id) => selected.has(id));
  const next = new Set(selected);
  for (const id of pageIds) {
    if (allIn) next.delete(id);
    else next.add(id);
  }
  return next;
}

/** The request body for an action on the selected groups. */
export function bulkRequest(groupIds: readonly string[], action: BulkAction): BulkUpdateRequest {
  const group_ids = [...groupIds];
  switch (action.kind) {
    case "category":
      return { group_ids, category_id: action.value === CLEAR ? null : action.value };
    case "budget":
      return { group_ids, budget_id: action.value === CLEAR ? null : action.value };
    case "add_tag":
      return { group_ids, add_tag_ids: [action.tagId] };
    case "remove_tag":
      return { group_ids, remove_tag_ids: [action.tagId] };
  }
}

/** A short sentence about what a bulk update did. */
export function bulkSummary(result: BulkUpdateResult): string {
  const changed = result.updated.length;
  const word = changed === 1 ? "transaction" : "transactions";
  const unchanged = result.unchanged > 0 ? `; ${result.unchanged} already matched` : "";
  return `Updated ${changed} ${word}${unchanged}.`;
}
