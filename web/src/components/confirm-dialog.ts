import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { ConfirmDialog } from "./ConfirmDialog";

/**
 * Asks a yes/no question; resolves to whether the person agreed. Use this
 * instead of `window.confirm`: the macOS desktop app's web view shows nothing
 * for that one and answers "no" at once.
 */
export function confirmDialog(message: string, confirmLabel = "OK"): Promise<boolean> {
  return new Promise((resolve) => {
    const host = document.body.appendChild(document.createElement("div"));
    const root = createRoot(host);
    const answer = (agreed: boolean) => {
      root.unmount();
      host.remove();
      resolve(agreed);
    };
    root.render(createElement(ConfirmDialog, { message, confirmLabel, onAnswer: answer }));
  });
}
