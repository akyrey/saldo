import { describe, expect, it } from "vitest";
import { filterByName } from "./named-items";

const items = [
  { id: "1", name: "Holiday" },
  { id: "2", name: "Weekend" },
];

describe("filterByName", () => {
  it("returns every item when the search is blank", () => {
    expect(filterByName(items, "  ")).toEqual(items);
  });

  it("matches part of the name, ignoring case and surrounding spaces", () => {
    expect(filterByName(items, " EEK ")).toEqual([items[1]]);
  });

  it("returns nothing when no name matches", () => {
    expect(filterByName(items, "zzz")).toEqual([]);
  });
});
