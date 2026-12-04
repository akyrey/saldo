import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link, useSearch } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { api, call } from "@/api/client";
import type { components } from "@/api/schema";
import { errorMessage, explain } from "@/api/errors";
import { Field } from "@/components/Field";
import { PageHeader } from "@/components/PageHeader";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { NativeSelect } from "@/components/ui/native-select";
import { accountsQuery } from "@/features/accounts/queries";
import { categoriesQuery } from "@/features/categories/queries";
import {
  bookedSummary,
  captureForm,
  captureRequest,
  NO_CHOICES,
  takeShared,
  type CaptureChoices,
  type CaptureProposal,
  type CaptureRequest,
} from "./capture-model";

/** How long typing must pause before the proposal is asked for. */
const PREVIEW_DELAY_MS = 300;

/** Everything a new transaction touches on screen. */
const AFFECTED = [
  ["transactions"],
  ["balances"],
  ["accounts"],
  ["budgets"],
  ["reports"],
  ["attention"],
];

function useDebounced<T>(value: T, delay: number): T {
  const [debounced, setDebounced] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => setDebounced(value), delay);
    return () => clearTimeout(timer);
  }, [value, delay]);
  return debounced;
}

async function save(request: CaptureRequest, photo: File | null) {
  if (!photo) return (await call(api.POST("/api/v1/quick-capture", { body: request }))).data;
  // openapi-fetch sends FormData as it is; the schema types the form as an object.
  const body = captureForm(request, photo) as unknown as components["schemas"]["CaptureForm"];
  return (await call(api.POST("/api/v1/quick-capture/with-photo", { body }))).data;
}

/** Quick add: one line such as "4.50 caffè satispay", checked, then saved. */
export function CapturePage() {
  const { shared } = useSearch({ from: "/app/capture" });
  const queryClient = useQueryClient();
  const [text, setText] = useState("");
  const [choices, setChoices] = useState<CaptureChoices>(NO_CHOICES);
  const [photo, setPhoto] = useState<File | null>(null);
  const [photoKey, setPhotoKey] = useState(0);
  const [booked, setBooked] = useState<{ summary: string; groupId: string } | null>(null);
  const accounts = useQuery(accountsQuery());
  const categories = useQuery(categoriesQuery);
  const own = (accounts.data ?? []).filter(
    (a) => a.active && (a.type === "asset" || a.type === "liability"),
  );

  useEffect(() => {
    if (shared !== "1") return;
    takeShared()
      .then((found) => {
        if (found.photo) setPhoto(found.photo);
        if (found.text) setText((current) => current || found.text);
      })
      .catch(() => undefined);
  }, [shared]);

  const request = captureRequest(useDebounced(text, PREVIEW_DELAY_MS), choices);
  const preview = useQuery({
    queryKey: ["capture-preview", request.text, request.account_id ?? ""],
    queryFn: async () =>
      (
        await call(
          api.POST("/api/v1/quick-capture/preview", {
            body: { text: request.text, account_id: request.account_id },
          }),
        )
      ).data,
    enabled: (request.text ?? "") !== "",
    retry: false,
  });

  const saving = useMutation({
    mutationFn: () => save(captureRequest(text, choices), photo),
    onSuccess: async (group) => {
      const proposal = preview.data;
      setBooked({
        summary: proposal ? bookedSummary(proposal) : "Saved",
        groupId: group.id,
      });
      setText("");
      setChoices(NO_CHOICES);
      setPhoto(null);
      setPhotoKey((k) => k + 1);
      await Promise.all(AFFECTED.map((queryKey) => queryClient.invalidateQueries({ queryKey })));
    },
  });

  const ready = text.trim() !== "" && preview.isSuccess && request.text === text.trim();
  return (
    <div className="mx-auto max-w-xl">
      <PageHeader title="Quick add" />
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (ready && !saving.isPending) saving.mutate();
        }}
      >
        <Field
          id="capture-text"
          label="Amount, payee and account"
          error={preview.isError ? explain(preview.error) : undefined}
        >
          <Input
            id="capture-text"
            autoFocus
            autoComplete="off"
            enterKeyHint="done"
            placeholder="4.50 caffè satispay"
            value={text}
            aria-invalid={preview.isError}
            aria-describedby={preview.isError ? "capture-text-error" : undefined}
            onChange={(e) => {
              setText(e.target.value);
              setBooked(null);
            }}
          />
        </Field>
        <p className="-mt-2 text-xs text-muted-foreground">
          Add “ieri” or a date like 30/11 for another day, and “+” before the amount for income.
        </p>
        {preview.data ? <Proposal proposal={preview.data} /> : null}
        <div className="grid gap-4 sm:grid-cols-2">
          <Field id="capture-account" label="Account">
            <NativeSelect
              id="capture-account"
              value={choices.accountId}
              onChange={(e) => setChoices({ ...choices, accountId: e.target.value })}
            >
              <option value="">As proposed</option>
              {own.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </NativeSelect>
          </Field>
          <Field id="capture-category" label="Category">
            <NativeSelect
              id="capture-category"
              value={choices.categoryId}
              onChange={(e) => setChoices({ ...choices, categoryId: e.target.value })}
            >
              <option value="">As proposed</option>
              {(categories.data ?? []).map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </NativeSelect>
          </Field>
        </div>
        <Field id="capture-description" label="Description (optional)">
          <Input
            id="capture-description"
            placeholder={preview.data?.description ?? ""}
            value={choices.description}
            onChange={(e) => setChoices({ ...choices, description: e.target.value })}
          />
        </Field>
        <Field id="capture-photo" label="Receipt (optional)">
          <Input
            key={photoKey}
            id="capture-photo"
            type="file"
            accept="image/*,application/pdf"
            onChange={(e) => setPhoto(e.target.files?.[0] ?? null)}
          />
          {photo ? (
            <p className="text-xs text-muted-foreground" data-testid="capture-photo-name">
              {photo.name}
            </p>
          ) : null}
        </Field>
        <Button type="submit" disabled={!ready || saving.isPending}>
          {saving.isPending ? "Saving…" : "Save"}
        </Button>
        {saving.isError ? (
          <p role="alert" className="text-sm text-destructive">
            {errorMessage(saving.error)}
          </p>
        ) : null}
        {booked ? (
          <p role="status" className="text-sm">
            Saved: {booked.summary}.{" "}
            <Link
              to="/transactions/$groupId/edit"
              params={{ groupId: booked.groupId }}
              className="font-medium text-primary hover:underline"
            >
              Edit
            </Link>
          </p>
        ) : null}
      </form>
    </div>
  );
}

function Proposal({ proposal }: { proposal: CaptureProposal }) {
  const income = proposal.kind === "deposit";
  return (
    <Card data-testid="capture-proposal">
      <CardContent className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 py-3 text-sm">
        <span className="text-muted-foreground">{income ? "Income" : "Expense"}</span>
        <span className="font-medium tabular-nums">
          {proposal.amount} {proposal.currency} · {proposal.date}
        </span>
        <span className="text-muted-foreground">{income ? "Into" : "From"}</span>
        <span>{proposal.account.name}</span>
        <span className="text-muted-foreground">{income ? "Payer" : "Payee"}</span>
        <span>
          {proposal.payee.name}
          {proposal.payee.id ? null : (
            <span className="ml-1 text-xs text-muted-foreground">(new)</span>
          )}
        </span>
        <span className="text-muted-foreground">Category</span>
        <span>{proposal.category?.name ?? "None"}</span>
      </CardContent>
    </Card>
  );
}
