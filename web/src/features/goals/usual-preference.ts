// Whether safe to spend subtracts the usual spending per category: a choice
// per device, like the theme. Counted unless the person turned it off.

export const INCLUDE_USUAL_KEY = "saldo.safe-to-spend.include-usual";

/** The stored choice; true when nothing is stored or storage is blocked. */
export function readIncludeUsual(): boolean {
  try {
    return localStorage.getItem(INCLUDE_USUAL_KEY) !== "false";
  } catch {
    return true;
  }
}

/** Remembers the choice; a blocked storage only forgets it next visit. */
export function writeIncludeUsual(include: boolean): void {
  try {
    localStorage.setItem(INCLUDE_USUAL_KEY, String(include));
  } catch {
    // Private mode or blocked site data: the choice holds for this visit.
  }
}
