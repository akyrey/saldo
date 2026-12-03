import { describe, expect, it } from "vitest";
import { bulkRequest, bulkSummary, CLEAR, toggled, toggledPage } from "./bulk-model";

describe("selection", () => {
  it("toggles one id without changing the original set", () => {
    const before = new Set(["a"]);
    expect([...toggled(before, "b")]).toEqual(["a", "b"]);
    expect([...toggled(before, "a")]).toEqual([]);
    expect([...before]).toEqual(["a"]);
  });

  it("selects the whole page, or clears it when all were selected", () => {
    const some = toggledPage(new Set(["x", "a"]), ["a", "b"]);
    expect([...some].sort()).toEqual(["a", "b", "x"]);
    expect([...toggledPage(some, ["a", "b"])]).toEqual(["x"]);
    expect([...toggledPage(new Set(), [])]).toEqual([]);
  });
});

describe("bulkRequest", () => {
  const ids = ["g1", "g2"];

  it("sets or clears a category and a budget", () => {
    expect(bulkRequest(ids, { kind: "category", value: "c1" })).toEqual({
      group_ids: ids,
      category_id: "c1",
    });
    expect(bulkRequest(ids, { kind: "category", value: CLEAR })).toEqual({
      group_ids: ids,
      category_id: null,
    });
    expect(bulkRequest(ids, { kind: "budget", value: CLEAR })).toEqual({
      group_ids: ids,
      budget_id: null,
    });
  });

  it("adds or removes one tag", () => {
    expect(bulkRequest(ids, { kind: "add_tag", tagId: "t" })).toEqual({
      group_ids: ids,
      add_tag_ids: ["t"],
    });
    expect(bulkRequest(ids, { kind: "remove_tag", tagId: "t" })).toEqual({
      group_ids: ids,
      remove_tag_ids: ["t"],
    });
  });
});

describe("bulkSummary", () => {
  it("counts changed and untouched groups", () => {
    expect(bulkSummary({ updated: [], unchanged: 0 })).toBe("Updated 0 transactions.");
    const one = { updated: [{}] as never[], unchanged: 2 };
    expect(bulkSummary(one)).toBe("Updated 1 transaction; 2 already matched.");
  });
});
