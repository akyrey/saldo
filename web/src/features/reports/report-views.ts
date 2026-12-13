// Saved views of the report page: which report, and its URL settings.
import type { StoredFilters } from "@/features/saved-views/queries";
import {
  isReportKind,
  parseReportSearch,
  type ReportKind,
  type ReportSearch,
} from "./report-model";
import { parseTrendSearch, type TrendSearch } from "./trend-model";

/** Everything the report page reads from its URL, besides the app's scope. */
export type ReportPageSearch = ReportSearch & TrendSearch;

/** Reads the report page's URL settings, dropping anything malformed. */
export function parseReportPageSearch(raw: Record<string, unknown>): ReportPageSearch {
  return { ...parseReportSearch(raw), ...parseTrendSearch(raw) };
}

/**
 * A report as a view stores it: its kind under `report`, then the settings
 * that are set (numbers as text; the scope is the viewer's, so it stays out).
 * Dates are stored only when picked, so a view without them keeps showing
 * the twelve months up to today.
 */
export function storedReportView(
  kind: ReportKind,
  search: ReportPageSearch & { scope?: unknown },
): StoredFilters {
  const stored: StoredFilters = { report: kind };
  for (const [key, value] of Object.entries(search)) {
    if (key === "scope") continue;
    if (typeof value === "string" || typeof value === "boolean") stored[key] = value;
    else if (typeof value === "number") stored[key] = String(value);
  }
  return stored;
}

/** A stored view read back: its report and settings, or null when the kind is unknown. */
export function reportView(
  raw: Record<string, unknown>,
): { report: ReportKind; search: ReportPageSearch } | null {
  const report = typeof raw.report === "string" && isReportKind(raw.report) ? raw.report : null;
  return report ? { report, search: parseReportPageSearch(raw) } : null;
}

/** The stored form a view has after reading it back, to compare with the page's. */
export function normalizeReportView(raw: Record<string, unknown>): StoredFilters {
  const view = reportView(raw);
  return view ? storedReportView(view.report, view.search) : {};
}
