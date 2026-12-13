import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { act, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ActivityBar, SHOW_AFTER_MS } from "./ActivityBar";

function renderBar() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <ActivityBar />
    </QueryClientProvider>,
  );
  return client;
}

/** A query whose response arrives only when `resolve` is called. */
function slowQuery(client: QueryClient) {
  let resolve: (value: string) => void = () => {};
  const done = client.fetchQuery({
    queryKey: ["slow"],
    queryFn: () => new Promise<string>((r) => (resolve = r)),
  });
  return { done, resolve: (value: string) => resolve(value) };
}

/** Lets react-query tell its subscribers (it batches on a timer), then waits `ms`. */
async function elapse(ms: number) {
  await act(async () => vi.advanceTimersByTime(0));
  await act(async () => vi.advanceTimersByTime(ms));
}

describe("ActivityBar", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("shows nothing while no request is in flight", () => {
    renderBar();
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("does not flash for a request that answers quickly", async () => {
    const client = renderBar();
    const query = slowQuery(client);
    await elapse(SHOW_AFTER_MS - 50);
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
    await act(async () => {
      query.resolve("ok");
      await query.done;
    });
    await elapse(100);
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("appears for a slow request and goes away once it answers", async () => {
    const client = renderBar();
    const query = slowQuery(client);
    await elapse(SHOW_AFTER_MS);
    expect(screen.getByRole("progressbar", { name: "Loading" })).toBeInTheDocument();
    await act(async () => {
      query.resolve("ok");
      await query.done;
    });
    await elapse(0);
    expect(screen.queryByRole("progressbar")).not.toBeInTheDocument();
  });

  it("appears for a slow save as well as a slow load", async () => {
    const client = renderBar();
    const mutation = client
      .getMutationCache()
      .build(client, { mutationFn: () => new Promise<void>(() => {}) });
    void mutation.execute(undefined);
    await elapse(SHOW_AFTER_MS);
    expect(screen.getByRole("progressbar", { name: "Loading" })).toBeInTheDocument();
  });
});
