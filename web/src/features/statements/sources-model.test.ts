import { describe, expect, it } from "vitest";
import { isFiltered, parseSourceSearch, rowDetails, rowTitle } from "./sources-model";

const AMAZON = {
  kind: "amazon_orders",
  external_id: "171-1:B1:1",
  time: null,
  row_kind: "item",
  group_key: "171-1",
  counterparty: null,
  text: "Moka pot",
  status: "Closed",
};
const PAYPAL = {
  kind: "paypal",
  external_id: "8AB",
  time: "21:25:42",
  row_kind: "payment",
  group_key: null,
  counterparty: "Pet shop",
  text: null,
  status: "Completata",
};

describe("parseSourceSearch", () => {
  it("keeps valid filters", () => {
    const search = { q: "moka", kind: "paypal", from: "2024-01-01", to: "2024-12-31", used: false };
    expect(parseSourceSearch({ ...search, page: 3 })).toEqual({ ...search, page: 3 });
  });

  it("drops malformed values and the first page", () => {
    const search = parseSourceSearch({
      q: " ",
      kind: "ebay",
      from: "soon",
      used: "maybe",
      page: 1,
    });
    expect(Object.values(search).every((value) => value === undefined)).toBe(true);
  });

  it("reads a number typed in the URL as text", () => {
    expect(parseSourceSearch({ q: 405 }).q).toBe("405");
  });
});

describe("isFiltered", () => {
  it("counts an unused-only filter, but not the page", () => {
    expect(isFiltered({ used: false })).toBe(true);
    expect(isFiltered({ page: 2 })).toBe(false);
  });
});

describe("row texts", () => {
  it("describes an Amazon item by its order and status", () => {
    expect(rowTitle(AMAZON)).toBe("Moka pot");
    expect(rowDetails(AMAZON)).toEqual(["Amazon", "Order 171-1", "Closed"]);
  });

  it("does not repeat a counterparty used as the title", () => {
    expect(rowTitle(PAYPAL)).toBe("Pet shop");
    expect(rowDetails(PAYPAL)).toEqual([
      "PayPal payment",
      "Transaction 8AB",
      "Completata",
      "21:25:42",
    ]);
  });
});
