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
import { choose } from "@/test/combobox";
import { renderApp } from "@/test/render-app";

afterEach(() => vi.unstubAllGlobals());

const group = (id: string) => ({
  id,
  title: null,
  created_at: "",
  updated_at: "",
  splits: [{ ...split(`s-${id}`, "a1", "a2", "10.00"), description: `shop ${id}` }],
});

const CATEGORY = {
  id: "c1",
  name: "Groceries",
  notes: null,
  color: null,
  created_at: "",
  updated_at: "",
};

function api() {
  const bodies: unknown[] = [];
  const seen = fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    ...accountRoutes([account("a1", "Checking", "asset"), account("a2", "Shop", "expense")], []),
    "GET /api/v1/categories": list([CATEGORY]),
    "GET /api/v1/tags": list([]),
    "GET /api/v1/budgets": list([]),
    "GET /api/v1/bills": list([]),
    "GET /api/v1/saved-views": { data: [] },
    "GET /api/v1/transactions": list([group("g1"), group("g2"), group("g3")]),
    "POST /api/v1/transactions/bulk-update": async (request: Request) => {
      bodies.push(await request.json());
      return { data: { updated: [group("g1")], unchanged: 1 } };
    },
    "POST /api/v1/transactions/bulk-delete": async (request: Request) => {
      bodies.push(await request.json());
      return { data: { deleted: 3 } };
    },
  });
  return { bodies, seen };
}

describe("bulk edit on the transaction list", () => {
  it("sets a category on the selected transactions", async () => {
    const { bodies } = api();
    renderApp("/transactions");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("button", { name: "Select" }));
    await user.click(screen.getByRole("checkbox", { name: "Select shop g1" }));
    await user.click(screen.getByRole("checkbox", { name: "Select shop g3" }));
    expect(screen.getByText("2 selected")).toBeInTheDocument();
    await choose(screen.getByLabelText("Set category"), "Groceries", "groc");
    expect(screen.getByLabelText("Set category")).toHaveValue("");

    await waitFor(() => expect(bodies).toEqual([{ group_ids: ["g1", "g3"], category_id: "c1" }]));
    expect(
      await screen.findByText("Updated 1 transaction; 1 already matched."),
    ).toBeInTheDocument();
    expect(screen.getByText("0 selected")).toBeInTheDocument();
  });

  it("selects the page and deletes after confirming", async () => {
    const { bodies } = api();
    const confirm = vi.fn(() => true);
    vi.stubGlobal("confirm", confirm);
    renderApp("/transactions");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("button", { name: "Select" }));
    await user.click(screen.getByRole("button", { name: "Select page" }));
    expect(screen.getByText("3 selected")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete" }));

    expect(confirm).toHaveBeenCalledWith("Delete 3 transactions? This cannot be undone.");
    await waitFor(() => expect(bodies).toEqual([{ group_ids: ["g1", "g2", "g3"] }]));
    expect(await screen.findByText("Deleted 3 transactions.")).toBeInTheDocument();
  });

  it("shows no checkboxes until select mode is on", async () => {
    api();
    renderApp("/transactions");
    await screen.findByText("shop g1");
    expect(screen.queryByRole("checkbox")).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Bulk edit" })).not.toBeInTheDocument();
  });
});
