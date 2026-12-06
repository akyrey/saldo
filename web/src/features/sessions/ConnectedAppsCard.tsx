import { queryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { api, call } from "@/api/client";
import { errorMessage } from "@/api/errors";
import type { components } from "@/api/schema";
import { confirmDialog } from "@/components/confirm-dialog";
import { QueryState } from "@/components/QueryState";
import { Alert } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

type Grant = components["schemas"]["GrantView"];

const GRANTS_KEY = ["oauth-grants"];

const grantsQuery = queryOptions({
  queryKey: GRANTS_KEY,
  queryFn: async (): Promise<Grant[]> => (await call(api.GET("/api/v1/oauth/grants"))).data,
});

function when(timestamp: string): string {
  return new Date(timestamp).toLocaleString();
}

/** Apps connected through "Log in with Saldo" (claude.ai connectors, docs/MCP.md). */
export function ConnectedAppsCard() {
  const grants = useQuery(grantsQuery);
  return (
    <Card>
      <CardHeader>
        <CardTitle>Connected apps</CardTitle>
        <CardDescription>
          AI assistants you allowed to read your data, such as a claude.ai connector. Disconnect one
          and it loses access at once.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <QueryState isPending={grants.isPending} error={grants.error} />
        {grants.data?.length === 0 ? (
          <p className="text-sm text-muted-foreground">No apps connected.</p>
        ) : null}
        {grants.data?.map((grant) => (
          <GrantRow key={grant.id} grant={grant} />
        ))}
      </CardContent>
    </Card>
  );
}

function GrantRow({ grant }: { grant: Grant }) {
  const queryClient = useQueryClient();
  const revoke = useMutation({
    mutationFn: () =>
      call(api.DELETE("/api/v1/oauth/grants/{id}", { params: { path: { id: grant.id } } })),
    onSuccess: () => queryClient.invalidateQueries({ queryKey: GRANTS_KEY }),
  });
  const lastUsed = grant.last_used_at ? `last used ${when(grant.last_used_at)}` : "not used yet";
  return (
    <div className="flex flex-wrap items-center gap-2 border-t pt-3" data-testid="grant">
      <span className="font-medium">{grant.client_name}</span>
      <span className="text-sm text-muted-foreground">
        connected {when(grant.created_at)} · {lastUsed}
      </span>
      <Button
        size="sm"
        variant="outline"
        className="ml-auto"
        disabled={revoke.isPending}
        onClick={async () => {
          if (await confirmDialog(`Disconnect ${grant.client_name}?`, "Disconnect"))
            revoke.mutate();
        }}
      >
        Disconnect
      </Button>
      {revoke.error ? <Alert>{errorMessage(revoke.error)}</Alert> : null}
    </div>
  );
}
