import { screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CURRENCIES, fakeApi, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";
import { badgeText } from "./queries";

afterEach(() => vi.unstubAllGlobals());

const ATTENTION = {
  total: 5,
  uncategorised: { count: 2, from: "2026-08-15", to: "2026-11-13" },
  overdue_bills: [
    {
      bill_id: "b1",
      name: "Rent",
      period_id: "p1",
      due_date: "2026-11-01",
      amount_min: "800.00",
      amount_max: "800.00",
      currency: "EUR",
    },
  ],
  bills_due_this_month: [
    {
      bill_id: "b2",
      name: "Internet",
      period_id: "p2",
      due_date: "2026-11-20",
      amount_min: "25.00",
      amount_max: "30.00",
      currency: "EUR",
    },
  ],
  statement_drafts: [
    {
      id: "i1",
      account_id: "a1",
      account_name: "Checking",
      filename: "november.xlsx",
      created_at: "2026-11-10T09:00:00.000Z",
      line_count: 31,
    },
  ],
  stale_reconciliations: [
    {
      account_id: "a2",
      account_name: "Card",
      last_statement_date: "2026-07-01",
      days_since: 135,
    },
  ],
};

function api(attention: unknown) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    "GET /api/v1/attention": { data: attention },
  });
}

describe("AttentionPage", () => {
  it("lists each section with links to where it is fixed", async () => {
    api(ATTENTION);
    renderApp("/attention");

    const review = await screen.findByRole("link", { name: "Review them" });
    expect(review.getAttribute("href")).toContain("category_id=none");
    expect(review.getAttribute("href")).toContain("from=2026-08-15");
    expect(screen.getByRole("link", { name: "Rent" })).toHaveAttribute("href", "/bills/b1");
    expect(screen.getByRole("link", { name: "Internet" })).toHaveAttribute("href", "/bills/b2");
    expect(screen.getByText("due 2026-11-20 · 25.00–30.00 EUR")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Checking: november.xlsx" })).toHaveAttribute(
      "href",
      "/statement-imports/i1",
    );
    expect(screen.getByRole("link", { name: "Card" })).toHaveAttribute(
      "href",
      "/accounts/a2/reconcile",
    );
    expect(screen.getByText(/135 days ago/)).toBeInTheDocument();
    const badge = await screen.findByTestId("attention-badge");
    expect(within(badge.parentElement as HTMLElement).getByText("5")).toBeInTheDocument();
  });

  it("says when nothing needs a decision", async () => {
    api({
      total: 0,
      uncategorised: { count: 0, from: "2026-08-15", to: "2026-11-13" },
      overdue_bills: [],
      bills_due_this_month: [],
      statement_drafts: [],
      stale_reconciliations: [],
    });
    renderApp("/attention");
    expect(await screen.findByText(/All caught up/)).toBeInTheDocument();
    expect(screen.queryByTestId("attention-badge")).not.toBeInTheDocument();
  });
});

describe("badgeText", () => {
  it("hides zero and caps large counts", () => {
    expect(badgeText(0)).toBeNull();
    expect(badgeText(7)).toBe("7");
    expect(badgeText(120)).toBe("99+");
  });
});
