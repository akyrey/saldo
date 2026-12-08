// The rule pages inside the whole app, against a fake API.
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { account, apiError, CURRENCIES, fakeApi, list, ME, MEMBERS } from "@/test/fake-api";
import { choose } from "@/test/combobox";
import { answerConfirm } from "@/test/confirm";
import { renderApp } from "@/test/render-app";

afterEach(() => {
  vi.unstubAllGlobals();
});

const GROUP = {
  id: "g1",
  title: "Default",
  description: null,
  sort_order: 0,
  active: true,
  created_at: "",
  updated_at: "",
};

function rule(id: string, title: string, order: number) {
  return {
    id,
    rule_group_id: "g1",
    title,
    description: null,
    trigger_on: "create",
    strict: true,
    stop_processing: false,
    active: true,
    sort_order: order,
    triggers: [{ kind: "description_contains", value: title.toLowerCase(), negate: false }],
    actions: [{ kind: "set_category", value: "c1", stop_processing: false, active: true }],
    created_at: "",
    updated_at: "",
  };
}

function api(extra: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    "GET /api/v1/accounts": list([account("a1", "Checking", "asset")]),
    "GET /api/v1/categories": list([{ id: "c1", name: "Housing", created_at: "", updated_at: "" }]),
    "GET /api/v1/tags": list([]),
    "GET /api/v1/bills": list([]),
    "GET /api/v1/budgets": list([
      {
        id: "b1",
        name: "Groceries",
        active: true,
        sort_order: 0,
        notes: null,
        auto_budget: null,
        created_at: "",
        updated_at: "",
      },
    ]),
    "GET /api/v1/rule-groups": { data: [GROUP] },
    "GET /api/v1/rules": { data: [rule("r1", "Rent", 0), rule("r2", "Fuel", 1)] },
    "GET /api/v1/rules/r1": { data: rule("r1", "Rent", 0) },
    "PUT /api/v1/rules/r1": { data: rule("r1", "Rent", 1) },
    "PUT /api/v1/rules/r2": { data: rule("r2", "Fuel", 0) },
    "POST /api/v1/rules": () =>
      new Response(JSON.stringify({ data: rule("r3", "New", 2) }), {
        status: 201,
        headers: { "Content-Type": "application/json" },
      }),
    "POST /api/v1/rules/r1/test": {
      data: {
        total: 1,
        matches: [
          {
            group_id: "t1",
            split_id: "s1",
            date: "2026-11-02",
            description: "Rent November",
            amount: "800.00",
            currency: "EUR",
          },
        ],
      },
    },
    "PATCH /api/v1/rule-groups/g1": { data: { ...GROUP, active: false } },
    ...extra,
  });
}

