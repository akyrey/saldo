import { useQuery } from "@tanstack/react-query";
import { Ticket } from "lucide-react";
import { useState } from "react";
import { QueryState } from "@/components/QueryState";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { accountsQuery, type Account } from "@/features/accounts/queries";
import { voucherPlanQuery, type VoucherPlan } from "./queries";
import { VoucherPlanForm } from "./VoucherPlanForm";
import { valuesLabel } from "./voucher-model";

/**
 * An asset account's meal voucher plan. Without one, a single quiet button,
 * so ordinary accounts stay uncluttered.
 */
export function MealVoucherPanel({ account }: { account: Account }) {
  const plan = useQuery(voucherPlanQuery(account.id));
  const [editing, setEditing] = useState(false);
  if (plan.data === undefined) return <QueryState isPending={plan.isPending} error={plan.error} />;
  const done = () => setEditing(false);
  if (!plan.data && !editing) {
    return (
      <div className="mb-6">
        <Button variant="outline" size="sm" onClick={() => setEditing(true)}>
          <Ticket className="size-4" aria-hidden /> Set up meal vouchers
        </Button>
      </div>
    );
  }
  return (
    <Card className="mb-6" data-testid="meal-voucher-panel">
      <CardHeader className="flex-row flex-wrap items-baseline justify-between gap-2">
        <CardTitle className="flex items-center gap-2">
          <Ticket className="size-4" aria-hidden /> Meal vouchers
        </CardTitle>
        {plan.data && !editing ? (
          <Button variant="outline" size="sm" onClick={() => setEditing(true)}>
            Edit
          </Button>
        ) : null}
      </CardHeader>
      <CardContent className="flex flex-col gap-3 text-sm">
        {editing ? <VoucherPlanForm vouchers={account} plan={plan.data} onDone={done} /> : null}
        {plan.data && !editing ? <PlanSummary account={account} plan={plan.data} /> : null}
      </CardContent>
    </Card>
  );
}

function PlanSummary({ account, plan }: { account: Account; plan: VoucherPlan }) {
  const accounts = useQuery(accountsQuery());
  const rest = accounts.data?.find((a) => a.id === plan.remainder_account_id)?.name ?? "…";
  const cap = plan.max_per_payment ? `at most ${plan.max_per_payment} per payment, ` : "";
  return (
    <>
      <p data-testid="voucher-summary">
        New payments from {account.name} are split: vouchers of{" "}
        {valuesLabel(plan.face_values, plan.currency)} cover as much as they can ({cap}never more
        than the account holds), and {rest} pays the rest.
      </p>
      {plan.counts_vouchers ? (
        <p className="text-muted-foreground">
          Enter the price in {plan.currency} as the foreign amount; the amount becomes the number of
          vouchers used.
        </p>
      ) : null}
    </>
  );
}
