import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { answerConfirm } from "@/test/confirm";
import { CURRENCIES, fakeApi, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

afterEach(() => vi.unstubAllGlobals());

const GRANT = {
  id: "g1",
  client_name: "Claude",
  scope: "mcp",
  created_at: "2026-12-01T09:00:00.000Z",
  last_used_at: null,
};

describe("ConnectedAppsCard", () => {
  it("lists connected apps and disconnects one", async () => {
    const grants = [GRANT];
    const seen = fakeApi({
      "GET /api/v1/auth/me": ME,
      "GET /api/v1/household/members": MEMBERS,
      "GET /api/v1/currencies": CURRENCIES,
      "GET /api/v1/auth/sessions": { data: [] },
      "GET /api/v1/auth/tokens": { data: [] },
      "GET /api/v1/oauth/grants": () => ({ data: [...grants] }),
      "DELETE /api/v1/oauth/grants/g1": () => {
        grants.splice(0, 1);
        return new Response(null, { status: 204 });
      },
    });
    renderApp("/settings/sessions");
    const user = userEvent.setup();

    expect(await screen.findByTestId("grant")).toHaveTextContent("Claude");
    await user.click(screen.getByRole("button", { name: "Disconnect" }));
    await answerConfirm(true);

    expect(await screen.findByText("No apps connected.")).toBeInTheDocument();
    await waitFor(() =>
      expect(seen.some((r) => r.method === "DELETE" && r.url.endsWith("/oauth/grants/g1"))).toBe(
        true,
      ),
    );
  });
});
