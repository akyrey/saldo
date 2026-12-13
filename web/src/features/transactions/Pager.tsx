import { Button } from "@/components/ui/button";

/**
 * Previous/next buttons. `pages` is shown when the list knows its total;
 * the transaction list does not (counting it is slow), so it passes only
 * whether another page follows.
 */
export function Pager({
  page,
  hasNext,
  pages,
  onPage,
}: {
  page: number;
  hasNext: boolean;
  pages?: number;
  onPage: (page: number) => void;
}) {
  if (page <= 1 && !hasNext) return null;
  return (
    <nav aria-label="Pages" className="mt-4 flex items-center justify-center gap-2 text-sm">
      <Button variant="outline" size="sm" disabled={page <= 1} onClick={() => onPage(page - 1)}>
        Previous
      </Button>
      <span>{pages === undefined ? `Page ${page}` : `Page ${page} of ${pages}`}</span>
      <Button variant="outline" size="sm" disabled={!hasNext} onClick={() => onPage(page + 1)}>
        Next
      </Button>
    </nav>
  );
}
