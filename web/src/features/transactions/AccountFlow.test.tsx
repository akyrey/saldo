import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { Account } from "@/features/accounts/queries";
import { AccountFlow } from "./AccountFlow";

function account(id: string, name: string, active: boolean): Account {
  return {
    id,
    name,
    type: "asset",
    currency: "EUR",
    virtual_balance: "0.00",
    include_net_worth: true,
    active,
    sort_order: 0,
    created_at: "",
    updated_at: "",
  };
}

describe("AccountFlow", () => {
  it("marks an archived account so it stands out from active ones", () => {
    render(
      <AccountFlow
        source={account("old", "Old bank", false)}
        destination={account("now", "Checking", true)}
      />,
    );

    const old = screen.getByTitle("Old bank (archived)");
    expect(old).toHaveAttribute("data-archived", "true");
    expect(old).toHaveTextContent("Old bank(archived)");
    const current = screen.getByTitle("Checking");
    expect(current).not.toHaveAttribute("data-archived");
    expect(current).not.toHaveTextContent("archived");
  });

  it("shows an unknown account without the archived mark", () => {
    render(<AccountFlow source={undefined} destination={undefined} />);
    expect(screen.getAllByTitle("Unknown account")).toHaveLength(2);
    expect(screen.queryByText("(archived)")).not.toBeInTheDocument();
  });
});
