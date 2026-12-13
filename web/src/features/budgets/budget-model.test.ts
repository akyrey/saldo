import { describe, expect, it } from "vitest";
import {
  chooseLimit,
  EMPTY_BUDGET_FORM,
  limitTotal,
  monthLabel,
  monthOf,
  monthRange,
  parseMonth,
  progress,
  shiftMonth,
  toBudgetRequest,
} from "./budget-model";

describe("months", () => {
  it("parses, shifts and spans months", () => {
    expect(monthOf("2026-11-13")).toBe("2026-11");
    expect(parseMonth("2026-11")).toBe("2026-11");
    expect(parseMonth("2026-13")).toBeUndefined();
    expect(parseMonth(5)).toBeUndefined();
    expect(shiftMonth("2026-12", 1)).toBe("2027-01");
    expect(shiftMonth("2026-01", -1)).toBe("2025-12");
    expect(monthRange("2024-02")).toEqual({ from: "2024-02-01", to: "2024-02-29" });
    expect(monthRange("2026-11")).toEqual({ from: "2026-11-01", to: "2026-11-30" });
    expect(monthLabel("2026-11", "en-US")).toBe("November 2026");
  });
});

describe("progress", () => {
  it("measures spending exactly and caps the bar", () => {
    expect(progress("0.10", "0.30", 2)).toEqual({ percent: 33, overspent: false });
    expect(progress("300.00", "300.00", 2)).toEqual({ percent: 100, overspent: false });
    expect(progress("450.00", "300.00", 2)).toEqual({ percent: 100, overspent: true });
    expect(progress("0.00", "0.00", 2)).toEqual({ percent: 0, overspent: false });
  });
});

describe("limitTotal", () => {
  it("adds what was carried in, which may be negative", () => {
    expect(limitTotal({ amount: "100.00", carried: "60.00" }, 2)).toBe("160.00");
    expect(limitTotal({ amount: "100.00", carried: "-120.50" }, 2)).toBe("-20.50");
    expect(limitTotal({ amount: "100", carried: "0" }, 0)).toBe("100");
  });
});

describe("toBudgetRequest", () => {
  it("trims and leaves out an empty automatic limit", () => {
    expect(toBudgetRequest({ ...EMPTY_BUDGET_FORM, name: " Food ", notes: " " })).toEqual({
      name: "Food",
      active: true,
      notes: null,
      auto_budget: null,
      carry: "none",
    });
  });

  it("sends an automatic limit with a normalised amount and the carry", () => {
    const form = {
      ...EMPTY_BUDGET_FORM,
      name: "Fun",
      autoType: "reset",
      autoAmount: "12,5",
      carry: "all",
    };
    expect(toBudgetRequest(form).carry).toBe("all");
    expect(toBudgetRequest(form).auto_budget).toEqual({
      type: "reset",
      period: "monthly",
      amount: "12.5",
    });
  });
});

describe("chooseLimit", () => {
  // Newest first, as the server lists them.
  const limits = [
    { id: "dec", start_date: "2026-12-01", end_date: "2026-12-31" },
    { id: "nov", start_date: "2026-11-01", end_date: "2026-11-30" },
  ];

  it("picks the limit the URL names", () => {
    expect(chooseLimit(limits, "nov", "2026-12-13")?.id).toBe("nov");
  });

  it("picks the limit covering today when the URL names none or an unknown one", () => {
    expect(chooseLimit(limits, undefined, "2026-11-30")?.id).toBe("nov");
    expect(chooseLimit(limits, "gone", "2026-12-01")?.id).toBe("dec");
  });

  it("falls back to the newest limit when none covers today", () => {
    expect(chooseLimit(limits, undefined, "2027-02-01")?.id).toBe("dec");
  });

  it("gives nothing without limits", () => {
    expect(chooseLimit([], undefined, "2026-12-13")).toBeUndefined();
  });
});
