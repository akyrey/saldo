// Amazon and PayPal exports against a fake API: upload, list, delete.
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { CURRENCIES, fakeApi, list, ME, MEMBERS } from "@/test/fake-api";
import { renderApp } from "@/test/render-app";

afterEach(() => {
  vi.unstubAllGlobals();
});

const DOCUMENT = {
  id: "d1",
  kind: "amazon_orders",
  filename: "orders.csv",
  first_date: "2020-01-26",
  last_date: "2022-11-30",
  row_count: 2,
  rows_added: 2,
  rows_updated: 0,
  created_at: "2026-11-27T10:00:00Z",
};

const ROW = {
  id: "r1",
  kind: "amazon_orders",
  external_id: "171-1:B1:1",
  date: "2020-01-26",
  time: null,
  amount: "103.89",
  currency: "EUR",
  row_kind: "item",
  group_key: "171-1",
  counterparty: null,
  text: "Bialetti Mokona",
  status: "Closed",
  excluded: false,
  matched: false,
  group_id: null,
};

function api(rows: unknown = list([ROW])) {
  return fakeApi({
    "GET /api/v1/auth/me": ME,
    "GET /api/v1/household/members": MEMBERS,
    "GET /api/v1/currencies": CURRENCIES,
    "GET /api/v1/accounts": list([]),
    "GET /api/v1/source-documents": { data: [DOCUMENT] },
    "GET /api/v1/source-rows": rows,
    "POST /api/v1/source-documents": {
      data: { ...DOCUMENT, id: "d2", rows_added: 1, rows_updated: 3 },
    },
    "DELETE /api/v1/source-documents/d1": new Response(null, { status: 204 }),
  });
}

describe("sources", () => {
  it("uploads an export and says what it added", async () => {
    const seen = api();
    renderApp("/sources");
    const user = userEvent.setup();
    await user.selectOptions(await screen.findByLabelText("Export"), "paypal");
    await user.upload(screen.getByLabelText("File"), new File(["x"], "paypal.csv"));
    await user.click(screen.getByRole("button", { name: "Upload" }));
    expect(await screen.findByText("1 new rows, 3 updated.")).toBeInTheDocument();
    const form = await seen.find((r) => r.method === "POST")?.formData();
    expect(form?.get("kind")).toBe("paypal");
  });

  it("lists uploads and rows, and deletes an upload after asking", async () => {
    const seen = api();
    renderApp("/sources");
    const user = userEvent.setup();
    expect(await screen.findByText(/orders\.csv/)).toBeInTheDocument();
    expect(screen.getByText("2020-01-26 to 2022-11-30 · 2 rows")).toBeInTheDocument();
    expect(await screen.findByText("Bialetti Mokona")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Delete orders.csv" }));
    await user.click(screen.getByRole("button", { name: "Really delete?" }));
    await waitFor(() => expect(seen.some((r) => r.method === "DELETE")).toBe(true));
  });

  /** The query of the latest request for rows. */
  const lastQuery = (seen: Request[]) =>
    Object.fromEntries(
      new URL(seen.filter((r) => r.url.includes("/source-rows")).at(-1)?.url ?? "http://none")
        .searchParams,
    );

  it("searches and filters the rows", async () => {
    const seen = api();
    renderApp("/sources");
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText("Search"), "mokona{Enter}");
    await waitFor(() => expect(lastQuery(seen)).toMatchObject({ q: "mokona", page: "1" }));
    await user.selectOptions(screen.getByLabelText("Source"), "amazon_orders");
    await user.selectOptions(screen.getByLabelText("Used"), "false");
    await user.type(screen.getByLabelText("From"), "2020-01-01");
    await waitFor(() =>
      expect(lastQuery(seen)).toMatchObject({
        q: "mokona",
        kind: "amazon_orders",
        unmatched: "true",
        from: "2020-01-01",
      }),
    );
    await user.selectOptions(screen.getByLabelText("Used"), "true");
    await waitFor(() => expect(lastQuery(seen)).toMatchObject({ matched: "true" }));
    expect(lastQuery(seen)).not.toHaveProperty("unmatched");
  });

  it("turns pages, and a new filter starts at the first one", async () => {
    const seen = api((request: Request) => {
      const page = Number(new URL(request.url).searchParams.get("page"));
      return { data: [ROW], meta: { page, per_page: 50, total: 120 } };
    });
    renderApp("/sources");
    const user = userEvent.setup();
    expect(await screen.findByText("Page 1 of 3")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Next" }));
    expect(await screen.findByText("Page 2 of 3")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Source"), "paypal");
    await waitFor(() => expect(lastQuery(seen)).toMatchObject({ kind: "paypal", page: "1" }));
  });

  it("shows a row's details and links it to its transaction", async () => {
    api(
      list([
        { ...ROW, matched: true, group_id: "g1" },
        { ...ROW, id: "r2", text: "Filter", matched: true },
      ]),
    );
    renderApp("/sources");
    const link = await screen.findByRole("link", {
      name: "Open the transaction of Bialetti Mokona",
    });
    expect(link).toHaveAttribute("href", expect.stringContaining("/transactions/g1/edit"));
    expect(screen.getAllByText("Amazon · Order 171-1 · Closed")).toHaveLength(2);
    expect(screen.getByText("in a draft import")).toBeInTheDocument();
  });

  it("says when nothing matches", async () => {
    api(list([]));
    renderApp("/sources?q=kettle");
    expect(await screen.findByText("No rows match these filters.")).toBeInTheDocument();
    expect(screen.getByLabelText("Search")).toHaveValue("kettle");
  });
});
