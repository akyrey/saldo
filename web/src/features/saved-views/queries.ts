import { queryOptions } from "@tanstack/react-query";
import { api, call } from "@/api/client";
import type { components } from "@/api/schema";

export type SavedView = components["schemas"]["SavedViewView"];
/** The pages that keep saved views. */
export type SavedViewPage = "transactions" | "reports";
/** A page's settings as a view stores them: only the set ones, flat. */
export type StoredFilters = Record<string, string | boolean>;

export const savedViewsQuery = (page: SavedViewPage) =>
  queryOptions({
    queryKey: ["saved-views", page],
    queryFn: async () =>
      (await call(api.GET("/api/v1/saved-views", { params: { query: { page } } }))).data,
  });

export async function createSavedView(
  page: SavedViewPage,
  name: string,
  filters: StoredFilters,
): Promise<SavedView> {
  const body = { name, page, filters };
  return (await call(api.POST("/api/v1/saved-views", { body }))).data;
}

export async function updateSavedView(
  id: string,
  patch: { name?: string; filters?: StoredFilters },
): Promise<SavedView> {
  return (
    await call(api.PATCH("/api/v1/saved-views/{id}", { params: { path: { id } }, body: patch }))
  ).data;
}

export async function deleteSavedView(id: string): Promise<void> {
  await call(api.DELETE("/api/v1/saved-views/{id}", { params: { path: { id } } }));
}

/** Whether two stored sets hold the same settings. */
export function sameStored(a: StoredFilters, b: StoredFilters): boolean {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((key) => a[key] === b[key]);
}
