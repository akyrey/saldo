// Report choices, URL search parsing and chart rows, free of React.
import { toMinor } from "@/api/money";
import type { components } from "@/api/schema";
import { monthOf, shiftMonth } from "@/features/budgets/budget-model";
import {
  type PanelFilter,
  parseTransactionSearch,
  type TransactionSearch,
} from "@/features/transactions/search";

export type Interval = "day" | "week" | "month" | "year";
export const INTERVALS: readonly Interval[] = ["day", "week", "month", "year"];

export type ReportKind =
  | "cash-flow"
  | "savings-rate"
  | "net-worth"
  | "by-category"
  | "by-counterparty"
  | "category-averages"
  | "year-over-year"
  | "by-tag"
  | "budget-vs-actual";

export const REPORTS: readonly { kind: ReportKind; title: string; description: string }[] = [
  { kind: "cash-flow", title: "Cash flow", description: "Income and expenses" },
  { kind: "savings-rate", title: "Savings rate", description: "The share of income kept" },
  { kind: "net-worth", title: "Net worth", description: "Assets minus debts over time" },
  { kind: "by-category", title: "By category", description: "Where the money went" },
  { kind: "by-counterparty", title: "By payee", description: "Who the money went to" },
  {
    kind: "category-averages",
    title: "Averages",
    description: "A normal month per category",
  },
  { kind: "year-over-year", title: "Year over year", description: "This year against last" },
  { kind: "by-tag", title: "By tag", description: "Spending per tag" },
  { kind: "budget-vs-actual", title: "Budgets", description: "Budgeted against spent" },
];

/** Reports that take a date span and an interval (the others have their own controls). */
export function takesSpan(kind: ReportKind): boolean {
  return kind !== "year-over-year" && kind !== "category-averages";
}

export function isReportKind(value: string): value is ReportKind {
  return REPORTS.some((r) => r.kind === value);
}

/** Reports that sum transactions, and so take the transaction list's filters. */
const FILTERED_REPORTS: readonly ReportKind[] = [
  "cash-flow",
  "savings-rate",
  "by-category",
  "by-tag",
  "by-counterparty",
];

export function takesFilters(kind: ReportKind): boolean {
  return FILTERED_REPORTS.includes(kind);
}

/**
 * The transaction filters a report takes: all of the list's folded filters
 * but the dates (the report has its own span) and the kind (income and
 * expenses are already apart). Search text (`q`) comes on top.
 */
export const REPORT_FILTERS = [
  "account_id",
  "category_id",
  "tag_id",
  "budget_id",
  "bill_id",
  "reconciled",
  "amount_min",
  "amount_max",
  "has_attachments",
] as const satisfies readonly PanelFilter[];

type ReportFilterKey = (typeof REPORT_FILTERS)[number] | "q";
export type ReportFilters = Pick<TransactionSearch, ReportFilterKey>;

export interface ReportSearch extends ReportFilters {
  from?: string;
  to?: string;
  interval?: Interval;
}

/** The filters set in `search`, without the unset ones (stable for query keys). */
export function reportFilters(search: ReportFilters): ReportFilters {
  const set: ReportFilters = {};
  for (const key of [...REPORT_FILTERS, "q"] as const) {
    const value = search[key];
    if (value !== undefined) Object.assign(set, { [key]: value });
  }
  return set;
}

/**
 * Keeps only valid `from`, `to` (ISO dates), `interval` and transaction
 * filters from a URL, read with the transaction list's own rules.
 */
export function parseReportSearch(search: Record<string, unknown>): ReportSearch {
  const parsed = parseTransactionSearch(search);
  const interval = INTERVALS.find((i) => i === search.interval);
  return { from: parsed.from, to: parsed.to, interval, ...reportFilters(parsed) };
}

/** The span shown when the URL names none: the twelve months up to `today`. */
export function defaultSpan(today: string): { from: string; to: string } {
  return { from: `${shiftMonth(monthOf(today), -11)}-01`, to: today };
}

/**
 * A decimal string as a JS number, **for drawing only**: chart libraries
 * need numbers. Totals and labels always use the exact strings.
 */
export function plotValue(amount: string, places: number): number {
  const minor = toMinor(amount, places);
  return minor === null ? 0 : Number(minor) / 10 ** places;
}

type CashFlowCurrency = components["schemas"]["CashFlowCurrency"];
type NetWorthCurrency = components["schemas"]["NetWorthCurrency"];
type BreakdownCurrency = components["schemas"]["BreakdownCurrency"];
type BudgetCurrency = components["schemas"]["BudgetReportCurrency"];

/** One bar or point of a chart: a label, two plotted values and their exact text. */
export interface ChartRow {
  label: string;
  first: number;
  second: number;
  firstText: string;
  secondText: string;
}

/** A short label for an interval starting at `start`. */
export function intervalLabel(start: string, interval: Interval): string {
  if (interval === "year") return start.slice(0, 4);
  if (interval === "month") return start.slice(0, 7);
  return start;
}

export function cashFlowRows(c: CashFlowCurrency, interval: Interval, places: number): ChartRow[] {
  return c.intervals.map((i) => ({
    label: intervalLabel(i.start, interval),
    first: plotValue(i.income, places),
    second: plotValue(i.expenses, places),
    firstText: i.income,
    secondText: i.expenses,
  }));
}

export function netWorthRows(c: NetWorthCurrency, interval: Interval, places: number): ChartRow[] {
  return c.intervals.map((i) => ({
    label: intervalLabel(i.start, interval),
    first: plotValue(i.value, places),
    second: plotValue(i.change, places),
    firstText: i.value,
    secondText: i.change,
  }));
}

/** The largest `limit` expense items (no zero rows); the rest are left to the table. */
export function breakdownRows(c: BreakdownCurrency, places: number, limit = 10): ChartRow[] {
  return c.items
    .filter((item) => (toMinor(item.expenses, places) ?? 0n) > 0n)
    .slice(0, limit)
    .map((item) => ({
      label: item.name ?? "(none)",
      first: plotValue(item.expenses, places),
      second: plotValue(item.income, places),
      firstText: item.expenses,
      secondText: item.income,
    }));
}

export function budgetRows(c: BudgetCurrency, places: number): ChartRow[] {
  return c.items.map((item) => ({
    label: item.name ?? "Without budget",
    first: plotValue(item.budgeted, places),
    second: plotValue(item.spent, places),
    firstText: item.budgeted,
    secondText: item.spent,
  }));
}
