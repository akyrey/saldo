// Finding an existing transaction to create a statement line like.

/** The server's page limit; the list is then cut to what fits the line. */
const PER_PAGE = 200;
/** More matches than this are cut off until the person types more. */
const SHOWN = 20;

/** The `/transactions` query the picker sends. */
export interface ReferenceSearch {
  account_id?: string;
  q?: string;
  per_page: number;
}

/** The account's latest transactions or, once some text is typed, any account's. */
export function referenceSearch(accountId: string, text: string): ReferenceSearch {
  const q = text.trim();
  return q ? { q, per_page: PER_PAGE } : { account_id: accountId, per_page: PER_PAGE };
}

/** Whether a line takes money out: its amount, or its first part when that is zero. */
export function isMoneyOut(line: {
  amount: string;
  parts: readonly { amount: string }[];
}): boolean {
  const own = /[1-9]/.test(line.amount) ? line.amount : line.parts[0]?.amount;
  return own?.startsWith("-") ?? false;
}

interface SplitLike {
  id: string;
  kind: string;
  date: string;
  description: string;
  amount: string;
  currency: string;
  source_account_id: string;
  destination_account_id: string;
}

export interface ReferenceOption {
  id: string;
  date: string;
  description: string;
  amount: string;
  currency: string;
  counterpartyId: string;
}

/**
 * The other side when a line of `accountId` can be created like the split,
 * else null; the server checks the same (statements/reference.rs).
 */
function counterpartyOf(split: SplitLike, accountId: string, moneyOut: boolean): string | null {
  const { kind, source_account_id: source, destination_account_id: destination } = split;
  if (kind === "withdrawal") return moneyOut ? destination : null;
  if (kind === "deposit") return moneyOut ? null : source;
  if (kind !== "transfer") return null;
  if (moneyOut) return source === accountId ? destination : null;
  return destination === accountId ? source : null;
}

/** The splits a line can be created like, in the given order. */
export function referenceOptions(
  groups: readonly { splits: readonly SplitLike[] }[],
  accountId: string,
  moneyOut: boolean,
): ReferenceOption[] {
  return groups
    .flatMap((group) => group.splits)
    .flatMap((split): ReferenceOption[] => {
      const counterpartyId = counterpartyOf(split, accountId, moneyOut);
      if (counterpartyId === null) return [];
      const { id, date, description, amount, currency } = split;
      return [{ id, date, description, amount, currency, counterpartyId }];
    })
    .slice(0, SHOWN);
}
