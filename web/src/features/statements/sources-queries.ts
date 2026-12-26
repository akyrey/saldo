import { keepPreviousData, queryOptions } from "@tanstack/react-query";
import { api, call } from "@/api/client";
import type { components } from "@/api/schema";
import type { SourceSearch } from "./sources-model";

export type SourceDocument = components["schemas"]["DocumentView"];
export type SourceRow = components["schemas"]["SourceRowView"];

export const sourceDocumentsQuery = queryOptions({
  queryKey: ["sources", "documents"],
  queryFn: async () => (await call(api.GET("/api/v1/source-documents"))).data,
});

const ROWS_PER_PAGE = 50;

/** One page of stored rows, newest first. */
export function sourceRowsQuery({ used, page, ...filters }: SourceSearch) {
  const query = {
    ...filters,
    matched: used === true ? true : undefined,
    unmatched: used === false ? true : undefined,
    page: page ?? 1,
    per_page: ROWS_PER_PAGE,
  };
  return queryOptions({
    queryKey: ["sources", "rows", query],
    queryFn: () => call(api.GET("/api/v1/source-rows", { params: { query } })),
    // Keep showing the old rows while the next ones load.
    placeholderData: keepPreviousData,
  });
}

/** Stores an Amazon or PayPal export. */
export async function uploadSource(kind: string, file: File): Promise<SourceDocument> {
  const form = new FormData();
  form.append("kind", kind);
  form.append("file", file, file.name);
  // openapi-fetch sends a FormData body as it is; the schema types it as an object.
  const body = form as unknown as components["schemas"]["SourceForm"];
  return (await call(api.POST("/api/v1/source-documents", { body }))).data;
}

export async function deleteSource(id: string): Promise<void> {
  await call(api.DELETE("/api/v1/source-documents/{id}", { params: { path: { id } } }));
}
