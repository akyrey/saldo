import { useLayoutEffect, useRef } from "react";
import { Button } from "@/components/ui/button";

interface ConfirmDialogProps {
  message: string;
  confirmLabel: string;
  onAnswer: (agreed: boolean) => void;
}

/** The browser's own modal: it keeps the focus inside and closes on Escape. */
export function ConfirmDialog({ message, confirmLabel, onAnswer }: ConfirmDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const confirm = useRef<HTMLButtonElement>(null);
  // A layout effect, so closing runs while the dialog is still on the page
  // and gives the focus back to the button that asked.
  useLayoutEffect(() => {
    const element = dialog.current;
    element?.showModal();
    confirm.current?.focus(); // Enter agrees, as in the browser's own dialog
    return () => element?.close();
  }, []);
  return (
    <dialog
      ref={dialog}
      role="alertdialog"
      aria-modal="true"
      aria-label={message}
      onCancel={(event) => {
        event.preventDefault();
        onAnswer(false);
      }}
      className="m-auto w-[calc(100%-2rem)] max-w-sm rounded-lg border bg-background p-4 text-foreground shadow-lg backdrop:bg-black/40"
    >
      <p className="text-sm break-words">{message}</p>
      <div className="mt-4 flex justify-end gap-2">
        <Button type="button" variant="outline" onClick={() => onAnswer(false)}>
          Cancel
        </Button>
        <Button ref={confirm} type="button" onClick={() => onAnswer(true)}>
          {confirmLabel}
        </Button>
      </div>
    </dialog>
  );
}
