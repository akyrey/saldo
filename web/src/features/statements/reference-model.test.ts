import { describe, expect, it } from "vitest";
import { isMoneyOut, referenceOptions, referenceSearch } from "./reference-model";

const split = (id: string, kind: string, source: string, destination: string) => ({
  id,
  kind,
  date: "2026-11-01",
  description: id,
  amount: "1.00",
  currency: "EUR",
  source_account_id: source,
  destination_account_id: destination,
});

describe("referenceSearch", () => {
  it("lists the account's latest, or searches every account once text is typed", () => {
    expect(referenceSearch("a1", "  ")).toEqual({ account_id: "a1", per_page: 200 });
    expect(referenceSearch("a1", " net ")).toEqual({ q: "net", per_page: 200 });
  });
});

describe("isMoneyOut", () => {
  it("reads the sign, or the first part's when the line itself is zero", () => {
    expect(isMoneyOut({ amount: "-1.50", parts: [] })).toBe(true);
    expect(isMoneyOut({ amount: "1.50", parts: [{ amount: "-8.00" }] })).toBe(false);
    expect(isMoneyOut({ amount: "0.00", parts: [{ amount: "-8.00" }] })).toBe(true);
    expect(isMoneyOut({ amount: "0.00", parts: [] })).toBe(false);
  });
});

describe("referenceOptions", () => {
  const groups = [
    {
      splits: [
        split("payment", "withdrawal", "a1", "shop"),
        split("other card", "withdrawal", "a2", "shop"),
        split("salary", "deposit", "work", "a1"),
      ],
    },
    { splits: [split("to savings", "transfer", "a1", "a3")] },
    { splits: [split("from savings", "transfer", "a3", "a1")] },
    { splits: [split("elsewhere", "transfer", "a2", "a3")] },
    { splits: [split("opening", "opening_balance", "eq", "a1")] },
  ];
  const picked = (moneyOut: boolean) =>
    referenceOptions(groups, "a1", moneyOut).map((o) => [o.id, o.counterpartyId]);

  it("offers only what moves money the same way as the line", () => {
    expect(picked(true)).toEqual([
      ["payment", "shop"],
      ["other card", "shop"],
      ["to savings", "a3"],
    ]);
    expect(picked(false)).toEqual([
      ["salary", "work"],
      ["from savings", "a3"],
    ]);
  });
});
