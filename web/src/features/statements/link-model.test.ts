import { describe, expect, it } from "vitest";
import { linkableSplits, linkedElsewhere, linkSearch } from "./link-model";

const LINE = { booked_date: "2025-11-24", amount: "-17.90" };

function split(id: string, date: string, from: string, to: string, amount = "17.90") {
  return {
    id,
    date,
    description: `Split ${id}`,
    amount,
    source_account_id: from,
    destination_account_id: to,
  };
}

describe("linkSearch", () => {
  it("looks for the same amount around the line's date", () => {
    expect(linkSearch(LINE, "a1", "EUR", "")).toEqual({
      account_id: "a1",
      from: "2025-10-25",
      to: "2025-12-24",
      currency: "EUR",
      amount_min: "17.90",
      amount_max: "17.90",
      per_page: 50,
    });
  });

  it("searches by text at any amount once text is typed", () => {
    const search = linkSearch(LINE, "a1", "EUR", "  glovo ");
    expect(search.q).toBe("glovo");
    expect(search.amount_min).toBeUndefined();
    expect(search.amount_max).toBeUndefined();
  });
});

describe("linkableSplits", () => {
  it("signs splits for the account, drops others and sorts by closeness", () => {
    const groups = [
      {
        splits: [split("far", "2025-11-01", "a1", "x1"), split("other", "2025-11-24", "b1", "x1")],
      },
      { splits: [split("near", "2025-11-20", "a1", "x1"), split("in", "2025-11-26", "x2", "a1")] },
    ];
    expect(linkableSplits(groups, "a1", "2025-11-24", new Set())).toEqual([
      { id: "in", date: "2025-11-26", description: "Split in", amount: "17.90" },
      { id: "near", date: "2025-11-20", description: "Split near", amount: "-17.90" },
      { id: "far", date: "2025-11-01", description: "Split far", amount: "-17.90" },
    ]);
  });

  it("leaves out splits another line already links to", () => {
    const groups = [{ splits: [split("s1", "2025-11-20", "a1", "x1")] }];
    expect(linkableSplits(groups, "a1", "2025-11-24", new Set(["s1"]))).toEqual([]);
  });
});

describe("linkedElsewhere", () => {
  it("collects other lines' linked splits", () => {
    const lines = [
      { position: 0, action: "link", split_id: "s1" },
      { position: 1, action: "link", split_id: "s2" },
      { position: 2, action: "create", split_id: "s3" },
      { position: 3, action: "link", split_id: null },
    ];
    expect(linkedElsewhere(lines, 1)).toEqual(new Set(["s1"]));
  });
});
