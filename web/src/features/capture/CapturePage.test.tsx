import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { account, CURRENCIES, fakeApi, json, list, ME, MEMBERS } from "@/test/fake-api";
import { choose } from "@/test/combobox";
import { renderApp } from "@/test/render-app";

afterEach(() => vi.unstubAllGlobals());

const PROPOSAL = {
  kind: "withdrawal",
  date: "2026-12-04",
  amount: "4.50",
  currency: "EUR",
  account: { id: "a1", name: "Satispay" },
  payee: { id: null, name: "caffè" },
  category: null,
  budget: null,
  tags: [],
  description: "caffè",
};

const AMAZON = {
  ...PROPOSAL,
  amount: "12.00",
  payee: { id: "x2", name: "Amazon" },
  budget: { id: "b1", name: "Groceries" },
  tags: [{ id: "t1", name: "online" }],
  description: "Spesa Amazon",
};

function api(preview: (body: { text?: string }) => Response | object) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    "GET /api/v1/attention": { data: { total: 0 } },
    "GET /api/v1/accounts": list([
      account("a1", "Satispay", "asset"),
      account("x1", "Bar", "expense"),
    ]),
    "GET /api/v1/categories": list([]),
    "GET /api/v1/budgets": list([
      { id: "b1", name: "Groceries", active: true },
      { id: "b2", name: "Books", active: true },
    ]),
    "GET /api/v1/tags": list([
      { id: "t1", name: "online" },
      { id: "t2", name: "reading" },
    ]),
    "POST /api/v1/quick-capture/preview": async (request: Request) =>
      preview((await request.json()) as { text?: string }),
    "POST /api/v1/quick-capture": json(201, { data: { id: "g1", splits: [] } }),
  });
}

describe("CapturePage", () => {
  it("previews the line and saves it", async () => {
    const seen = api(() => ({ data: PROPOSAL }));
    renderApp("/capture");
    const user = userEvent.setup();
    await user.type(
      await screen.findByLabelText("Amount, payee and account"),
      "4.50 caffè satispay",
    );

    const proposal = await screen.findByTestId("capture-proposal");
    expect(proposal).toHaveTextContent("4.50 EUR · 2026-12-04");
    expect(proposal).toHaveTextContent("caffè(new)");
    expect(screen.getByLabelText("Account")).toHaveAttribute(
      "placeholder",
      "As proposed (Satispay)",
    );
    expect(screen.getByLabelText("Category")).toHaveAttribute("placeholder", "As proposed (none)");

    await user.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Saved: 4.50 EUR to caffè.");
    const saved = seen.find((r) => new URL(r.url).pathname === "/api/v1/quick-capture");
    expect(await saved?.json()).toEqual({ text: "4.50 caffè satispay" });
    expect(screen.getByLabelText("Amount, payee and account")).toHaveValue("");
  });

  it("shows why a line cannot be read and keeps Save off", async () => {
    api(() =>
      json(422, {
        error: {
          code: "validation_failed",
          message: "invalid",
          details: [{ field: "account", message: "name the account" }],
        },
      }),
    );
    renderApp("/capture");
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Amount, payee and account"), "4 posto");
    expect(await screen.findByTestId("capture-text-error")).toHaveTextContent("name the account");
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
  });

  it("searches accounts to override the proposal", async () => {
    const seen = api(() => ({ data: PROPOSAL }));
    renderApp("/capture");
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Amount, payee and account"), "4.50 caffè");
    await screen.findByTestId("capture-proposal");
    await choose(screen.getByLabelText("Account"), "Satispay (EUR)", "satis");
    await user.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByRole("status");
    const saved = seen.find((r) => new URL(r.url).pathname === "/api/v1/quick-capture");
    expect(await saved?.json()).toEqual({ text: "4.50 caffè", account_id: "a1" });
  });

  it("shows the proposed budget and tags and saves them as proposed", async () => {
    const seen = api(() => ({ data: AMAZON }));
    renderApp("/capture");
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Amount, payee and account"), "12 spesa amazon");
    const proposal = await screen.findByTestId("capture-proposal");
    expect(proposal).toHaveTextContent("BudgetGroceries");
    expect(proposal).toHaveTextContent("Tagsonline");
    expect(screen.getByLabelText("Budget")).toHaveAttribute(
      "placeholder",
      "As proposed (Groceries)",
    );
    expect(await screen.findByRole("button", { name: "Remove tag online" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByRole("status");
    const saved = seen.find((r) => new URL(r.url).pathname === "/api/v1/quick-capture");
    expect(await saved?.json()).toEqual({ text: "12 spesa amazon" });
  });

  it("overrides the budget and removes a proposed tag", async () => {
    const seen = api(() => ({ data: AMAZON }));
    renderApp("/capture");
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Amount, payee and account"), "12 spesa amazon");
    await screen.findByTestId("capture-proposal");
    await choose(screen.getByLabelText("Budget"), "Books", "boo");
    await user.click(await screen.findByRole("button", { name: "Remove tag online" }));
    await user.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByRole("status");
    const saved = seen.find((r) => new URL(r.url).pathname === "/api/v1/quick-capture");
    expect(await saved?.json()).toEqual({ text: "12 spesa amazon", budget_id: "b2", tag_ids: [] });
  });

  it("offers quick add in the header", async () => {
    api(() => ({ data: PROPOSAL }));
    renderApp("/capture");
    await waitFor(() =>
      expect(screen.getByRole("link", { name: "Quick add" })).toHaveAttribute("href", "/capture"),
    );
  });
});
