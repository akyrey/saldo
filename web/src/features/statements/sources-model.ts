import { asText, DATE, flag, pick } from "@/features/transactions/search";

/** The kinds of export the Sources page stores, with their labels. */
export const SOURCE_KINDS: Record<string, string> = {
  amazon_orders: "Amazon orders",
  paypal: "PayPal activity",
};

/** The filters on the rows of the Sources page, as they appear in the URL. */
export interface SourceSearch {
  q?: string;
  kind?: string;
  from?: string;
  to?: string;
  /** `true` for rows that explain something, `false` for the others. */
  used?: boolean;
  page?: number;
}

/** Reads the filters from the URL, dropping anything malformed. */
export function parseSourceSearch(raw: Record<string, unknown>): SourceSearch {
  const text = asText(raw.q);
  const page = Number(raw.page);
  return {
    q: typeof text === "string" && text.trim() !== "" ? text.trim() : undefined,
    kind: Object.keys(SOURCE_KINDS).find((kind) => kind === raw.kind),
    from: pick(raw.from, DATE),
    to: pick(raw.to, DATE),
    used: flag(raw.used),
    page: Number.isInteger(page) && page > 1 ? page : undefined,
  };
}

/** Whether any filter is set, to tell "no rows" from "nothing found". */
export function isFiltered({ page: _page, ...filters }: SourceSearch): boolean {
  return Object.values(filters).some((value) => value !== undefined);
}

interface RowLike {
  kind: string;
  external_id: string;
  time?: string | null;
  row_kind: string;
  group_key?: string | null;
  counterparty?: string | null;
  text?: string | null;
  status?: string | null;
}

/** What a row is called: its item or note, else who was paid, else its code. */
export function rowTitle(row: RowLike): string {
  return row.text ?? row.counterparty ?? row.external_id;
}

/** What else is known about a row, without repeating its title. */
export function rowDetails(row: RowLike): string[] {
  const isPayPal = row.kind === "paypal";
  const details = [
    isPayPal ? `PayPal ${row.row_kind}` : "Amazon",
    row.counterparty,
    row.group_key ? `Order ${row.group_key}` : null,
    isPayPal ? `Transaction ${row.external_id}` : null,
    row.status,
    row.time,
  ];
  const title = rowTitle(row);
  return details.filter((detail): detail is string => Boolean(detail) && detail !== title);
}
