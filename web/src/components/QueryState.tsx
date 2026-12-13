import { errorMessage } from "@/api/errors";
import { Spinner } from "@/components/Spinner";
import { Alert } from "@/components/ui/alert";

/** Loading and error placeholders for a query; renders nothing once loaded. */
export function QueryState({ isPending, error }: { isPending: boolean; error: unknown }) {
  if (error) return <Alert>{errorMessage(error)}</Alert>;
  if (isPending) {
    return (
      <p className="flex items-center gap-2 text-sm text-muted-foreground">
        <Spinner label="Loading" /> Loading…
      </p>
    );
  }
  return null;
}
