import { describe, expect, it } from "vitest";
import { account } from "@/test/fake-api";
import { faceValuesText, parseFaceValues, restAccounts, valuesLabel } from "./voucher-model";

describe("parseFaceValues", () => {
  it("splits on spaces and semicolons and reads decimal commas", () => {
    expect(parseFaceValues(" 8  10 ")).toEqual(["8", "10"]);
    expect(parseFaceValues("8,50; 10")).toEqual(["8.50", "10"]);
    expect(parseFaceValues("")).toEqual([]);
  });

  it("round-trips through the form text", () => {
    expect(parseFaceValues(faceValuesText(["8.00", "10.00"]))).toEqual(["8.00", "10.00"]);
  });
});

describe("restAccounts", () => {
  it("offers active asset accounts other than the vouchers", () => {
    const vouchers = account("v", "Vouchers", "asset");
    const satispay = account("s", "Satispay", "asset");
    const archived = account("x", "Old", "asset", { active: false });
    const shop = account("e", "Shop", "expense");
    expect(restAccounts([vouchers, satispay, archived, shop], vouchers)).toEqual([satispay]);
  });
});

describe("valuesLabel", () => {
  it("lists the values with their currency", () => {
    expect(valuesLabel(["10.00"], "EUR")).toBe("10.00 EUR");
    expect(valuesLabel(["5.29", "8.00", "10.00"], "EUR")).toBe("5.29, 8.00 or 10.00 EUR");
  });
});
