// The consent screen of "Log in with Saldo" (Phase 15): the client's
// request, read from the address bar exactly as the client wrote it.

/** The query of an authorization request (`GET /oauth/authorize`). */
export interface AuthorizeParams {
  response_type: string;
  client_id: string;
  redirect_uri: string;
  code_challenge: string;
  code_challenge_method: string;
  scope?: string;
  state?: string;
  resource?: string;
}

const FIELDS = [
  "response_type",
  "client_id",
  "redirect_uri",
  "code_challenge",
  "code_challenge_method",
  "scope",
  "state",
  "resource",
] as const;

/**
 * The OAuth parameters of a query string. Read from the raw string, not the
 * router's parsed search, which would turn a `state` like "123" into a number.
 */
export function authorizeParams(search: string): AuthorizeParams {
  const query = new URLSearchParams(search);
  const value = (name: (typeof FIELDS)[number]) => query.get(name) ?? "";
  const optional = (name: (typeof FIELDS)[number]) => query.get(name) ?? undefined;
  return {
    response_type: value("response_type"),
    client_id: value("client_id"),
    redirect_uri: value("redirect_uri"),
    code_challenge: value("code_challenge"),
    code_challenge_method: value("code_challenge_method"),
    scope: optional("scope"),
    state: optional("state"),
    resource: optional("resource"),
  };
}
