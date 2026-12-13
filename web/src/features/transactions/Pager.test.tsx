import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { Pager } from "./Pager";

describe("Pager", () => {
  it("is hidden on a first page with nothing after it", () => {
    const { container } = render(<Pager page={1} hasNext={false} onPage={vi.fn()} />);
    expect(container).toBeEmptyDOMElement();
  });

  it("moves on without knowing how many pages there are", async () => {
    const onPage = vi.fn();
    render(<Pager page={2} hasNext onPage={onPage} />);
    expect(screen.getByText("Page 2")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Next" }));
    await userEvent.click(screen.getByRole("button", { name: "Previous" }));
    expect(onPage.mock.calls).toEqual([[3], [1]]);
  });

  it("stops on the last page and shows the total when known", () => {
    render(<Pager page={3} pages={3} hasNext={false} onPage={vi.fn()} />);
    expect(screen.getByText("Page 3 of 3")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Next" })).toBeDisabled();
  });
});
