import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { TransactionFilters } from "./TransactionFilters";

function renderFilters(isSearching?: boolean) {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <TransactionFilters
        value={{}}
        accounts={[]}
        categories={[]}
        tags={[]}
        budgets={[]}
        bills={[]}
        onChange={vi.fn()}
        isSearching={isSearching}
      />
    </QueryClientProvider>,
  );
}

describe("TransactionFilters", () => {
  it("shows an idle Search button when nothing is loading", () => {
    renderFilters();
    const button = screen.getByRole("button", { name: "Search" });
    expect(button).not.toHaveAttribute("aria-busy", "true");
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("marks the Search button busy while results are loading", () => {
    renderFilters(true);
    const button = screen.getByRole("button", { name: /Search/ });
    expect(button).toHaveAttribute("aria-busy", "true");
    expect(screen.getByRole("status", { name: "Searching" })).toBeInTheDocument();
  });
});
