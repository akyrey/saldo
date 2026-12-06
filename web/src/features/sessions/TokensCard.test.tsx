// The access tokens card on the sessions page, against a fake API.
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { answerConfirm } from "@/test/confirm";
import { CURRENCIES, fakeApi, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

afterEach(() => vi.unstubAllGlobals());

const OLD = {
  id: "t1",
  name: "importer",
  created_at: "2026-11-01T09:00:00.000Z",
  last_used_at: null,
  expires_at: null,
};

function api() {
  const tokens = [OLD];
  const seen = fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    "GET /api/v1/auth/sessions": { data: [] },
    "GET /api/v1/auth/tokens": () => ({ data: [...tokens] }),
    "POST /api/v1/auth/tokens": async (request: Request) => {
      const { name } = (await request.json()) as { name: string };
      const info = { ...OLD, id: "t2", name };
      tokens.push(info);
      return { data: { info, token: "secret-token-value" } };
    },
    "DELETE /api/v1/auth/tokens/t1": () => {
      tokens.splice(0, 1);
      return new Response(null, { status: 204 });
    },
  });
  return seen;
}

describe("TokensCard", () => {
  it("creates a token, shows it once and lists it", async () => {
    api();
    renderApp("/settings/sessions");
    const user = userEvent.setup();

    await user.type(await screen.findByLabelText("Token name"), "claude");
    await user.click(screen.getByRole("button", { name: "Create token" }));

    expect(await screen.findByTestId("new-token")).toHaveTextContent("secret-token-value");
    await waitFor(() => expect(screen.getAllByTestId("token")).toHaveLength(2));
    expect(screen.getByLabelText("Token name")).toHaveValue("");
  });

  it("revokes a token after confirming", async () => {
    const seen = api();
    renderApp("/settings/sessions");
    const user = userEvent.setup();

    await user.click(await screen.findByRole("button", { name: "Revoke" }));
    await answerConfirm(true);

    await waitFor(() => expect(screen.queryAllByTestId("token")).toHaveLength(0));
    expect(seen.some((r) => r.method === "DELETE")).toBe(true);
  });
});
