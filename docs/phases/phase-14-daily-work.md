# Phase 14: daily work (bulk edit, needs attention, MCP server)

Requested by the owner on 2026-12-03, who asked for it to be implemented. The decisions in section 4 are taken as proposed (not confirmed one by one); the owner may revisit them. `docs/ARCHITECTURE.md` sections 6, 7 and 10 gain the new endpoints in the same commits.

## 1. Goal

Cut the small chores of keeping the books:

- **Bulk edit**: select transactions in the list and set or clear their category or budget, add or remove tags, or delete them, in one step.
- **Needs attention**: one page, with a count in the navigation, listing what wants a decision: uncategorised transactions, overdue bills, statement imports left in draft, and accounts not reconciled for a while.
- **Ask questions**: an MCP server in Saldo, so an AI assistant (Claude Code, Claude Desktop) can answer questions like "how much did I spend on restaurants this year compared with last year?" from the owner's data.

## 2. Read first

- `CLAUDE.md`, `docs/STATUS.md`
- `docs/ARCHITECTURE.md` sections 6 (conventions, the Transactions row), 7 (auth: bearer tokens), 8.1 (events)
- Code: `crates/app/src/transactions/{mod.rs,input.rs}` (`replace_in`, `input_from_view`), `crates/app/src/transactions/list.rs`, `crates/app/src/reports/`, `crates/server/src/routes/transactions.rs`, `crates/server/src/auth.rs`, `web/src/features/transactions/`, `web/src/features/shell/nav.ts`

## 3. Prerequisites

Phases 0 to 13 are merged on `main`.

## 4. Decisions

1. **Bulk edit is two endpoints**, `POST /transactions/bulk-update` and `POST /transactions/bulk-delete`, each taking `group_ids` (1 to 200, no repeats). Every group is saved through `TransactionService::replace_in` / `delete_in`, in one database transaction: each group appends its own `transaction.updated` or `transaction.deleted` event, rules run as for an edit by hand, and one failing group rolls back all of them (422 naming `group_ids[n]`, or 404 for an unknown group).
2. **What bulk update changes**: `category_id` (an ID, or `null` to clear) on every split; `budget_id` (an ID or `null`) on withdrawal splits only, since only withdrawals take a budget (other splits are left alone, not refused); `add_tag_ids` and `remove_tag_ids` on every split. A field left out is kept. At least one change is required (422 on `changes`). A group whose splits would not change is not saved and appends no event; the response lists the changed groups and `unchanged` (the count left as they were).
3. **Needs attention** is one read-only endpoint, `GET /attention?scope=`, computed per request, with no new table or event:
   - `uncategorised`: the number of withdrawals and deposits without a category dated in the last 90 days up to today (household time), with `from`, so the web page links to the transaction list with that filter. Older history is left out on purpose: years of imported Firefly history would otherwise bury the recent ones.
   - `overdue_bills`: open bill periods due before today, oldest first.
   - `statement_drafts`: statement imports still in `draft`, oldest first.
   - `stale_reconciliations`: active asset and liability accounts reconciled at least once whose latest statement date is more than 45 days before today (accounts never reconciled are not listed, so nothing nags about accounts the owner does not reconcile).
   - `total`: the sum of the four counts, shown as a badge next to "Needs attention" in the navigation.
   - The scope applies to accounts (uncategorised transactions, drafts, reconciliations); bills belong to the household.
4. **The MCP server lives inside `saldo`**, at `POST /api/v1/mcp`, speaking MCP's Streamable HTTP transport without sessions or server-sent events (every request is answered with one JSON response; `GET` is 405). It is written by hand on top of Axum and `serde_json` (JSON-RPC 2.0: `initialize`, `ping`, `tools/list`, `tools/call`; notifications get 202), rather than with the `rmcp` crate, whose tool macros and generics would hide the protocol from a Rust learner. It is about 400 lines.
5. **MCP auth** is the existing bearer token: the owner creates a personal access token and gives it to the assistant (`claude mcp add --transport http saldo https://<host>/api/v1/mcp --header "Authorization: Bearer <token>"`). Cookie requests are refused (401), so a web page cannot use the owner's browser session to reach it.
6. **MCP tools are read-only** in this phase: `list_accounts`, `list_categories`, `list_tags`, `list_budgets`, `list_bills`, `search_transactions`, `spending_breakdown` (by category, tag or counterparty), `cash_flow`, `net_worth`, `budget_vs_actual`, `safe_to_spend`, `needs_attention`. Each returns JSON text (and the same value as `structuredContent`). Transactions are returned with account, category and tag names resolved, so the assistant needs fewer calls. IBANs, BICs and account numbers are never returned. Writing tools (creating transactions, rules) are out of scope until the owner has used the read-only ones.
7. **No new tables, migrations or events.** Nothing new to export.
8. **Access tokens in the web app** (added during implementation): the web app had no way to create a personal access token, and the owner logs in through OIDC with password login off, so the Sessions page gains an "Access tokens" card (create, shown once; list; revoke) over the existing `/auth/tokens` endpoints.

## 5. Scope

In scope: the app services, endpoints with OpenAPI (not for `/mcp`, which is not REST) and TS schema regeneration, the web selection mode and bulk bar on the transaction list, the Needs attention page and its badge, the MCP endpoint and tools, tests, docs.

Out of scope: quick capture on the phone, statements arriving by email (both answered to the owner as designs for a later phase), MCP write tools, MCP over stdio, OAuth for MCP (needed for claude.ai web connectors), editing descriptions, dates or accounts in bulk.

## 6. Work packages

One commit each.

1. **App, bulk edit**: `TransactionService::bulk_update(ctx, origin, BulkUpdate)` and `bulk_delete(ctx, origin, ids)` in `crates/app/src/transactions/bulk.rs`. Tests: category set and cleared, budget only on withdrawals, tags added and removed, unchanged groups skipped, one bad group rolls back all, other household's group is 404, events per group, limits.
2. **App, attention**: `AttentionService::summary(ctx, scope)` in `crates/app/src/attention.rs`. Tests per section, the 90-day and 45-day edges, scope, household isolation.
3. **Server**: the three REST endpoints, OpenAPI, `web/openapi.json` and `schema.d.ts`. Server tests for status codes and envelopes.
4. **Server, MCP**: `crates/server/src/mcp/{mod.rs,protocol.rs,tools.rs}`. Tests: initialize handshake, tools/list, each tool on a small household, errors (unknown method, unknown tool, bad arguments as `isError`), cookie refused, notifications 202.
5. **Web**: a "Select" mode on the transaction list (checkbox per group, select page), a bulk bar (category, budget, add tag, remove tag, delete with confirmation); the `/attention` page and its nav badge (refreshing on live events). Vitest for the models and components.
6. **Docs**: ARCHITECTURE.md, STATUS.md, `docs/MCP.md` (how to connect Claude Code and Claude Desktop).

## 7. Rust concepts to explain

- Hand-written JSON-RPC: `serde_json::Value` as a dynamic value (like a PHP array from `json_decode`, or Go's `map[string]any`), and `#[serde(untagged)]`-free parsing with `match` on method names.
- `HashSet` for "no repeats" checks.

## 8. Acceptance criteria

- `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test --workspace` pass; `npm run lint`, `npm run typecheck`, `npm test` pass in `web/`.
- Bulk update and delete work from the transaction list and are undoable only by editing again (no undo in this phase).
- `/attention` shows the four sections with links that open the right page, and the badge count matches.
- `claude mcp add --transport http …` against a local server lists the tools, and a question about spending is answered from the data.
