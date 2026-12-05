import { queryOptions } from "@tanstack/react-query";
import { api, call } from "@/api/client";
import type { components } from "@/api/schema";
import { fetchAllPages, MAX_PER_PAGE } from "@/features/shared/pagination";

export type Category = components["schemas"]["CategoryView"];
export type CategoryMergeResult = components["schemas"]["CategoryMergeView"];

export const categoriesQuery = queryOptions({
  queryKey: ["categories"],
  queryFn: () =>
    fetchAllPages((page) =>
      call(api.GET("/api/v1/categories", { params: { query: { page, per_page: MAX_PER_PAGE } } })),
    ),
});

/** Folds `sources` into `into`: their transactions, rules and the rest move to it. */
export async function mergeCategories(
  into: string,
  sources: string[],
): Promise<CategoryMergeResult> {
  return (await call(api.POST("/api/v1/categories/merge", { body: { into, sources } }))).data;
}
