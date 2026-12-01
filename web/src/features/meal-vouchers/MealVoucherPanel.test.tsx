// The meal voucher panel on an account page, against a fake API.
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { account, CURRENCIES, fakeApi, list, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

afterEach(() => {
  vi.unstubAllGlobals();
});

const VOUCHERS = account("v1", "Meal vouchers", "asset", { currency: "TKT" });
const SATISPAY = account("s1", "Satispay", "asset");
const PLAN = {
  account_id: "v1",
  remainder_account_id: "s1",
  currency: "EUR",
  face_values: ["8.00", "10.00"],
  max_per_payment: 8,
  counts_vouchers: true,
  created_at: "",
  updated_at: "",
};

function api(extra: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    "GET /api/v1/accounts/v1": { data: VOUCHERS },
    "GET /api/v1/accounts/v1/balance": { data: { balance: "20", currency: "TKT" } },
    "GET /api/v1/accounts": list([VOUCHERS, SATISPAY]),
    "GET /api/v1/categories": list([]),
    "GET /api/v1/transactions": list([]),
    "GET /api/v1/accounts/v1/reconciliations": list([]),
    ...extra,
  });
}

describe("meal voucher panel", () => {
  it("describes how payments are split", async () => {
    api({ "GET /api/v1/accounts/v1/meal-vouchers": { data: PLAN } });
    renderApp("/accounts/v1");
    const summary = await screen.findByTestId("voucher-summary");
    await waitFor(() =>
      expect(summary).toHaveTextContent(
        "vouchers of 8.00 or 10.00 EUR cover as much as they can (at most 8 per payment, never more than the account holds), and Satispay pays the rest",
      ),
    );
    expect(screen.getByText(/as the foreign amount/)).toBeInTheDocument();
  });

  it("sets up a plan", async () => {
    const seen = api({
      "PUT /api/v1/accounts/v1/meal-vouchers": { data: PLAN },
    });
    renderApp("/accounts/v1");
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Set up meal vouchers" }));
    await user.type(screen.getByLabelText("Voucher values"), "8 10");
    await user.selectOptions(screen.getByLabelText("Rest paid from"), "s1");
    await user.type(screen.getByLabelText("Most vouchers per payment"), "8");
    await user.click(screen.getByRole("button", { name: "Set up meal vouchers" }));
    await waitFor(() => expect(seen.some((r) => r.method === "PUT")).toBe(true));
    const put = seen.find((r) => r.method === "PUT");
    expect(await put?.json()).toEqual({
      face_values: ["8", "10"],
      remainder_account_id: "s1",
      max_per_payment: 8,
    });
  });
});
