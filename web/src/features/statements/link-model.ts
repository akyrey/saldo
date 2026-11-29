// Finding an existing transaction to link a statement line to by hand.
import { addDays } from "@/lib/dates";

/** How far either side of the line's date the picker looks. */
export const LINK_WINDOW_DAYS = 30;

/** The `/transactions` query the picker sends. */
export interface LinkSearch {
  account_id: string;
  from: string;
  to: string;
  currency: string;
  amount_min?: string;
  amount_max?: string;
  q?: string;
  per_page: number;
}

/** At most this many groups; the window and amount keep the list short. */
const PER_PAGE = 50;

interface LineDateAmount {
  booked_date: string;
  amount: string;
}

/**
 * The account's transactions near the line: the same amount, or, once the
 * owner types some text, any amount whose description contains it.
 */
export function linkSearch(
  line: LineDateAmount,
  accountId: string,
  currency: string,
  text: string,
): LinkSearch {
  const base = {
    account_id: accountId,
    from: addDays(line.booked_date, -LINK_WINDOW_DAYS),
    to: addDays(line.booked_date, LINK_WINDOW_DAYS),
    currency,
    per_page: PER_PAGE,
  };
  const q = text.trim();
  if (q) return { ...base, q };
  // Split amounts are positive; the line's sign is the direction.
  const amount = line.amount.replace(/^-/, "");
  return { ...base, amount_min: amount, amount_max: amount };
}

export interface LinkableSplit {
  id: string;
  date: string;
  description: string;
  /** Signed for the account, like a statement line. */
  amount: string;
}

interface SplitLike {
  id: string;
  date: string;
  description: string;
  amount: string;
  source_account_id: string;
  destination_account_id: string;
}

/** Days between two `YYYY-MM-DD` dates, ignoring direction. */
function daysApart(a: string, b: string): number {
  const day = 86_400_000;
  return Math.abs(Date.parse(`${a}T00:00:00Z`) - Date.parse(`${b}T00:00:00Z`)) / day;
}

/**
 * The splits on the account that no other line links to, signed for the
 * account, the closest to `date` first.
 */
export function linkableSplits(
  groups: readonly { splits: readonly SplitLike[] }[],
  accountId: string,
  date: string,
  taken: ReadonlySet<string>,
): LinkableSplit[] {
  return groups
    .flatMap((group) => group.splits)
    .filter((split) => !taken.has(split.id))
    .flatMap((split): LinkableSplit[] => {
      const base = { id: split.id, date: split.date, description: split.description };
      if (split.source_account_id === accountId) return [{ ...base, amount: `-${split.amount}` }];
      if (split.destination_account_id === accountId) return [{ ...base, amount: split.amount }];
      return [];
    })
    .sort((a, b) => daysApart(a.date, date) - daysApart(b.date, date));
}

/** The splits other lines of the import already link to. */
export function linkedElsewhere(
  lines: readonly { position: number; action: string; split_id?: string | null }[],
  position: number,
): Set<string> {
  return new Set(
    lines
      .filter((l) => l.position !== position && l.action === "link" && l.split_id)
      .map((l) => l.split_id as string),
  );
}
