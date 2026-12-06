// The categories page: "Merge into…" and deleting.
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { accountRoutes, CURRENCIES, fakeApi, list, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

afterEach(() => {
  vi.unstubAllGlobals();
});

const category = (id: string, name: string) => ({
  id,
  name,
  notes: null,
  color: null,
  created_at: "",
  updated_at: "",
});

describe("merge into", () => {
  it("folds one category into another", async () => {
    let categories = [category("c1", "Supermarket"), category("c2", "Groceries")];
    const seen = fakeApi({
      "GET /api/v1/auth/me": ME,
      "GET /api/v1/household/members": MEMBERS,
      "GET /api/v1/currencies": CURRENCIES,
      ...accountRoutes([], []),
      "GET /api/v1/categories": () => list(categories),
      "POST /api/v1/categories/merge": () => {
        categories = [category("c2", "Groceries")];
        return { data: { category: category("c2", "Groceries"), splits_moved: 4 } };
      },
    });
    renderApp("/categories");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("button", { name: "Merge Supermarket into…" }));
    await user.selectOptions(screen.getByLabelText("Merge Supermarket into"), "Groceries");
    await user.click(screen.getByRole("button", { name: "Merge" }));

    await waitFor(() => expect(seen.some((r) => r.method === "POST")).toBe(true));
    const body: unknown = await seen.find((r) => r.method === "POST")?.json();
    expect(body).toEqual({ into: "c2", sources: ["c1"] });
    await waitFor(() => expect(screen.queryByText("Supermarket")).not.toBeInTheDocument());
  });
});

describe("delete", () => {
  it("asks first, then deletes the category once confirmed", async () => {
    const confirm = vi.fn(() => true);
    vi.stubGlobal("confirm", confirm);
    const seen = fakeApi({
      "GET /api/v1/auth/me": ME,
      "GET /api/v1/household/members": MEMBERS,
      "GET /api/v1/currencies": CURRENCIES,
      ...accountRoutes([], []),
      "GET /api/v1/categories": list([category("c1", "Groceries")]),
      "DELETE /api/v1/categories/c1": () => new Response(null, { status: 204 }),
    });
    renderApp("/categories");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("button", { name: "Delete Groceries" }));

    expect(confirm).toHaveBeenCalledWith(
      "Delete the category Groceries? Its transactions are left without a category.",
    );
    await waitFor(() => expect(seen.some((r) => r.method === "DELETE")).toBe(true));
  });
});

describe("transactions link", () => {
  it("opens the transactions filtered by the category", async () => {
    const id = "33333333-3333-4333-8333-333333333333";
    const seen = fakeApi({
      "GET /api/v1/auth/me": ME,
      "GET /api/v1/household/members": MEMBERS,
      "GET /api/v1/currencies": CURRENCIES,
      ...accountRoutes([], []),
      "GET /api/v1/categories": list([category(id, "Groceries")]),
    });
    renderApp("/categories");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("link", { name: "Transactions in Groceries" }));

    await waitFor(() =>
      expect(
        seen.some(
          (r) => r.url.includes("/api/v1/transactions") && r.url.includes(`category_id=${id}`),
        ),
      ).toBe(true),
    );
  });
});
