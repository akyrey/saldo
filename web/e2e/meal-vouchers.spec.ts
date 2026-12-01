// Meal vouchers (2026-12-01): a plan on a voucher account splits a new
// payment into vouchers and the rest, against the real server.
// Runs after flows.spec.ts, which sets up the household.
import { expect, test, type Page } from "@playwright/test";
import { createAccount, login } from "./helpers";

interface Split {
  source_account_id: string;
  amount: string;
}

async function post(page: Page, path: string, data: object): Promise<Split[]> {
  const origin = new URL(page.url()).origin;
  const response = await page.request.post(path, {
    headers: { "X-Saldo-Csrf": "1", Origin: origin },
    data,
  });
  expect(response.status(), await response.text()).toBe(201);
  return ((await response.json()) as { data: { splits: Split[] } }).data.splits;
}

function today(): string {
  return new Date().toISOString().slice(0, 10);
}

test("a meal voucher plan pays with vouchers and books the rest", async ({ page }) => {
  await login(page);
  const vouchers = await createAccount(page, "E2E vouchers", "asset");
  const satispay = await createAccount(page, "E2E Satispay", "asset");
  const employer = await createAccount(page, "E2E employer", "revenue");
  const bar = await createAccount(page, "E2E bar", "expense");
  await post(page, "/api/v1/transactions", {
    splits: [
      {
        date: today(),
        description: "Monthly vouchers",
        source_id: employer,
        destination_id: vouchers,
        amount: "80.00",
      },
    ],
  });

  await page.goto(`/accounts/${vouchers}`);
  await page.getByRole("button", { name: "Set up meal vouchers" }).click();
  const panel = page.getByTestId("meal-voucher-panel");
  await panel.getByLabel("Voucher values").fill("10");
  await panel.getByLabel("Rest paid from").selectOption({ label: "E2E Satispay" });
  await panel.getByLabel("Most vouchers per payment").fill("8");
  await panel.getByRole("button", { name: "Set up meal vouchers" }).click();
  await expect(panel.getByTestId("voucher-summary")).toContainText(
    "vouchers of 10.00 EUR cover as much as they can (at most 8 per payment",
  );
  await expect(panel.getByTestId("voucher-summary")).toContainText("E2E Satispay pays the rest");

  const splits = await post(page, "/api/v1/transactions", {
    splits: [
      {
        date: today(),
        description: "Voucher lunch",
        source_id: vouchers,
        destination_id: bar,
        amount: "14.00",
      },
    ],
  });
  expect(splits.map((s) => [s.source_account_id, s.amount])).toEqual([
    [vouchers, "10.00"],
    [satispay, "4.00"],
  ]);

  await page.goto(`/accounts/${satispay}`);
  await expect(page.getByText("Voucher lunch").first()).toBeVisible();
});
