# Asking an AI assistant about your money (MCP)

Saldo has a built-in [Model Context Protocol](https://modelcontextprotocol.io) server at `/api/v1/mcp`. Connect an assistant such as Claude Code or Claude Desktop to it and ask questions in plain language:

- "How much did I spend on restaurants this year compared with last year?"
- "What were my five biggest expenses in November?"
- "Which payees did I pay most often at the supermarket?"
- "How much can I still spend this month?"
- "Is anything waiting for my attention?"

The assistant answers by calling Saldo's tools. **Every tool only reads**: it cannot create, change or delete anything.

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

### claude.ai (web and phone)

Custom connectors on claude.ai need OAuth, which Saldo does not offer yet. Use Claude Code or Claude Desktop.

## 3. What the assistant sees

| Tool | Answers |
|---|---|
| `household_info` | Today's date (household time zone), household name, primary currency |
| `needs_attention` | Uncategorised transactions (90 days), overdue bills, statement drafts, accounts not reconciled for 45 days |
| `list_accounts` | Accounts and balances (own accounts by default; `type` or `q` for payees and payers) |
| `list_categories`, `list_tags`, `list_budgets`, `list_bills` | Names and IDs, to filter the other tools |
| `search_transactions` | Transactions with every filter of the transaction list, names filled in |
| `spending_breakdown` | Totals per category, tag or counterparty over a span |
| `cash_flow` | Income, expenses, net and savings rate per interval |
| `net_worth` | Net worth over time |
| `budget_vs_actual` | Budgeted and spent per budget |
| `year_over_year` | Monthly totals of several years side by side |
| `safe_to_spend` | What is left to spend this month, with the breakdown |

Account numbers (IBAN, BIC) are never returned. Everything else the tools return (descriptions, notes, amounts) is sent to the assistant's provider as part of the conversation, like anything you paste into a chat.

## 4. Protocol details

JSON-RPC 2.0 over MCP's Streamable HTTP transport, in its simplest form: no sessions and no server-sent events, so each `POST` gets one JSON response. Protocol versions `2025-06-18`, `2025-03-26` and `2024-11-05`. `GET` answers 405. The code is in `crates/server/src/mcp/`.

```sh
curl -s https://saldo.example.com/api/v1/mcp \
  -H "Authorization: Bearer <token>" -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"household_info","arguments":{}}}'
```
