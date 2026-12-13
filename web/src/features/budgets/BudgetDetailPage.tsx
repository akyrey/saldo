import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate, useParams, useSearch } from "@tanstack/react-router";
import { Trash2 } from "lucide-react";
import { useState } from "react";
import { api, call } from "@/api/client";
import { errorMessage, fieldErrors } from "@/api/errors";
import { confirmDialog } from "@/components/confirm-dialog";
import { PageHeader } from "@/components/PageHeader";
import { QueryState } from "@/components/QueryState";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { todayIso } from "@/lib/dates";
import { BudgetFormFields } from "./BudgetFormFields";
import { chooseLimit, EMPTY_BUDGET_FORM, toBudgetRequest, type BudgetForm } from "./budget-model";
import { LimitEditor } from "./LimitEditor";
import { LimitTransactions } from "./LimitTransactions";
import { budgetQuery, limitsQuery, type Budget } from "./queries";

function formOf(budget: Budget): BudgetForm {
  return {
    ...EMPTY_BUDGET_FORM,
    name: budget.name,
    active: budget.active,
    notes: budget.notes ?? "",
    autoType: budget.auto_budget?.type ?? "",
    autoPeriod: budget.auto_budget?.period ?? "monthly",
    autoAmount: budget.auto_budget?.amount ?? "",
    carry: budget.carry,
  };
}

function BudgetSettings({ budget }: { budget: Budget }) {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const [form, setForm] = useState(() => formOf(budget));
  const save = useMutation({
    mutationFn: () =>
      call(
        api.PATCH("/api/v1/budgets/{id}", {
          params: { path: { id: budget.id } },
          body: toBudgetRequest(form),
        }),
      ),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["budgets"] });
      await navigate({ to: "/budgets" });
    },
  });
  const remove = useMutation({
    mutationFn: () =>
      call(api.DELETE("/api/v1/budgets/{id}", { params: { path: { id: budget.id } } })),
    onSuccess: async () => {
      await queryClient.invalidateQueries({ queryKey: ["budgets"] });
      void navigate({ to: "/budgets" });
    },
  });
  const errors = fieldErrors(save.error);
  const error =
    (save.error && Object.keys(errors).length === 0 ? save.error : null) ?? remove.error;
  return (
    <form
      aria-label="Budget settings"
      className="mb-6 flex flex-col gap-3 rounded-lg border p-3 sm:p-4"
      onSubmit={(event) => {
        event.preventDefault();
        save.mutate();
      }}
    >
      <BudgetFormFields
        form={form}
        errors={errors}
        onChange={(changes) => setForm((f) => ({ ...f, ...changes }))}
      />
      {error ? <Alert>{errorMessage(error)}</Alert> : null}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={save.isPending}>
          Save budget
        </Button>
        <Button
          type="button"
          variant="outline"
          disabled={remove.isPending}
          onClick={async () => {
            const question = `Delete ${budget.name}? Its transactions keep no budget.`;
            if (await confirmDialog(question, "Delete")) {
              remove.mutate();
            }
          }}
        >
          <Trash2 /> Delete
        </Button>
      </div>
    </form>
  );
}

/** The transactions of the limit the URL names, or of the current one. */
function BudgetTransactions({ budgetId }: { budgetId: string }) {
  const search = useSearch({ from: "/app/budgets/$budgetId" });
  const navigate = useNavigate({ from: "/budgets/$budgetId" });
  // The same query as the limit editor's, so React Query asks only once.
  const limits = useQuery(limitsQuery(budgetId));
  const limit = chooseLimit(limits.data ?? [], search.limit, todayIso());
  if (!limits.data || !limit) return null;
  return (
    <LimitTransactions
      budgetId={budgetId}
      limits={limits.data}
      limit={limit}
      page={search.page}
      onLimit={(id) => void navigate({ search: { limit: id }, replace: true })}
      onPage={(next) =>
        void navigate({ search: (prev) => ({ ...prev, page: next > 1 ? next : undefined }) })
      }
    />
  );
}

/** One budget: its settings, its limits and the current limit's transactions. */
export function BudgetDetailPage() {
  const { budgetId } = useParams({ from: "/app/budgets/$budgetId" });
  const budget = useQuery(budgetQuery(budgetId));
  return (
    <div>
      <PageHeader
        title={budget.data?.name ?? "Budget"}
        actions={
          <Button variant="outline" asChild>
            <Link to="/budgets">All budgets</Link>
          </Button>
        }
      />
      <QueryState isPending={budget.isPending} error={budget.error} />
      {budget.data ? (
        <>
          <BudgetSettings key={budget.data.updated_at} budget={budget.data} />
          <LimitEditor budgetId={budget.data.id} />
          <BudgetTransactions budgetId={budget.data.id} />
        </>
      ) : null}
    </div>
  );
}
