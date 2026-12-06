// The tags page: searching the list and jumping to a tag's transactions.
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { accountRoutes, CURRENCIES, fakeApi, list, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

afterEach(() => {
  vi.unstubAllGlobals();
});

const T1 = "11111111-1111-4111-8111-111111111111";
const T2 = "22222222-2222-4222-8222-222222222222";
const tag = (id: string, name: string) => ({ id, name, created_at: "", updated_at: "" });

function loggedIn(extra: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    ...accountRoutes([], []),
    "GET /api/v1/tags": list([tag(T1, "Holiday"), tag(T2, "Weekend")]),
    ...extra,
  });
}

describe("tags page", () => {
  it("filters the list by name, ignoring case", async () => {
    loggedIn();
    renderApp("/tags");
    const user = userEvent.setup();

    expect(await screen.findByText("Holiday")).toBeInTheDocument();
    await user.type(screen.getByRole("searchbox", { name: "Search tags" }), "WEEK");

    expect(screen.getByText("Weekend")).toBeInTheDocument();
    expect(screen.queryByText("Holiday")).not.toBeInTheDocument();
  });

  it("says when no tag matches the search", async () => {
    loggedIn();
    renderApp("/tags");
    const user = userEvent.setup();

    await screen.findByText("Holiday");
    await user.type(screen.getByRole("searchbox", { name: "Search tags" }), "zzz");

    expect(screen.getByText("No tags match.")).toBeInTheDocument();
  });

  it("links each tag to its transactions", async () => {
    const seen = loggedIn();
    renderApp("/tags");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("link", { name: "Transactions tagged Holiday" }));

    await waitFor(() =>
      expect(
        seen.some((r) => r.url.includes("/api/v1/transactions") && r.url.includes(`tag_id=${T1}`)),
      ).toBe(true),
    );
  });

  it("asks before deleting a tag and keeps it when the owner cancels", async () => {
    const confirm = vi.fn(() => false);
    vi.stubGlobal("confirm", confirm);
    const seen = loggedIn();
    renderApp("/tags");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("button", { name: "Delete Holiday" }));

    expect(confirm).toHaveBeenCalledWith(
      "Delete the tag Holiday? It is removed from every transaction that has it.",
    );
    expect(seen.some((r) => r.method === "DELETE")).toBe(false);
  });

  it("deletes the tag once the owner confirms", async () => {
    vi.stubGlobal("confirm", () => true);
    const seen = loggedIn({
      [`DELETE /api/v1/tags/${T1}`]: () => new Response(null, { status: 204 }),
    });
    renderApp("/tags");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("button", { name: "Delete Holiday" }));

    await waitFor(() =>
      expect(seen.some((r) => r.method === "DELETE" && r.url.endsWith(`/tags/${T1}`))).toBe(true),
    );
  });
});
