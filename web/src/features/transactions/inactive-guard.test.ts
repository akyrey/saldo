import { describe, expect, it } from "vitest";
import type { Account } from "@/features/accounts/queries";
import { emptySplit, type EditorState } from "./editor-model";
import { inactiveAccountNames, inactiveConfirmText, onlyInactiveAccounts } from "./inactive-guard";

const account = (id: string, name: string, active: boolean) =>
  ({ id, name, active, type: "asset", currency: "EUR" }) as Account;

const accounts = [
  account("old", "Old bank", false),
  account("gone", "Closed card", false),
  account("food", "Food", true),
];

function state(...pairs: [string, string][]): EditorState {
  return {
    title: "",
    splits: pairs.map(([source_id, destination_id]) => ({
      ...emptySplit("2026-11-01"),
      source_id,
      destination_id,
    })),
  };
}

describe("onlyInactiveAccounts", () => {
  it("is true when every detail is an archived account", () => {
    const details = [
      { field: "splits[0]", code: "account_inactive", message: "inactive" },
      { field: "splits[1]", code: "account_inactive", message: "inactive" },
    ];
    expect(onlyInactiveAccounts(details)).toBe(true);
  });

  it("is false when another rule is broken too, or nothing was reported", () => {
    const details = [
      { field: "splits[0]", code: "account_inactive", message: "inactive" },
      { field: "splits[0].amount", code: "amount_not_positive", message: "zero" },
    ];
    expect(onlyInactiveAccounts(details)).toBe(false);
    expect(onlyInactiveAccounts([])).toBe(false);
  });
});

describe("inactiveAccountNames", () => {
  it("lists each archived account once, in split order", () => {
    const names = inactiveAccountNames(
      state(["old", "food"], ["gone", "food"], ["old", "food"]),
      accounts,
    );
    expect(names).toEqual(["Old bank", "Closed card"]);
  });

  it("ignores active and unknown accounts", () => {
    expect(inactiveAccountNames(state(["food", "missing"]), accounts)).toEqual([]);
  });
});

describe("inactiveConfirmText", () => {
  it("names the accounts", () => {
    expect(inactiveConfirmText(["Old bank"])).toBe(
      "This transaction uses an archived account: Old bank. Save anyway?",
    );
    expect(inactiveConfirmText(["Old bank", "Closed card"])).toBe(
      "This transaction uses archived accounts: Old bank, Closed card. Save anyway?",
    );
  });

  it("still asks when the names are unknown", () => {
    expect(inactiveConfirmText([])).toBe("This transaction uses archived accounts. Save anyway?");
  });
});
