import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { answerConfirm } from "@/test/confirm";
import { confirmDialog } from "./confirm-dialog";

describe("confirmDialog", () => {
  it.each([true, false])("resolves to the answer (%s) and goes away", async (agree) => {
    const answer = confirmDialog("Delete it?");
    await answerConfirm(agree, "Delete it?");
    expect(await answer).toBe(agree);
  });

  it("takes Escape as a no", async () => {
    const answer = confirmDialog("Delete it?", "Delete");
    const dialog = await screen.findByRole("alertdialog");
    expect(screen.getByRole("button", { name: "Delete" })).toBeInTheDocument();
    // Browsers send `cancel` to a modal dialog on Escape.
    fireEvent(dialog, new Event("cancel", { cancelable: true }));
    expect(await answer).toBe(false);
  });
});
