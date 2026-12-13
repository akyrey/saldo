// The transactions of a limit on the budget page, against a fake API.
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  account,
  accountRoutes,
  CURRENCIES,
  fakeApi,
  list,
  ME,
  MEMBERS,
  split,
} from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

afterEach(() => {
  vi.unstubAllGlobals();
});

const BUDGET = {
  id: "b1",
  name: "Groceries",
  active: true,
  sort_order: 0,
  notes: null,
  auto_budget: null,
  carry: "none",
  created_at: "",
  updated_at: "t1",
};

function limit(id: string, start: string, end: string) {
  return {
    id,
    budget_id: "b1",
    start_date: start,
    end_date: end,
    amount: "300.00",
    currency: "EUR",
    carried: "0.00",
    spent: "10.00",
    available: "290.00",
    not_counted: 0,
    notes: null,
    created_at: "",
    updated_at: "",
  };
}

// Newest first, as the server lists them. Far in the past and future, so
// neither covers the day the tests run unless a test adds one that does.
const FUTURE = limit("l-future", "2999-01-01", "2999-01-31");
const PAST = limit("l-past", "2000-01-01", "2000-01-31");

const GROUP = {
  id: "g1",
  title: null,
  created_at: "",
  updated_at: "",
  splits: [{ ...split("s1", "a1", "a2", "10.00"), budget_id: "b1", description: "Bread" }],
};

function api(limits: unknown[], groups: unknown[] = [GROUP]) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    ...accountRoutes([account("a1", "Checking", "asset"), account("a2", "Bakery", "expense")], []),
    "GET /api/v1/categories": list([]),
    "GET /api/v1/budgets/b1": { data: BUDGET },
    "GET /api/v1/budgets/b1/limits": list(limits),
    "GET /api/v1/transactions": { data: groups, meta: { page: 1, per_page: 50, has_more: false } },
  });
}

function transactionRequests(seen: Request[]): URLSearchParams[] {
  return seen
    .filter((r) => new URL(r.url).pathname === "/api/v1/transactions")
    .map((r) => new URL(r.url).searchParams);
}

describe("budget page transactions", () => {
  it("lists the newest limit's transactions when no limit covers today", async () => {
    const seen = api([FUTURE, PAST]);
    renderApp("/budgets/b1");

    expect(await screen.findByText("Bread")).toBeInTheDocument();
    const params = transactionRequests(seen).at(-1);
    expect(params?.get("budget_id")).toBe("b1");
    expect(params?.get("from")).toBe("2999-01-01");
    expect(params?.get("to")).toBe("2999-01-31");
  });

  it("lists the limit covering today first", async () => {
    const current = limit("l-now", "2001-01-01", "2998-12-31");
    const seen = api([FUTURE, current, PAST]);
    renderApp("/budgets/b1");

    await screen.findByText("Bread");
    expect(transactionRequests(seen).at(-1)?.get("from")).toBe("2001-01-01");
  });

  it("switches to another limit and links to the full list", async () => {
    const seen = api([FUTURE, PAST]);
    const { router } = renderApp("/budgets/b1");
    await screen.findByText("Bread");

    await userEvent.selectOptions(screen.getByLabelText("Limit period"), "l-past");

    await waitFor(() => expect(transactionRequests(seen).at(-1)?.get("from")).toBe("2000-01-01"));
    expect(router.state.location.search).toMatchObject({ limit: "l-past" });
    const href = screen.getByRole("link", { name: "Open in Transactions" }).getAttribute("href");
    expect(href).toContain("budget_id=b1");
    expect(href).toContain("from=2000-01-01");
    expect(href).toContain("to=2000-01-31");
  });

  it("says so when the limit has no transactions", async () => {
    api([FUTURE], []);
    renderApp("/budgets/b1");

    expect(await screen.findByText("No transactions match.")).toBeInTheDocument();
  });

  it("asks for no transactions while the budget has no limits", async () => {
    const seen = api([]);
    renderApp("/budgets/b1");

    await screen.findByText("No limits yet.");
    expect(transactionRequests(seen)).toHaveLength(0);
    expect(screen.queryByRole("heading", { name: "Transactions" })).not.toBeInTheDocument();
  });
});
