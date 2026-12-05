// Saving splits on archived accounts, free of React. The server refuses them
// with `account_inactive` unless the request says the person accepted it.
import type { ErrorDetail } from "@/api/errors";
import type { Account } from "@/features/accounts/queries";
import type { EditorState } from "./editor-model";

export const INACTIVE_ACCOUNT_CODE = "account_inactive";

/** Whether every problem the server found is an archived account, so saving anyway would work. */
export function onlyInactiveAccounts(details: readonly ErrorDetail[]): boolean {
  return details.length > 0 && details.every((d) => d.code === INACTIVE_ACCOUNT_CODE);
}

/** The names of the archived accounts the splits use, each once, in split order. */
export function inactiveAccountNames(state: EditorState, accounts: readonly Account[]): string[] {
  const ids = state.splits.flatMap((row) => [row.source_id, row.destination_id]);
  const names = ids
    .map((id) => accounts.find((a) => a.id === id))
    .filter((a): a is Account => a !== undefined && !a.active)
    .map((a) => a.name);
  return [...new Set(names)];
}

/** The question asked before saving anyway. */
export function inactiveConfirmText(names: readonly string[]): string {
  const which = names.length > 0 ? `: ${names.join(", ")}` : "";
  const noun = names.length === 1 ? "an archived account" : "archived accounts";
  return `This transaction uses ${noun}${which}. Save anyway?`;
}
