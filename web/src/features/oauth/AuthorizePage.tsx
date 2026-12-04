import { useMutation, useQuery } from "@tanstack/react-query";
import { useRouterState } from "@tanstack/react-router";
import { useState } from "react";
import { leaveTo } from "@/lib/leave";
import { api, call } from "@/api/client";
import { errorMessage, explain } from "@/api/errors";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { authorizeParams } from "./authorize-model";

/**
 * "Log in with Saldo": an MCP client such as a claude.ai connector asks to
 * read the household's data. The member allows or refuses; either way the
 * browser returns to the client.
 */
export function AuthorizePage() {
  const searchStr = useRouterState({ select: (s) => s.location.searchStr });
  const [params] = useState(() => authorizeParams(searchStr));
  const request = useQuery({
    queryKey: ["oauth-authorize", params],
    queryFn: async () =>
      (await call(api.GET("/api/v1/oauth/authorize", { params: { query: params } }))).data,
    retry: false,
  });
  const decide = useMutation({
    mutationFn: async (approve: boolean) =>
      (await call(api.POST("/api/v1/oauth/authorize", { body: { ...params, approve } }))).data,
    onSuccess: (answer) => leaveTo(answer.redirect_to),
  });

  if (request.isError) {
    return (
      <Card className="mx-auto max-w-md">
        <CardHeader>
          <CardTitle>This connection request cannot be used</CardTitle>
        </CardHeader>
        <CardContent>
          <Alert>{explain(request.error)}</Alert>
        </CardContent>
      </Card>
    );
  }
  if (!request.data) return <p className="text-center text-muted-foreground">Checking…</p>;
  const { client_name: client, redirect_host: host } = request.data;
  return (
    <Card className="mx-auto max-w-md" data-testid="oauth-consent">
      <CardHeader>
        <CardTitle>
          Connect {client} ({host}) to Saldo?
        </CardTitle>
        <CardDescription>
          After you choose, you go back to <strong className="text-foreground">{host}</strong>.
          Allow only if you started this from {host} yourself.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4 text-sm">
        <p>
          <strong>{client}</strong> will be able to <strong>read</strong> your accounts,
          transactions, budgets, bills and reports, and answer questions about them. It cannot
          change or delete anything.
        </p>
        <p className="text-muted-foreground">
          What it reads is sent to the assistant&apos;s provider as part of your conversations. You
          can disconnect it at any time under More › Sessions.
        </p>
        <div className="flex gap-2">
          <Button disabled={decide.isPending} onClick={() => decide.mutate(true)}>
            Allow
          </Button>
          <Button
            variant="outline"
            disabled={decide.isPending}
            onClick={() => decide.mutate(false)}
          >
            Deny
          </Button>
        </div>
        {decide.error ? <Alert>{errorMessage(decide.error)}</Alert> : null}
      </CardContent>
    </Card>
  );
}
