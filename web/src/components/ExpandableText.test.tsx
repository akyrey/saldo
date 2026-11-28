import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { ExpandableText } from "./ExpandableText";

const LONG = "Addebito Diretto Sdd - Addebito Sdd N. 32269614 A Favore Paypal Europe S.a.r.l.";

describe("ExpandableText", () => {
  it("shows the full text as a hover tooltip while truncated", () => {
    render(<ExpandableText text={LONG} />);

    const toggle = screen.getByRole("button", { name: LONG });
    expect(toggle).toHaveAttribute("title", LONG);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(toggle).toHaveClass("truncate");
  });

  it("wraps the full text when clicked and truncates again on a second click", async () => {
    const user = userEvent.setup();
    render(<ExpandableText text={LONG} />);
    const toggle = screen.getByRole("button", { name: LONG });

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    expect(toggle).not.toHaveClass("truncate");
    expect(toggle).not.toHaveAttribute("title");

    await user.click(toggle);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(toggle).toHaveClass("truncate");
  });
});
