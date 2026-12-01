// Pure helpers for the meal voucher plan form and summary.
import { normalizeAmountInput } from "@/api/money";
import type { Account } from "@/features/accounts/queries";

/**
 * The voucher values typed in one field, separated by spaces or semicolons:
 * "8 10" or "8,50; 10" give ["8", "10"] and ["8.50", "10"]. A comma is a
 * decimal separator, as elsewhere in the app.
 */
export function parseFaceValues(text: string): string[] {
  return text
    .split(/[\s;]+/)
    .map((part) => normalizeAmountInput(part))
    .filter((part) => part !== "");
}

/** The values as the form shows them again: "8.00 10.00". */
export function faceValuesText(values: readonly string[]): string {
  return values.join(" ");
}

/** Accounts that can pay the rest: active asset accounts other than the vouchers. */
export function restAccounts(accounts: readonly Account[], vouchers: Account): Account[] {
  return accounts.filter((a) => a.type === "asset" && a.active && a.id !== vouchers.id);
}

/** "8.00 or 10.00 EUR", "10.00 EUR". */
export function valuesLabel(values: readonly string[], currency: string): string {
  if (values.length <= 1) return `${values[0] ?? ""} ${currency}`.trim();
  const last = values[values.length - 1];
  return `${values.slice(0, -1).join(", ")} or ${last} ${currency}`;
}
