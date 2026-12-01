import { queryOptions } from "@tanstack/react-query";
import { api, call } from "@/api/client";
import { ApiError } from "@/api/errors";
import type { components } from "@/api/schema";

export type VoucherPlan = components["schemas"]["VoucherPlanView"];

/** The account's meal voucher plan, or `null` when it has none (a 404). */
export function voucherPlanQuery(accountId: string) {
  return queryOptions({
    queryKey: ["meal-vouchers", "plan", accountId],
    queryFn: async (): Promise<VoucherPlan | null> => {
      try {
        const path = { id: accountId };
        return (await call(api.GET("/api/v1/accounts/{id}/meal-vouchers", { params: { path } })))
          .data;
      } catch (error) {
        if (error instanceof ApiError && error.status === 404) return null;
        throw error;
      }
    },
  });
}
