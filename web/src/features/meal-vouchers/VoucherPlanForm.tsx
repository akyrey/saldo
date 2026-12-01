import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { api, call } from "@/api/client";
import { errorMessage, fieldErrors } from "@/api/errors";
import { Field } from "@/components/Field";
import { errorProps } from "@/components/field-props";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect } from "@/components/ui/native-select";
import { accountsQuery, type Account } from "@/features/accounts/queries";
import type { VoucherPlan } from "./queries";
import { faceValuesText, parseFaceValues, restAccounts } from "./voucher-model";

interface VoucherPlanFormProps {
  vouchers: Account;
  plan: VoucherPlan | null;
  onDone: () => void;
}

/** Creates or changes a meal voucher plan: values, rest account, cap per payment. */
export function VoucherPlanForm({ vouchers, plan, onDone }: VoucherPlanFormProps) {
  const accounts = useQuery(accountsQuery());
  const queryClient = useQueryClient();
  const [values, setValues] = useState(plan ? faceValuesText(plan.face_values) : "");
  const [rest, setRest] = useState(plan?.remainder_account_id ?? "");
  const [max, setMax] = useState(plan?.max_per_payment ? String(plan.max_per_payment) : "");
  const [confirmRemove, setConfirmRemove] = useState(false);
  const finish = async () => {
    await queryClient.invalidateQueries({ queryKey: ["meal-vouchers"] });
    onDone();
  };
  const save = useMutation({
    mutationFn: () =>
      call(
        api.PUT("/api/v1/accounts/{id}/meal-vouchers", {
          params: { path: { id: vouchers.id } },
          body: {
            face_values: parseFaceValues(values),
            remainder_account_id: rest,
            max_per_payment: max.trim() === "" ? null : Number(max),
          },
        }),
      ),
    onSuccess: finish,
  });
  const remove = useMutation({
    mutationFn: () =>
      call(
        api.DELETE("/api/v1/accounts/{id}/meal-vouchers", {
          params: { path: { id: vouchers.id } },
        }),
      ),
    onSuccess: finish,
  });
  const errors = fieldErrors(save.error);
  const choices = restAccounts(accounts.data ?? [], vouchers);

  return (
    <form
      aria-label="Meal voucher plan"
      className="grid gap-3 sm:grid-cols-3"
      onSubmit={(event) => {
        event.preventDefault();
        save.mutate();
      }}
    >
      <Field id="voucher-values" label="Voucher values" error={errors.face_values}>
        <Input
          id="voucher-values"
          inputMode="decimal"
          required
          placeholder="8 10"
          value={values}
          onChange={(e) => setValues(e.target.value)}
          {...errorProps("voucher-values", errors.face_values)}
        />
      </Field>
      <Field id="voucher-rest" label="Rest paid from" error={errors.remainder_account_id}>
        <NativeSelect
          id="voucher-rest"
          required
          value={rest}
          onChange={(e) => setRest(e.target.value)}
          {...errorProps("voucher-rest", errors.remainder_account_id)}
        >
          <option value="">Choose an account</option>
          {choices.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
            </option>
          ))}
        </NativeSelect>
      </Field>
      <Field id="voucher-max" label="Most vouchers per payment" error={errors.max_per_payment}>
        <Input
          id="voucher-max"
          type="number"
          min={1}
          placeholder="No limit"
          value={max}
          onChange={(e) => setMax(e.target.value)}
          {...errorProps("voucher-max", errors.max_per_payment)}
        />
      </Field>
      <p className="text-xs text-muted-foreground sm:col-span-3">
        Separate values with spaces, in the rest account&apos;s currency. A payment never uses more
        vouchers than the account holds.
      </p>
      {save.error && Object.keys(errors).length === 0 ? (
        <Alert className="sm:col-span-3">{errorMessage(save.error)}</Alert>
      ) : null}
      {remove.error ? <Alert className="sm:col-span-3">{errorMessage(remove.error)}</Alert> : null}
      <div className="flex flex-wrap gap-2 sm:col-span-3">
        <Button type="submit" size="sm" disabled={save.isPending}>
          {plan ? "Save" : "Set up meal vouchers"}
        </Button>
        <Button type="button" variant="ghost" size="sm" onClick={onDone}>
          Cancel
        </Button>
        {plan ? (
          <Button
            type="button"
            size="sm"
            variant={confirmRemove ? "destructive" : "outline"}
            disabled={remove.isPending}
            onClick={() => (confirmRemove ? remove.mutate() : setConfirmRemove(true))}
          >
            {confirmRemove ? "Stop splitting payments?" : "Remove"}
          </Button>
        ) : null}
      </div>
    </form>
  );
}
