import { keepPreviousData, queryOptions } from "@tanstack/react-query";
import { api, call } from "@/api/client";
import type { components } from "@/api/schema";
import type { LinkSearch } from "./link-model";
import type { ReferenceSearch } from "./reference-model";

export type Profile = components["schemas"]["ProfileView"];
export type ProfileRequest = components["schemas"]["ProfileRequest"];
export type Preset = components["schemas"]["Preset"];
export type Preview = components["schemas"]["PreviewView"];
export type ImportView = components["schemas"]["ImportView"];
export type ImportDetail = components["schemas"]["ImportDetail"];
export type Line = components["schemas"]["LineView"];
export type LinePatch = components["schemas"]["LinePatch"];

/** What a change to an import or profile can affect on screen. */
export const IMPORT_AFFECTS = [
  ["statement-imports"],
  ["transactions"],
  ["balances"],
  ["accounts"],
  ["reports"],
];

export const profilesQuery = queryOptions({
  queryKey: ["statement-profiles"],
  queryFn: async () => (await call(api.GET("/api/v1/statement-profiles"))).data,
});

export const presetsQuery = queryOptions({
  queryKey: ["statement-profiles", "presets"],
  queryFn: async () => (await call(api.GET("/api/v1/statement-profiles/presets"))).data,
  staleTime: Infinity,
});

/** An account's latest imports (one page is plenty to show). */
export function accountImportsQuery(accountId: string) {
  return queryOptions({
    queryKey: ["statement-imports", "account", accountId],
    queryFn: async () =>
      await call(
        api.GET("/api/v1/statement-imports", {
          params: { query: { account_id: accountId, per_page: 10 } },
        }),
      ),
  });
}

export function importQuery(id: string) {
  return queryOptions({
    queryKey: ["statement-imports", id],
    queryFn: async () =>
      (await call(api.GET("/api/v1/statement-imports/{id}", { params: { path: { id } } }))).data,
  });
}

/** Uploads a statement with a saved profile; the result is a draft to review. */
export async function uploadStatement(
  profileId: string,
  accountId: string,
  file: File,
): Promise<ImportDetail> {
  const form = new FormData();
  form.append("profile_id", profileId);
  form.append("account_id", accountId);
  form.append("file", file, file.name);
  // openapi-fetch sends a FormData body as it is (the browser adds the
  // multipart boundary); the schema types the form as an object instead.
  const body = form as unknown as components["schemas"]["UploadForm"];
  return (await call(api.POST("/api/v1/statement-imports", { body }))).data;
}

/** Reads a file with a mapping that is not saved; nothing is stored. */
export async function previewStatement(
  format: string,
  mapping: unknown,
  accountId: string | null,
  file: File,
): Promise<Preview> {
  const form = new FormData();
  form.append("format", format);
  form.append("mapping", JSON.stringify(mapping));
  if (accountId) form.append("account_id", accountId);
  form.append("file", file, file.name);
  const body = form as unknown as components["schemas"]["PreviewForm"];
  return (await call(api.POST("/api/v1/statement-profiles/preview", { body }))).data;
}

export async function updateLine(
  importId: string,
  position: number,
  patch: LinePatch,
): Promise<Line> {
  return (
    await call(
      api.PATCH("/api/v1/statement-imports/{id}/lines/{position}", {
        params: { path: { id: importId, position } },
        body: patch,
      }),
    )
  ).data;
}

export type ImportAction = "recheck" | "commit" | "discard" | "revert";

/** Checks an import again, or commits, discards or reverts it. */
export async function importAction(id: string, action: ImportAction): Promise<void> {
  const params = { params: { path: { id } } };
  if (action === "commit") await call(api.POST("/api/v1/statement-imports/{id}/commit", params));
  else if (action === "recheck")
    await call(api.POST("/api/v1/statement-imports/{id}/recheck", params));
  else if (action === "discard")
    await call(api.POST("/api/v1/statement-imports/{id}/discard", params));
  else await call(api.POST("/api/v1/statement-imports/{id}/revert", params));
}

/** Whether an import is over and can be deleted: nothing depends on it. */
export function isDeletable(status: string): boolean {
  return status === "discarded" || status === "reverted";
}

/** Deletes a discarded or reverted import for good. */
export async function deleteImport(id: string): Promise<void> {
  await call(api.DELETE("/api/v1/statement-imports/{id}", { params: { path: { id } } }));
}

/** Transactions a line could be linked to, or created like, by hand. */
export function linkCandidatesQuery(search: LinkSearch | ReferenceSearch) {
  return queryOptions({
    // Under "transactions", so it refreshes when transactions change.
    queryKey: ["transactions", "link-candidates", search],
    queryFn: async () =>
      (await call(api.GET("/api/v1/transactions", { params: { query: search } }))).data,
    placeholderData: keepPreviousData,
  });
}
