# Phase 15: quick capture and OAuth for MCP

Requested by the owner on 2026-12-04 after Phase 14 ("all three would be great", "could we add this?" for claude.ai). The decisions in section 4 are taken as proposed; the owner may revisit them. Email ingestion stays out (the owner wants to wait). Built on top of Phase 14 (branch `phase-14-daily-work`, not yet merged).

## 1. Goal

- **Quick capture**: log a purchase in seconds from the phone, three ways:
  1. a quick-add box in the app: type `4.50 caffè satispay`, check the proposal, save;
  2. an HTTP endpoint for iOS Shortcuts (or Android HTTP shortcuts), including the iPhone Wallet "Transaction" automation that runs on every card tap;
  3. sharing a receipt photo into Saldo (Android/desktop through the installed app's share target; iPhone through a Shortcut from the share sheet).
- **OAuth for MCP**: claude.ai custom connectors (web and phone) and other MCP clients can connect to `/api/v1/mcp` by logging in to Saldo and approving access, instead of pasting a token.

## 2. Read first

- `docs/phases/phase-14-daily-work.md`, `docs/MCP.md`
- `docs/ARCHITECTURE.md` sections 6 (Transactions row), 7 (auth)
- Code: `crates/app/src/transactions/mod.rs`, `crates/app/src/attachments/mod.rs`, `crates/app/src/statements/commit.rs` (`counterparty`), `crates/app/src/identity/sessions.rs`, `crates/server/src/auth.rs`, `crates/server/src/mcp/mod.rs`, `web/vite.config.ts`, `web/public/push-sw.js`

## 3. Prerequisites

Phase 14.

## 4. Decisions

### Quick capture

1. **The text grammar** is parsed in `saldo-core` (`capture.rs`, no I/O, today is a parameter):
   - The first word that reads as an amount is the amount: `4.50`, `4,50`, `€4,50`, `4,50€`, `EUR 4.50`, `1.234,56`, `1,234.56`. With both `.` and `,`, the last one is the decimal separator. With only one kind: used more than once, or once before exactly three digits, it separates thousands (`1.234` is 1234); once before one or two digits, it is the decimal separator. A leading `+` makes it income (a deposit); otherwise it is an expense (a withdrawal).
   - An optional date word: `today`/`oggi`, `yesterday`/`ieri`, `YYYY-MM-DD`, `DD/MM` or `DD/MM/YYYY` (a `DD/MM` after today means last year). Default today.
   - The other words are the payee and the account.
2. **Resolving** (`saldo-app`, `capture` module), in order:
   - **Account**: the request's `account_id`; else the request's `account` text (a Wallet card name) matched against active asset and liability accounts (exact name ignoring case, else the only account whose name contains the text or is contained in it); else one word of the text equal to an asset or liability account's name or its first word, when only one account fits (the word is then removed from the payee); else the source of the last transaction with the same payee; else 422 on `account`.
   - **Payee**: the remaining words. An expense account (revenue for income) with that name ignoring case; else the only one whose name contains the text or is contained in it (4 characters or more); else a new expense or revenue account with the typed name, created in the same database transaction.
   - **From the payee's last transaction** of the same kind: category, budget (withdrawals) and description. Without one, the description is the typed payee text and the category is empty (so it shows in Needs attention), unless a rule sets one: rules run as for any new transaction.
   - Currency: the account's.
   - Each split gets `meta.captured = "quick_capture"`.
3. **Endpoints** (OpenAPI documented, bearer token or cookie):
   - `POST /quick-capture/preview` with `{text}` or `{amount, payee}`, plus optional `account`, `account_id`, `date`: returns the proposal (kind, date, amount, currency, account, payee and whether it exists, category, budget, description) without saving; 422 naming the field that cannot be resolved.
   - `POST /quick-capture` with the same body plus optional overrides `category_id`, `budget_id`, `description`: saves and returns `201` with the transaction group.
   - `POST /quick-capture/with-photo`: the same fields as a multipart form plus `photo` (an image or PDF, the attachment limits), attached to the first split in the same database transaction.
   - Duplicates are left to the statement import, which already matches existing transactions when the bank line arrives.
4. **Web**: a `/capture` page (also a PWA shortcut, "Quick add", and a `+` button in the header): one text field with a live preview (debounced), account and category pickers to override, an optional photo (camera on phones), Save. The installed app is a **share target** for images and PDFs: the service worker receives the shared file, keeps it in Cache Storage and opens `/capture?shared=1`, which attaches it. iOS Safari has no share target; `docs/QUICK_CAPTURE.md` gives a Shortcut for the share sheet instead.
5. **Tokens for Shortcuts** are the existing personal access tokens (the Shortcut acts as the owner). No new token kind.

### OAuth for MCP

6. **Saldo becomes a small OAuth 2.1 authorization server for MCP only**, as the MCP authorization specification asks: authorization code with PKCE (S256 only), public clients (no client secret), refresh tokens rotated on every use, Dynamic Client Registration (RFC 7591), protected resource metadata (RFC 9728) and authorization server metadata (RFC 8414). Issuer: `SALDO_PUBLIC_URL`. No new dependency.
7. **Discovery**: a request to `/api/v1/mcp` without a valid token gets `401` with `WWW-Authenticate: Bearer resource_metadata="<public>/.well-known/oauth-protected-resource/api/v1/mcp", scope="mcp"`. The metadata is served at `/.well-known/oauth-protected-resource`, `/.well-known/oauth-protected-resource/api/v1/mcp` and `/.well-known/oauth-authorization-server`, with CORS open to any origin (no credentials) like the registration and token endpoints.
8. **Endpoints**: `POST /api/v1/oauth/register`, `POST /api/v1/oauth/token` (form-encoded, `authorization_code` and `refresh_token` grants, RFC 6749 error bodies, `Cache-Control: no-store`), the authorization page `/oauth/authorize` in the web app (login first if needed, then a consent screen naming the client and the host it returns to), backed by `GET /api/v1/oauth/authorize` (checks the request, returns what the consent screen shows) and `POST /api/v1/oauth/authorize` (cookie with CSRF check; returns the redirect URL with `code` and `state`, or with `error=access_denied`). Consent is asked every time.
9. **Redirect URIs**: `https` URLs, or `http` on a loopback host (`localhost`, `127.0.0.1`, `[::1]`) for desktop clients such as Claude Code; no fragments; exact match at authorization and token time. An unknown client or a mismatching redirect URI is shown on the page and never redirected to.
10. **Tokens**: random 256-bit strings, stored as SHA-256 only (like sessions). Access tokens last 1 hour; refresh tokens 60 days from their last use; codes 5 minutes, single use. A grant (one approved client for one member) holds its current access and refresh token hashes; refreshing replaces both. Only the MCP endpoint accepts OAuth access tokens (the REST API does not), which is the audience restriction. The `resource` parameter, when sent, must be the MCP URL (`<public>/api/v1/mcp`) or the public URL itself; the only scope is `mcp` (read-only tools).
11. **Storage**: a migration adds `oauth_clients` (anonymous registrations: name, redirect URIs), `oauth_codes` and `oauth_grants`. Registrations are capped at 100 and limited to 10 per IP every 15 minutes; a client without a connection (never approved, or disconnected) unused for an hour is deleted when a new one arrives, and so are expired grants (changed after review from "never used for 24 hours"). No events: like sessions, this is authentication state, not household data, and is not exported.
12. **Managing**: the Sessions page gains "Connected apps": each grant with its client name, when it was approved and last used, and a Disconnect button (`GET /api/v1/oauth/grants`, `DELETE /api/v1/oauth/grants/{id}`).
13. **Reachability**: claude.ai connects from Anthropic's servers, so Saldo must be reachable from the internet over HTTPS for it. Documented in `docs/MCP.md`.

## 5. Scope

In scope: the core parser, the capture service and endpoints, the `/capture` page, PWA shortcut and share target, the OAuth server, consent page, connected apps card, tests, `docs/QUICK_CAPTURE.md`, `docs/MCP.md`, ARCHITECTURE and STATUS.

Out of scope: email ingestion, OCR of receipts, an offline capture queue, MCP write tools, OIDC discovery (`openid-configuration`), Client ID Metadata Documents, token introspection and revocation endpoints (disconnecting in Saldo revokes).

## 6. Work packages

One commit each.

1. **Core**: `capture.rs` parser. Tests for every amount and date form.
2. **App, capture**: `CaptureService::{preview, capture}` with photo. Tests: account by word, by card name, by history; payee found, fuzzy, created; category copied; income; errors.
3. **Server, capture**: the three endpoints, OpenAPI, TS schema.
4. **Web, capture**: `/capture`, header button, PWA shortcut, share target and service worker.
5. **App, OAuth**: migration, `IdentityService` OAuth methods. Tests: registration limits, code exchange with PKCE, wrong verifier, reuse, refresh rotation, expiry, removed member, revoke.
6. **Server, OAuth**: metadata, register, authorize, token, grants, MCP `WWW-Authenticate`. Tests for the full flow over HTTP.
7. **Web, OAuth**: consent page, connected apps card.
8. **Docs**.

## 7. Rust concepts to explain

- `axum::Form` (like `$request->input()` on a form post) and choosing JSON or multipart by route.
- `Option::or_else` chains for "first match wins" resolution.

## 8. Acceptance criteria

- `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace`, `npm run lint`, `npm run typecheck`, `npm test` pass.
- `curl -H "Authorization: Bearer <token>" -d '{"text":"4.50 caffè satispay"}' …/quick-capture` books a withdrawal from the Satispay account with the payee's usual category.
- An MCP client with no token discovers the authorization server, registers, logs in through the consent page, receives tokens and lists the tools; refreshing works; disconnecting in Saldo locks it out.