describe("rule pages", () => {
  it("lists rules by group and moves one down", async () => {
    const seen = api();
    renderApp("/rules");
    const group = await screen.findByRole("region", { name: "Default" });
    const items = within(group).getAllByRole("listitem");
    expect(items.map((i) => within(i).getByRole("link").textContent)).toEqual(["Rent", "Fuel"]);
    await userEvent.click(
      within(items[0] as HTMLElement).getByRole("button", { name: "Move Rent down" }),
    );
    await waitFor(() => expect(seen.filter((r) => r.method === "PUT")).toHaveLength(2));
    const put = seen.find((r) => new URL(r.url).pathname === "/api/v1/rules/r1");
    expect(((await put?.json()) as { sort_order: number }).sort_order).toBe(1);
  });

  it("keeps an inactive rule in its place, dimmed, and turns a rule off", async () => {
    const seen = api({
      "GET /api/v1/rules": {
        data: [{ ...rule("r1", "Rent", 0), active: false }, rule("r2", "Fuel", 1)],
      },
    });
    renderApp("/rules");
    const group = await screen.findByRole("region", { name: "Default" });
    const items = within(group).getAllByRole("listitem");
    expect(items.map((i) => within(i).getByRole("link").textContent)).toEqual(["Rent", "Fuel"]);
    const rent = within(items[0] as HTMLElement).getByRole("switch", { name: "Rent active" });
    expect(rent).toHaveAttribute("aria-checked", "false");

    await userEvent.click(within(group).getByRole("switch", { name: "Fuel active" }));
    await waitFor(() => expect(seen.some((r) => r.method === "PUT")).toBe(true));
    const put = seen.find((r) => r.method === "PUT");
    expect(new URL(put?.url ?? "http://x").pathname).toBe("/api/v1/rules/r2");
    expect(((await put?.json()) as { active: boolean }).active).toBe(false);
  });

  it("turns a group off from its header", async () => {
    const seen = api();
    renderApp("/rules");
    const group = await screen.findByRole("region", { name: "Default" });
    await userEvent.click(within(group).getByRole("switch", { name: "Default active" }));
    await waitFor(() => expect(seen.some((r) => r.method === "PATCH")).toBe(true));
    const patch = seen.find((r) => r.method === "PATCH");
    expect(await patch?.json()).toEqual({ active: false });
  });

  it("shows an inactive group's rules folded", async () => {
    api({ "GET /api/v1/rule-groups": { data: [{ ...GROUP, active: false }] } });
    renderApp("/rules");
    const group = await screen.findByRole("region", { name: "Default" });
    const details = within(group).getByText("Show 2 rules").closest("details");
    expect(details?.open).toBe(false);
  });

  it("creates a rule from the editor", async () => {
    const seen = api();
    const { router } = renderApp("/rules/new?group=g1");
    await userEvent.type(await screen.findByLabelText("Title"), "Groceries");
    await userEvent.type(screen.getByLabelText("Trigger 1 value"), "supermarket");
    await choose(screen.getByLabelText("Action 1 value"), "Housing");
    await userEvent.click(screen.getByRole("button", { name: "Create rule" }));
    await waitFor(() =>
      expect(
        seen.some((r) => r.method === "POST" && new URL(r.url).pathname === "/api/v1/rules"),
      ).toBe(true),
    );
    const post = seen.find(
      (r) => r.method === "POST" && new URL(r.url).pathname === "/api/v1/rules",
    );
    expect(await post?.json()).toMatchObject({
      rule_group_id: "g1",
      title: "Groceries",
      triggers: [{ kind: "description_contains", value: "supermarket", negate: false }],
      actions: [{ kind: "set_category", value: "c1" }],
    });
    await waitFor(() => expect(router.state.location.pathname).toBe("/rules"));
  });

  it("goes back to the list after saving a rule", async () => {
    const seen = api();
    const { router } = renderApp("/rules/r1");
    await userEvent.click(await screen.findByRole("button", { name: "Save" }));
    await waitFor(() => expect(router.state.location.pathname).toBe("/rules"));
    expect(seen.some((r) => r.method === "PUT")).toBe(true);
  });

  it("deletes a rule after asking, then goes back to the list", async () => {
    const seen = api({ "DELETE /api/v1/rules/r1": () => new Response(null, { status: 204 }) });
    const { router } = renderApp("/rules/r1");
    const deleted = () => seen.some((r) => r.method === "DELETE");

    await userEvent.click(await screen.findByRole("button", { name: "Delete" }));
    await answerConfirm(false);
    expect(deleted()).toBe(false);
    expect(router.state.location.pathname).toBe("/rules/r1");

    await userEvent.click(screen.getByRole("button", { name: "Delete" }));
    await answerConfirm(true);
    await waitFor(() => expect(router.state.location.pathname).toBe("/rules"));
    expect(deleted()).toBe(true);
  });

  it("stays on the rule and says why when deleting fails", async () => {
    api({ "DELETE /api/v1/rules/r1": apiError(500, "internal", "something broke") });
    const { router } = renderApp("/rules/r1");
    await userEvent.click(await screen.findByRole("button", { name: "Delete" }));
    await answerConfirm(true);
    expect(await screen.findByText(/something broke/)).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/rules/r1");
  });

  it("picks a budget by name for a set_budget action", async () => {
    const seen = api();
    renderApp("/rules/new?group=g1");
    await userEvent.type(await screen.findByLabelText("Title"), "Food");
    await userEvent.type(screen.getByLabelText("Trigger 1 value"), "market");
    await choose(screen.getByLabelText("Action 1 kind"), "Set budget", "budget");
    await choose(screen.getByLabelText("Action 1 value"), "Groceries", "groc");
    await userEvent.click(screen.getByRole("button", { name: "Create rule" }));
    await waitFor(() =>
      expect(seen.some((r) => r.method === "POST" && r.url.endsWith("/api/v1/rules"))).toBe(true),
    );
    const post = seen.find((r) => r.method === "POST" && r.url.endsWith("/api/v1/rules"));
    expect(await post?.json()).toMatchObject({ actions: [{ kind: "set_budget", value: "b1" }] });
  });

  it("previews the transactions a saved rule matches", async () => {
    api();
    renderApp("/rules/r1");
    await userEvent.click(await screen.findByRole("button", { name: "Test rule" }));
    expect(await screen.findByText("Rent November")).toBeInTheDocument();
    expect(screen.getByText(/1 matching split/)).toBeInTheDocument();
  });
});
