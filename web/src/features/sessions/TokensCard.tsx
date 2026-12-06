import { queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState, type FormEvent } from "react";
import { api, call } from "@/api/client";
import { errorMessage } from "@/api/errors";
import type { components } from "@/api/schema";
import { confirmDialog } from "@/components/confirm-dialog";
import { QueryState } from "@/components/QueryState";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";

type Token = components["schemas"]["TokenView"];

const TOKENS_KEY = ["auth-tokens"];

const tokensQuery = queryOptions({
  queryKey: TOKENS_KEY,
  queryFn: async (): Promise<Token[]> => (await call(api.GET("/api/v1/auth/tokens"))).data,
});

function when(timestamp: string): string {
  return new Date(timestamp).toLocaleString();
}

/**
 * Personal access tokens for scripts and AI assistants (docs/MCP.md). A new
 * token is shown once, right after it is created.
 */
export function TokensCard() {
  const queryClient = useQueryClient();
  const tokens = useQuery(tokensQuery);
  const [name, setName] = useState("");
  const create = useMutation({
    mutationFn: async (tokenName: string) =>
      (await call(api.POST("/api/v1/auth/tokens", { body: { name: tokenName } }))).data,
    onSuccess: async () => {
      setName("");
      await queryClient.invalidateQueries({ queryKey: TOKENS_KEY });
    },
  });
  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (name.trim()) create.mutate(name.trim());
  };
  return (
    <Card>
      <CardHeader>
        <CardTitle>Access tokens</CardTitle>
        <CardDescription>
          For scripts and AI assistants (the MCP server at /api/v1/mcp). A token acts as you until
          you revoke it.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <form onSubmit={onSubmit} className="flex flex-wrap gap-2">
          <Input
            aria-label="Token name"
            placeholder="Name, such as claude"
            value={name}
            onChange={(e) => setName(e.target.value)}
            className="max-w-64"
          />
          <Button type="submit" disabled={create.isPending || !name.trim()}>
            Create token
          </Button>
        </form>
        {create.data ? (
          <div role="status" className="flex flex-col gap-1 rounded-md border p-3 text-sm">
            <span>Copy it now: it will not be shown again.</span>
            <code data-testid="new-token" className="break-all select-all">
              {create.data.token}
            </code>
          </div>
        ) : null}
        {create.error ? <Alert>{errorMessage(create.error)}</Alert> : null}
        <QueryState isPending={tokens.isPending} error={tokens.error} />
        {tokens.data?.map((token) => (
          <TokenRow key={token.id} token={token} />
        ))}
      </CardContent>
    </Card>
  );
}

function TokenRow({ token }: { token: Token }) {
  const queryClient = useQueryClient();
  const revoke = useMutation({
    mutationFn: () =>
      call(api.DELETE("/api/v1/auth/tokens/{id}", { params: { path: { id: token.id } } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: TOKENS_KEY }),
  });
  const lastUsed = token.last_used_at ? `last used ${when(token.last_used_at)}` : "never used";
  return (
    <div className="flex flex-wrap items-center gap-2 border-t pt-3" data-testid="token">
      <span className="font-medium">{token.name ?? "Unnamed"}</span>
      <span className="text-sm text-muted-foreground">
        created {when(token.created_at)} · {lastUsed}
      </span>
      <Button
        size="sm"
        variant="outline"
        className="ml-auto"
        disabled={revoke.isPending}
        onClick={async () => {
          if (await confirmDialog(`Revoke the token ${token.name ?? ""}?`, "Revoke"))
            revoke.mutate();
        }}
      >
        Revoke
      </Button>
      {revoke.error ? <Alert>{errorMessage(revoke.error)}</Alert> : null}
    </div>
  );
}
