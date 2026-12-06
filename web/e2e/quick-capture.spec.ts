// Phase 15 against the real server: quick add books a line, and an MCP
// client connects through OAuth (register, consent, tokens, tools).
// Runs after flows.spec.ts, which sets up the household.
import { createHash, randomBytes } from "node:crypto";
import { expect, test } from "@playwright/test";
import { createAccount, login } from "./helpers";

const CALLBACK = "https://claude.ai/api/mcp/auth_callback";
// Screenshots for the change summary go here when set.
const SHOTS = process.env.E2E_SHOTS;

const shot = (name: string): { path?: string } => (SHOTS ? { path: `${SHOTS}/${name}.png` } : {});

test("quick add books a line with a new payee", async ({ page }) => {
  await login(page);
  await createAccount(page, "Quickpay", "asset");
  await page.goto("/capture");
  await page.getByLabel("Amount, payee and account").fill("4,50 E2E caffè quickpay");
  const proposal = page.getByTestId("capture-proposal");
  await expect(proposal).toContainText("4.50 EUR");
  await expect(proposal).toContainText("Quickpay");
  await expect(proposal).toContainText("E2E caffè(new)");
  await page.screenshot(shot("quick-add"));
  await page.setViewportSize({ width: 390, height: 844 });
  await page.screenshot(shot("quick-add-phone"));
  // The household switch now lives in the More menu.
  const bar = page.getByRole("navigation", { name: "Main mobile" });
  {
    await bar.getByRole("button", { name: "More" }).click();
    await expect(bar.getByLabel("Scope")).toBeVisible();
    await page.screenshot(shot("more-menu-phone"));
    await bar.getByRole("button", { name: "More" }).click();
  }
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.getByRole("status")).toContainText("Saved: 4.50 EUR to E2E caffè.");

  // The second time the account comes from history.
  await page.getByLabel("Amount, payee and account").fill("3 e2e caffè");
  await expect(page.getByTestId("capture-proposal")).toContainText("Quickpay");
  // The overrides are searchable, like the transaction editor's pickers.
  await page.getByLabel("Account", { exact: true }).fill("quick");
  await expect(page.getByRole("option", { name: /Quickpay/ })).toBeVisible();
  await page.screenshot(shot("quick-add-picker"));
  await page.keyboard.press("Escape");
  await expect(page.getByTestId("capture-proposal")).not.toContainText("(new)");
});

test("an MCP client connects with OAuth after the member allows it", async ({ page }) => {
  await login(page);
  const origin = new URL(page.url()).origin;
  const registered = await page.request.post("/api/v1/oauth/register", {
    data: { client_name: "Claude", redirect_uris: [CALLBACK] },
  });
  expect(registered.status()).toBe(201);
  const clientId = ((await registered.json()) as { client_id: string }).client_id;

  const verifier = randomBytes(32).toString("base64url");
  const challenge = createHash("sha256").update(verifier).digest("base64url");
  const query = new URLSearchParams({
    response_type: "code",
    client_id: clientId,
    redirect_uri: CALLBACK,
    code_challenge: challenge,
    code_challenge_method: "S256",
    scope: "mcp",
    state: "007",
    resource: `${origin}/api/v1/mcp`,
  });
  // The browser must not really leave for claude.ai.
  await page.route("https://claude.ai/**", (route) =>
    route.fulfill({ status: 200, contentType: "text/plain", body: "back at the client" }),
  );
  await page.goto(`/oauth/authorize?${query.toString()}`);
  await expect(page.getByText("Connect Claude (claude.ai) to Saldo?")).toBeVisible();
  await page.screenshot(shot("oauth-consent"));
  await page.getByRole("button", { name: "Allow" }).click();
  await page.waitForURL(/^https:\/\/claude\.ai\//);
  const back = new URL(page.url());
  expect(back.searchParams.get("state")).toBe("007");
  const code = back.searchParams.get("code") ?? "";
  expect(code).not.toBe("");

  const tokens = await page.request.post(`${origin}/api/v1/oauth/token`, {
    form: {
      grant_type: "authorization_code",
      code,
      redirect_uri: CALLBACK,
      client_id: clientId,
      code_verifier: verifier,
    },
  });
  expect(tokens.status(), await tokens.text()).toBe(200);
  const { access_token: access } = (await tokens.json()) as { access_token: string };
  const tools = await page.request.post(`${origin}/api/v1/mcp`, {
    headers: { Authorization: `Bearer ${access}` },
    data: { jsonrpc: "2.0", id: 1, method: "tools/list" },
  });
  // The token reaches the tools. The exact list is checked by the server's unit tests.
  const listed = (await tools.json()) as { result: { tools: { name: string }[] } };
  expect(listed.result.tools.map((tool) => tool.name)).toEqual(
    expect.arrayContaining(["household_info", "update_transactions"]),
  );

  await page.goto(`${origin}/settings/sessions`);
  await expect(page.getByTestId("grant")).toContainText("Claude");
  await page.screenshot({ ...shot("connected-apps"), fullPage: true });
});

test("the consent page survives logging in first", async ({ browser }) => {
  const context = await browser.newContext({ serviceWorkers: "block" });
  const page = await context.newPage();
  await page.goto("/oauth/authorize?client_id=unknown&state=007");
  await expect(page).toHaveURL(/\/login/);
  await page.getByLabel("Email").fill("ada@example.com");
  await page.getByLabel("Password").fill("a long enough password");
  await page.getByRole("button", { name: "Log in" }).click();
  await expect(page.getByText("This connection request cannot be used")).toBeVisible();
  expect(new URL(page.url()).searchParams.get("state")).toBe("007");
  await context.close();
});
