/** The items whose name contains `search`, ignoring case; all of them when it is blank. */
export function filterByName<T extends { name: string }>(items: readonly T[], search: string): T[] {
  const needle = search.trim().toLocaleLowerCase();
  if (!needle) return [...items];
  return items.filter((item) => item.name.toLocaleLowerCase().includes(needle));
}
