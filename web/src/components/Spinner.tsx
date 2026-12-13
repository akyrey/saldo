import { LoaderCircle } from "lucide-react";
import { cn } from "@/lib/utils";

type Props = {
  /** What is in progress, read by screen readers (e.g. "Searching"). */
  label: string;
  className?: string;
};

/** A small spinning icon that says something is still in progress. */
export function Spinner({ label, className }: Props) {
  return (
    <span role="status" aria-label={label} className="inline-flex">
      <LoaderCircle
        aria-hidden
        className={cn("size-4 animate-spin motion-reduce:animate-none", className)}
      />
    </span>
  );
}
