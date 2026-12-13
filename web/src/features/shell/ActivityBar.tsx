import { useIsFetching, useIsMutating } from "@tanstack/react-query";
import { useEffect, useState } from "react";

/** Requests faster than this never show the bar, so quick pages do not flicker. */
export const SHOW_AFTER_MS = 300;

/** True once `active` has stayed true for `delayMs`; false as soon as it ends. */
function useDelayedFlag(active: boolean, delayMs: number): boolean {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    if (!active) return;
    const timer = setTimeout(() => setShown(true), delayMs);
    // When the work ends, hide at once, so the next request waits again.
    return () => {
      clearTimeout(timer);
      setShown(false);
    };
  }, [active, delayMs]);
  return active && shown;
}

/**
 * A thin sliding bar along the bottom edge of the header while any request
 * (a load or a save) is still waiting for the server, so a slow response
 * never looks like nothing happened.
 */
export function ActivityBar() {
  const busy = useIsFetching() + useIsMutating() > 0;
  const shown = useDelayedFlag(busy, SHOW_AFTER_MS);
  if (!shown) return null;
  return (
    <div
      role="progressbar"
      aria-label="Loading"
      className="pointer-events-none absolute inset-x-0 bottom-0 h-0.5 overflow-hidden"
    >
      <div className="saldo-activity-bar h-full w-1/3 bg-primary" />
    </div>
  );
}
