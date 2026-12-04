import { screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CURRENCIES, fakeApi, json, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

vi.mock("@/lib/leave", () => ({ leaveTo: vi.fn() }));
const { leaveTo } = await import("@/lib/leave");

afterEach(() => {
  vi.unstubAllGlobals();
  vi.mocked(leaveTo).mockReset();
});

const QUERY =
  "?response_type=code&client_id=c1&redirect_uri=https%3A%2F%2Fclaude.ai%2Fcb" +
  "&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256&state=007";

function api(describe: unknown) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    "GET /api/v1/attention": { data: { total: 0 } },
    "GET /api/v1/oauth/authorize": describe,
    "POST /api/v1/oauth/authorize": async (request: Request) => {
      const body = (await request.json()) as { approve: boolean; state: string };
      const answer = body.approve ? "code=abc" : "error=access_denied";
      return { data: { redirect_to: `https://claude.ai/cb?${answer}&state=${body.state}` } };
    },
  });
}

describe("AuthorizePage", () => {
  it("asks, then sends the browser back with the answer", async () => {
    const seen = api({ data: { client_name: "Claude", redirect_host: "claude.ai", scope: "mcp" } });
    renderApp(`/oauth/authorize${QUERY}`);
    const user = userEvent.setup();

    expect(await screen.findByText("Connect Claude (claude.ai) to Saldo?")).toBeInTheDocument();
    expect(screen.getByTestId("oauth-consent")).toHaveTextContent("you go back to claude.ai");
    await user.click(screen.getByRole("button", { name: "Allow" }));

    await vi.waitFor(() =>
      expect(leaveTo).toHaveBeenCalledWith("https://claude.ai/cb?code=abc&state=007"),
    );
    const asked = seen.find((r) => r.method === "GET" && r.url.includes("/oauth/authorize"));
    expect(new URL(asked?.url ?? "").searchParams.get("state")).toBe("007");
  });

  it("denies", async () => {
    api({ data: { client_name: "Claude", redirect_host: "claude.ai", scope: "mcp" } });
    renderApp(`/oauth/authorize${QUERY}`);
    const user = userEvent.setup();
    await user.click(await screen.findByRole("button", { name: "Deny" }));
    await vi.waitFor(() =>
      expect(leaveTo).toHaveBeenCalledWith("https://claude.ai/cb?error=access_denied&state=007"),
    );
  });

  it("shows a bad request instead of redirecting", async () => {
    api(
      json(422, {
        error: {
          code: "validation_failed",
          message: "invalid",
          details: [{ field: "invalid_redirect_uri", message: "not one the client registered" }],
        },
      }),
    );
    renderApp(`/oauth/authorize${QUERY}`);
    expect(await screen.findByText("This connection request cannot be used")).toBeInTheDocument();
    expect(screen.getByText("not one the client registered")).toBeInTheDocument();
    expect(leaveTo).not.toHaveBeenCalled();
  });
});
