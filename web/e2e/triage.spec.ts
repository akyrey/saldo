// Phase 14: "Needs attention" leads to the uncategorised transactions, and
// bulk edit gives them a category in one step, against the real server.
// Runs after flows.spec.ts, which sets up the household.
import { expect, test, type Page } from "@playwright/test";
import { createAccount, login } from "./helpers";

async function post(page: Page, path: string, data: object): Promise<string> {
  const origin = new URL(page.url()).origin;
  const response = await page.request.post(path, {
    headers: { "X-Saldo-Csrf": "1", Origin: origin },
    data,
  });
  expect(response.status(), await response.text()).toBe(201);
  return ((await response.json()) as { data: { id: string } }).data.id;
}

function today(): string {
  return new Date().toISOString().slice(0, 10);
}

test("needs attention leads to uncategorised transactions, fixed in bulk", async ({ page }) => {
  await login(page);
  const checking = await createAccount(page, "E2E daily checking", "asset");
  const shop = await createAccount(page, "E2E daily shop", "expense");
  await post(page, "/api/v1/categories", { name: "E2E daily groceries" });
  for (const description of ["E2E bulk apples", "E2E bulk pears"]) {
    await post(page, "/api/v1/transactions", {
      splits: [
        {
          date: today(),
          description,
          source_id: checking,
          destination_id: shop,
          amount: "3.00",
        },
      ],
    });
  }

  await page.goto("/attention");
  await expect(page.getByTestId("attention-badge")).toBeVisible();
  await page.getByRole("link", { name: "Review them" }).click();
  await expect(page).toHaveURL(/category_id=none/);

  // Narrow the list to this test's transactions.
  await page.goto(`${new URL(page.url()).pathname}?category_id=none&q=E2E%20bulk`);
  await page.getByRole("button", { name: "Select" }).click();
  await page.getByRole("button", { name: "Select page" }).click();
  await expect(page.getByText("2 selected")).toBeVisible();
  // A searchable picker, like the transaction editor's.
  const setCategory = page.getByLabel("Set category");
  await setCategory.fill("daily groc");
  if (process.env.E2E_SHOTS)
    await page.screenshot({ path: `${process.env.E2E_SHOTS}/bulk-picker.png` });
  await page.getByRole("option", { name: "E2E daily groceries" }).click();
  await expect(page.getByRole("status")).toHaveText("Updated 2 transactions.");
  await expect(page.getByText("No transactions match.")).toBeVisible();

  await page.goto("/transactions?q=E2E%20bulk");
  await expect(page.getByText("E2E daily groceries")).toHaveCount(2);
});
