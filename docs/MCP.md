# Asking an AI assistant about your money (MCP)

Saldo has a built-in [Model Context Protocol](https://modelcontextprotocol.io) server at `/api/v1/mcp`. Connect an assistant such as Claude Code or Claude Desktop to it and ask questions in plain language:

- "How much did I spend on restaurants this year compared with last year?"
- "What were my five biggest expenses in November?"
- "Which payees did I pay most often at the supermarket?"
- "How much can I still spend this month?"
- "Is anything waiting for my attention?"

The assistant answers by calling Saldo's tools. Most of them only read. A few change data, so you can also ask it to tidy up:

- "Merge the categories Supermarket and Groceries into Groceries."
- "Rename the tag `vacanze` to Holidays."
- "Put every Esselunga transaction from this year in Groceries and tag it `food`."

These act at once, as you, and appear in the event log like an edit in the web app. Saldo tells the assistant to confirm with you before calling them, and clients such as claude.ai ask for your approval on each one by default; keep that setting on.

There are two ways to let an assistant in:

- **Log in with Saldo (OAuth)**: claude.ai on the web and the phone apps, and any MCP client that supports OAuth. You approve the assistant on a Saldo page, and disconnect it in **More › Sessions › Connected apps**.
- **A personal access token**: Claude Code, Claude Desktop and scripts.

## claude.ai (web, iPhone and Android apps)

Saldo must be reachable from the internet over HTTPS, because claude.ai connects from Anthropic's servers and not from your device. A Saldo reachable only at home or over a VPN cannot be used this way: use Claude Code or Claude Desktop with a token instead.

1. On claude.ai open **Settings › Connectors › Add custom connector**.
2. Name it `Saldo` and enter the URL `https://saldo.example.com/api/v1/mcp`. Leave the advanced settings (client ID and secret) empty: claude.ai registers itself.
3. Press **Connect**. Saldo opens: log in if asked, check that the page names claude.ai, and press **Allow**.
4. In a chat, turn on the Saldo connector from the tools menu and ask your question.

The connector works on the phone apps as soon as it is added on the web. Its access token lasts one hour and claude.ai renews it on its own. Renewal stops working 60 days after its last use, or as soon as you press **Disconnect** in Saldo.

How it works: Saldo is its own small OAuth 2.1 authorization server, for this endpoint only. It offers discovery (`/.well-known/oauth-protected-resource` and `/.well-known/oauth-authorization-server`), Dynamic Client Registration (`POST /api/v1/oauth/register`), authorization codes with PKCE (S256) approved on the page `/oauth/authorize`, and the token endpoint `POST /api/v1/oauth/token`, which rotates the refresh token on every use. These tokens work only on `/api/v1/mcp`. The rest of the API refuses them.

## 1. Create a token

In Saldo, open **More > Sessions**, type a name such as `claude` under **Access tokens** and press **Create token**. The token is shown once: copy it then. It acts as you, so keep it like a password and press **Revoke** when you stop using it. (Scripts can do the same with `POST /api/v1/auth/tokens` and `DELETE /api/v1/auth/tokens/{id}`.)

The endpoint accepts only bearer tokens; your browser's login cookie does not work there.

## 2. Connect

### Claude Code

```sh
claude mcp add --transport http saldo https://saldo.example.com/api/v1/mcp \
  --header "Authorization: Bearer <token>"
```

Then ask, for example: `claude "Using saldo, how much did I spend on groceries in the last three months?"`.

### Claude Desktop

Claude Desktop starts local MCP servers from `claude_desktop_config.json`. Use the `mcp-remote` bridge (needs Node.js):

```json
{
  "mcpServers": {
    "saldo": {
      "command": "npx",
      "args": [
        "-y", "mcp-remote", "https://saldo.example.com/api/v1/mcp",
        "--header", "Authorization: Bearer ${SALDO_TOKEN}"
      ],
      "env": { "SALDO_TOKEN": "<token>" }
    }
  }
}
```

Claude Code can also use OAuth instead of a token: add the server without `--header`, then run `/mcp` in Claude Code and choose **Authenticate**. Saldo's consent page opens in the browser.

## 3. What the assistant sees

| Tool | Answers |
|---|---|
| `household_info` | Today's date (household time zone), household name, primary currency |
| `needs_attention` | Uncategorised transactions (90 days), overdue bills, statement drafts, accounts not reconciled for 45 days |
| `list_accounts` | Accounts and balances (own accounts by default; `type` or `q` for payees and payers) |
| `list_categories`, `list_tags`, `list_budgets`, `list_bills` | Names and IDs, to filter the other tools |
| `search_transactions` | Transactions with every filter of the transaction list, names filled in |
| `spending_breakdown` | Totals per category, tag or counterparty over a span; `filter` narrows it like `search_transactions` |
| `cash_flow` | Income, expenses, net and savings rate per interval; `filter` narrows it like `search_transactions` |
| `net_worth` | Net worth over time |
| `budget_vs_actual` | Budgeted and spent per budget |
| `year_over_year` | Monthly totals of several years side by side |
| `safe_to_spend` | What is left to spend this month, with the breakdown |

Tools that change data:

| Tool | Does |
|---|---|
| `create_category`, `update_category` | Creates, renames or recolours a category, or changes its notes |
| `delete_category` | Deletes a category; its transactions become uncategorised |
| `merge_categories` | Moves every transaction, recurrence, template, rule and saved view from the source categories to the one kept, then deletes the sources |
| `create_tag`, `update_tag` | Creates or renames a tag, or changes its description |
| `delete_tag` | Deletes a tag and removes it from every transaction |
| `merge_tags` | Moves every use of the source tags to the one kept, then deletes the sources |
| `update_transactions` | Sets the category or budget, or adds or removes tags, on 1 to 200 transactions at once (the transaction list's bulk edit); rules run as for an edit by hand |

Nothing else can be changed: transactions cannot be created or deleted, and accounts, budgets, bills and rules are read-only.

Account numbers (IBAN, BIC) are never returned. Everything else the tools return (descriptions, notes, amounts) is sent to the assistant's provider as part of the conversation, like anything you paste into a chat.

## 4. Protocol details

JSON-RPC 2.0 over MCP's Streamable HTTP transport, in its simplest form: no sessions and no server-sent events, so each `POST` gets one JSON response. A request without a valid token gets 401 with `WWW-Authenticate: Bearer resource_metadata="…/.well-known/oauth-protected-resource/api/v1/mcp", scope="mcp"`. Protocol versions `2025-06-18`, `2025-03-26` and `2024-11-05`. `GET` answers 405. The code is in `crates/server/src/mcp/`.

```sh
curl -s https://saldo.example.com/api/v1/mcp \
  -H "Authorization: Bearer <token>" -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"household_info","arguments":{}}}'
```
