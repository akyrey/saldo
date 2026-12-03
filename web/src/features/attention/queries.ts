import { queryOptions } from "@tanstack/react-query";
import { api, call } from "@/api/client";
import type { components } from "@/api/schema";
import { scopeParam, type Scope } from "@/features/shared/scope";

export type Attention = components["schemas"]["AttentionView"];

/** What needs a decision; refreshed by live events under `["attention"]`. */
export function attentionQuery(scope?: Scope) {
  return queryOptions({
    queryKey: ["attention", scopeParam(scope) ?? "household"],
    queryFn: async () =>
      (
        await call(
          api.GET("/api/v1/attention", { params: { query: { scope: scopeParam(scope) } } }),
        )
      ).data,
  });
}

/** The badge text: nothing at zero, "99+" past 99 so it stays small. */
export function badgeText(total: number): string | null {
  if (total <= 0) return null;
  return total > 99 ? "99+" : String(total);
}
