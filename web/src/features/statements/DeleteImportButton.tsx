import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { explain } from "@/api/errors";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { deleteImport } from "./queries";

/** Deletes a discarded or reverted import, after a second click to confirm. */
export function DeleteImportButton({
  importId,
  filename,
  onDeleted,
}: {
  importId: string;
  filename: string;
  /** Runs before the lists refresh, to leave the deleted import's page. */
  onDeleted?: () => Promise<void>;
}) {
  const queryClient = useQueryClient();
  const [confirming, setConfirming] = useState(false);
  const remove = useMutation({
    mutationFn: () => deleteImport(importId),
    onSuccess: async () => {
      await onDeleted?.();
      await queryClient.invalidateQueries({ queryKey: ["statement-imports"] });
    },
    onSettled: () => setConfirming(false),
  });
  const label = confirming ? "Really delete?" : "Delete";
  return (
    <>
      <Button
        variant={confirming ? "destructive" : "outline"}
        size="sm"
        aria-label={`${label} ${filename}`}
        disabled={remove.isPending}
        onBlur={() => setConfirming(false)}
        onClick={() => (confirming ? remove.mutate() : setConfirming(true))}
      >
        {label}
      </Button>
      {remove.error ? <Alert>{explain(remove.error)}</Alert> : null}
    </>
  );
}
