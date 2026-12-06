// Answers the app's confirm dialog the way a person does.
import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect } from "vitest";

/** Waits for the question (checked when given) and clicks its confirm or Cancel button. */
export async function answerConfirm(agree: boolean, question?: string): Promise<void> {
  const dialog = await screen.findByRole("alertdialog", question ? { name: question } : undefined);
  const buttons = within(dialog).getAllByRole("button");
  const button = agree ? buttons.at(-1) : within(dialog).getByRole("button", { name: "Cancel" });
  if (!button) throw new Error("the dialog has no buttons");
  await userEvent.click(button);
  await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
}
