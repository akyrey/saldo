# Changelog

All notable changes to Saldo. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow [Semantic Versioning](https://semver.org/). Each version is the `vX.Y.Z` tag that releases the desktop app and the server image.

## [Unreleased]

## [0.33.0] - 2026-12-26

### Added

- The Sources page can search your Amazon and PayPal rows by item, shop, order ID or transaction code, and filter them by source, date and whether they are used. It pages through every row instead of stopping at the first 100, and each row shows its order or transaction code, its status and a link to the transaction it explains.

### Changed

- The Sources page lists the newest rows first. API: `GET /source-rows` does too, takes `q` and `matched`, and its rows have `group_id`.

## [0.32.0] - 2026-12-20

### Added

- Deposits can have a budget. When someone pays you back, for a lunch you covered for example, book the repayment on the lunch's budget: it gives back what the lunch spent, so money you lent no longer uses up the budget. A repayment that arrives in a later period counts in that period, so its spending can drop below zero and leave more than the full amount available (and carried over, when the budget carries leftovers).

### Changed

- API: `spent` on budget limits and in the budget-vs-actual report (also the MCP tool `budget_vs_actual`) is withdrawals minus deposits booked on the budget, and can be negative. A budget on a transfer, opening balance or reconciliation is still a 422.
## [0.31.0] - 2026-12-13

### Added

- A thin bar slides along the bottom of the header while a request takes longer than a moment, so a slow page or save no longer looks like nothing happened.
- The transaction list's Search button spins while results load, and the previous results stay dimmed until the new ones arrive.

## [0.30.0] - 2026-12-13

### Added

- A budget's page lists the transactions of its current limit, with a picker for its other limits and a link that opens the same list on the Transactions page.

### Security

- The email library lettre 0.11.26 fixes RUSTSEC-2026-0665 to RUSTSEC-2026-0669; serde and ecdsa move off yanked releases.

## [0.29.0] - 2026-12-13

### Changed

- The transaction list opens fast even right after a server update: it reads only the transactions on screen instead of the whole ledger. It no longer shows how many transactions match; the pager shows the page number with Previous and Next.
- API: `GET /transactions` returns `meta.has_more` instead of `meta.total`, and the MCP tool `search_transactions` returns `has_more` instead of `total`.

## [0.28.1] - 2026-12-13

### Fixed

- The transaction list and other pages that read many transactions stay fast after the first load: the server keeps more of the database in memory instead of reading it from disk on every request.

## [0.28.0] - 2026-12-13

### Added

- Reports: cash flow, savings rate, by category, by tag and by payee take the transaction list's filters (account, category, tag, budget, bill, search text, amount range, reconciled, attachments), kept in the URL. "Show transactions" lists what a filtered report counts, and the transaction list's new "Report" button opens its filters as a report.
- Reports: saved views. Save the report on screen (kind, filters, interval, and dates when picked) and reopen it from a chip above the report tabs.
- MCP: `cash_flow` and `spending_breakdown` take an optional `filter` with the `search_transactions` filters.
- Quick add copies the budget and tags of the earlier payment along with its category, shows them, and lets you change them before saving. With an account named, it copies from the last payment between that account and the payee.
- Quick add recognises an earlier payment's description: `12 spesa amazon` books to the payee of your last "Spesa Amazon" payment, with its account, category, budget and tags.

## [0.27.1] - 2026-12-09

### Added

- Piggy banks: delete one from its card. The money stays in the accounts.

## [0.27.0] - 2026-12-09

### Added

- Rules: delete a rule from its page.

### Changed

- Saving a rule or a budget goes back to the list.

## [0.26.0] - 2026-12-08

### Added

- Budgets: a limit warns when expenses booked on the budget are not counted because they have no amount in its currency, with a link to the transactions.

### Changed

- Budget vs actual: an expense with a foreign amount (a meal voucher with its euro value, for example) counts in the currency of the budget's limit, like on the budgets page. Without a limit or a budget it counts in the primary currency.

## [0.25.0] - 2026-12-08

### Changed

- Safe to spend no longer sets aside what budgets have left. Spending under a budget now counts in "Usual spending still to come", like any other. Update the desktop app together with the server: older apps cannot show the card.

### Fixed

- Recurring transactions: "Create today's transaction" now really replaces the next scheduled one. It only did so before the scheduler's first run of the day, so the scheduled transaction was still created, and counted twice in safe to spend and the forecast.
- Safe to spend and the forecast no longer count a scheduled date whose transaction was already created by hand.

## [0.24.3] - 2026-12-07

### Fixed

- Transaction lists: the line between days spans the full width in Safari and the macOS desktop app.

## [0.24.2] - 2026-12-07

### Fixed

- Transaction lists, "needs attention", balances, forecasts and budgets read far less from the database. On a server with slow storage, opening the transactions page could take over ten seconds.

## [0.24.1] - 2026-12-07

### Changed

- Transaction lists: a day's total now sits under the day's name, in grey, instead of in the amount column, where it looked like a transaction. A strong line separates days and a faint one separates transactions; the splits of one transaction have no lines between them.

## [0.24.0] - 2026-12-07

### Added

- Statement import: "Create like a transaction…" on a line copies an existing transaction's description, counterparty, category, budget, bill and tags. The line keeps its own date and amount. It lists the account's latest transactions; typing searches every account.

### Changed

- Statement import: the counterparty is a searchable field that can also create an account. The accounts in statement profiles are searchable too.

### Fixed

- Desktop app on macOS: questions such as "Save anyway?" on an archived account never appeared and counted as "no", so those transactions could not be saved. The same happened when deleting tags, categories, budgets, webhooks or several transactions, saving changes to a reconciled transaction, revoking tokens and disconnecting apps. Saldo now shows its own dialog.

## [0.23.0] - 2026-12-06

### Added

- Statement import: "Check again" next to "Existing transactions to check" updates that list after you link lines, commit, or add and delete transactions. It works on drafts and committed imports and changes no line. In a draft it also warns when a line set to create matches a transaction that now exists.
- Discarded and reverted statement imports can be deleted, from the import's page and from the account's list of imports.

### Fixed

- Statement import: when a bank line was booked as several splits (an Amazon charge split by item, or a line linked to a split transaction), a later file covering the same days no longer lists the other splits as "Not on the statement" or matches them to another line.

## [0.22.0] - 2026-12-06

### Added

- The tags and categories pages have a search box that filters the list as you type.
- Each tag and category has a button that opens the transactions list filtered by it.

### Changed

- Deleting a tag or a category asks for confirmation first, and says what happens to its transactions.

## [0.21.0] - 2026-12-06

### Changed

- Transactions on archived accounts can be saved: the editor warns that an account is archived and asks "Save anyway?". Archived accounts are marked in the transaction list with a dashed outline and an archive icon.

- "Usual spending still to come" now uses what a typical month costs: the higher of the median of the last 6 months and the median of the last 3, instead of 12- and 3-month averages. A single big payment in a category you rarely use (a vet bill, a dentist) no longer counts as usual spending every month.

## [0.20.0] - 2026-12-05

### Added

- Categories can be merged: "Merge into…" on the categories page moves every transaction, recurring transaction, template, rule and saved view of one category to another, then deletes it. The category you keep takes the other's notes and colour if it has none.
- The MCP server can make changes as well as answer questions: create, rename, delete and merge categories and tags, and set the category, budget or tags of up to 200 transactions at once. AI assistants such as claude.ai ask for your approval before each change by default. Transactions still cannot be created or deleted through MCP.

## [0.19.0] - 2026-12-05

### Added

- Safe to spend: a checkbox on "Usual spending still to come" leaves it out of the total (it stays listed, struck through). The choice is remembered on each device.

### Changed

- The categories under "Usual spending still to come" are collapsed; click "N categories" to see them.

## [0.18.0] - 2026-12-05

### Added

- Safe to spend this month has a "Usual spending still to come" row: per category, what you usually spend in a month (the higher of the last 12 months' and the last 3 months' averages) minus what you have spent so far, but never less than your usual daily pace for the days left. Bills, recurring transactions, repeating payments and spending under a budget are left out, since the other rows already count them.

## [0.17.0] - 2026-12-05

### Added

- Safe to spend this month has a "Likely payments (from past months)" row: payments that repeated in past months (the same ones subscription suggestions find) and are due again before the month ends, at their highest amount. Payments already covered by a bill, a recurring transaction or a transaction dated later this month are not counted twice.
- Needs attention lists the bills still due this month (from today to the month end), with a link to each. They do not count in the header badge, since they need no decision yet.

### Fixed

- "Create today's transaction" on a recurring transaction now stands in for the next scheduled one, which is no longer created as well; the page says which date it replaces. Creating it on a scheduled date, or twice on the same day, still creates only one.

## [0.16.2] - 2026-12-04

### Security

- Statement import reads spreadsheets with calamine 0.39, which fixes crashes and unbounded memory use on crafted `.xls`, `.xlsb` and `.ods` files (RUSTSEC-2026-0628).
- curve25519-dalek 5.1.0 (used by Log in with Authentik) fixes a calculation bug on processors with AVX-512 (RUSTSEC-2026-0620).

## [0.16.1] - 2026-12-04

### Changed

- Bulk edit's category, budget and tag pickers are searchable, like the ones in the transaction editor: type part of a name and pick it.
- Quick add's account and category fields are searchable too, and show what will be used when left empty.

## [0.16.0] - 2026-12-04

### Added

- Bulk edit: "Select" on the transaction list shows a checkbox per transaction and a bar to set or clear the category or budget, add or remove a tag, or delete the selected transactions at once (at most 200). Each change goes through the normal save, so rules run and every transaction keeps its own history.
- Needs attention: a button in the header, with a count badge, opens a page listing transactions of the last 90 days without a category, overdue bills, statement imports left in draft, and accounts not reconciled for 45 days, each with a link to fix it.
- Ask an AI assistant about your money: Saldo has a read-only MCP server at `/api/v1/mcp` for Claude Code and Claude Desktop. See `docs/MCP.md`.
- Access tokens: More > Sessions creates, lists and revokes personal access tokens (for scripts and the MCP server).
- Quick add: type `4.50 caffè satispay` and Saldo finds the account and payee and copies the category from your last payment to that payee. It is reached from the lightning button in the header or by long-pressing the installed app's icon, and can attach a photo of the receipt.
- Quick capture API for iPhone Shortcuts, including the Wallet automation that books every card payment as you tap. See `docs/QUICK_CAPTURE.md`.
- Share a receipt photo or PDF to the installed app on Android or desktop Chrome: quick add opens with it attached.
- claude.ai connectors (web and phone): Saldo's MCP server supports OAuth. Add `https://<your Saldo>/api/v1/mcp` as a custom connector and approve it in Saldo. Connected apps are listed under More > Sessions, where they can be disconnected. Saldo must be reachable from the internet for this.

### Changed

- The Household / Mine / member switch moved into the More menu ("Show"), so the header fits on one line on a phone. While it shows something other than the household, a chip in the header names it; tap the chip to go back to the household.

## [0.15.0] - 2026-12-01

### Added

- Meal vouchers: an asset account can have a voucher plan with the voucher values (such as 8.00 and 10.00), the account that pays the rest (such as Satispay) and an optional most vouchers per payment. Each new payment from the account is split on its own: the vouchers cover as much as they can, never more than the account holds, and the rest account pays the remainder in the same transaction. A voucher account kept in its own currency (such as `TKT`) counts vouchers: enter the price as the foreign amount. Set it up from "Set up meal vouchers" on the account's page. Imported and edited transactions are not split.
- Exports: the JSON export and the CSV zip include the voucher plans.

## [0.14.3] - 2026-11-29

### Added

- Statement import matches a card payment the bank books days later on the date written in its description (such as "Data 20/11/25 Ora 14.47"), not only on the booked date.
- The statement review has "Link to a transaction…" on every draft line: pick one of the account's transactions with the same amount within 30 days, or search by description at any amount.

## [0.14.2] - 2026-11-29

### Fixed

- Account balances on the accounts page and an account's page are now as of today, so transactions dated in the future (such as next month's credit card payment) no longer count yet.

### Added

- An account's page shows the balance after upcoming transactions under today's balance, when future-dated transactions change it.

## [0.14.1] - 2026-11-28

### Changed

- Statement import: a long line description shows in full on hover, and clicking it wraps the whole text in place (click again to shorten it). The same applies to the file preview and to the existing transactions to check.

## [0.14.0] - 2026-11-28

### Added

- Statement import: upload a bank or card statement (xlsx or CSV), review every line with its proposed match, and commit it. Importing the same or an overlapping file again creates nothing new, and a whole import can be undone. Presets for Widiba, Mediobanca and Satispay; other banks get a profile of their own, with a preview. The review checks that the statement adds up (opening balance plus lines equals closing balance) and offers "Reconcile now". Satispay meal vouchers become a split from their own account.
- Sources: upload Amazon order and PayPal exports, and newer ones whenever you like; only new rows are added. Bank lines they explain get the order's products or the merchant as description (the bank's text stays in the notes), and an Amazon charge can be split by item.
- Enrich from sources: an account page lists existing transactions that stored Amazon and PayPal rows explain, and accepting one books the better description.
- Exports: the JSON export and the CSV zip include statement profiles and the stored Amazon and PayPal rows, and snapshots include the stored export files.

## [0.13.0] - 2026-11-27

### Added

- Snapshots: with `SALDO_SNAPSHOT_DOWNLOAD=true`, the household owner can download the whole instance (database and attachment files) as a zip at `GET /api/v1/export/snapshot`, and `saldo restore <zip>` unpacks it into a fresh Saldo. The copy loses its sessions, API tokens, webhooks and notification channels, so it never reaches the original's endpoints. Only offered while the instance has a single household.

### Changed

- Transactions: clicking the selected saved view (or "Uncategorised") again deselects it and clears the filters.

### Fixed

- Transactions: an amount filter or a numbers-only search typed into the address bar (for example `?amount_min=100`) was ignored, and the saved view with those filters did not show as selected.

## [0.12.1] - 2026-11-27

### Changed

- Credit card plans: in the plan's first month, the purchases of the month before the plan are listed under "<Month>, before the plan" with "Count in this month", so a purchase billed with the first statement counts toward its budget and payment. "Move back" undoes it until that month's payment day.

### Security

- Updated the `url` crate to 2.5.9 (RUSTSEC-2026-0592).

## [0.12.0] - 2026-11-27

### Added

- Credit card plans: give a credit card account a monthly budget, the bank account that pays it and the payment day. The account page shows what is still available this month, the month's transactions and the settlement; the accounts list shows "… left of …" under the card's balance. Saldo books the settlement transfer from the bank account to the card on the payment day and keeps its amount in step with the month's spending until then. "Count in next month" moves a transaction to the next month's budget and settlement without changing its date, and "Move back" undoes it. The plans, budgets and moves are in the export.
- Notes on transactions, budgets, bills and accounts take several lines and support Markdown (lists, links, tables, task lists), with a preview while editing. Account notes are shown formatted on the account page.

## [0.11.0] - 2026-11-21

### Added

- Create an expense or revenue account while entering a transaction: type a new name in the destination or source account field and choose "Create expense account “…”" or "Create revenue account “…”". It takes the currency of your account on the other side, or the household's primary currency. Works in the recurrence editor too.

## [0.10.0] - 2026-11-20

### Added

- Sessions page under "More": every browser and desktop app you are logged in with, when each was last used, "Sign out" for one, and "Sign out everywhere else" (`GET /auth/sessions`, `DELETE /auth/sessions/{id}`, `POST /auth/sessions/revoke-others`). Personal access tokens are not affected.

### Changed

- A Web Push channel whose subscription no longer exists (the push service answers 404 or 410) is paused at once instead of being retried.

### Fixed

- Searching transactions or accounts for text with `%` or `_` matches those characters literally ("50%" no longer finds "500").

### Security

- Updated the email library (lettre 0.11.24: SMTP command injection, STARTTLS reply forgery, misrouted mail) and the bundled SQLite.
- Every response carries a Content-Security-Policy without inline scripts, `X-Frame-Options`, `X-Content-Type-Options` and `Referrer-Policy`, plus HSTS when the server's public URL is https.
- Requests that take longer than 120 seconds are answered with 408.

## [0.9.0] - 2026-11-20

### Added

- Bill history on a bill's page: a chart of every payment over the bill's whole duration, with the expected amount range, each due date marked paid, skipped, open, overdue or scheduled, and today; a summary (payments, total, average, lowest, highest); and the list of linked transactions, including those linked with "Mark paid" (`GET /bills/{id}/history`).

## [0.8.0] - 2026-11-20

### Added

- Dark mode: choose System, Light or Dark under "More" (remembered per device); the theme applies before the page appears, and the desktop title bar follows it.
- More transaction filters: amount range, budget, bill, reconciled and attachments, plus "No category" and "No budget" (`GET /transactions` takes `amount_min`, `amount_max`, `currency`, `has_attachments`, and `none` for `category_id` and `budget_id`).
- Saved views: save the current filters under a name and restore them from a chip above the transaction list; an "Uncategorised" chip is always there (`/saved-views`).
- Keyboard shortcuts and a command palette: ⌘K / Ctrl+K (or the search button) opens pages, actions, templates, saved views and accounts; `g` then `t`/`a`/`b`/`r`/`f` jumps between pages, `n` starts a transaction, `/` searches, `?` lists the shortcuts, and ⌘/Ctrl+Enter saves a form.
- More notifications, chosen per channel: a budget at 80% and 100%, the forecast going below zero in the next 30 days, large transactions (amount set by the owner), recurring transactions booked on their date, piggy bank and net worth goals reached, and a weekly digest on Monday mornings (`GET /notification-types`). Existing channels keep receiving bill reminders only.
- New reports: savings rate, year over year, by payee, and average monthly spending per category (also shown on the dashboard).
- Net worth goals, with progress, the monthly amount still needed and the projected date, managed on the net worth report and drawn on its chart (`/net-worth-goals`).
- "Safe to spend this month" on the dashboard: this month's income minus spending, bills, planned payments, what budgets have left, piggy bank targets and transfers to savings, with a per-day figure and its breakdown (`GET /reports/safe-to-spend`).

## [0.7.0] - 2026-11-17

### Added

- Reconciliation: "Reconcile" on an asset or liability account ticks its transactions off against a bank statement's date and closing balance, and can book a difference as a reconciliation transaction. The account page shows "Reconciled up to …" with the history; the latest reconciliation can be undone. `GET /transactions` takes `reconciled`.
- A Bill picker in the transaction and recurring transaction editors: a split can pay a bill, which marks the bill's matching period paid.

### Changed

- Changing a reconciled transaction's amount, date or accounts takes it out of its reconciliation; the editor asks first.

### Fixed

- Saving a transaction from the web app no longer clears its reconciled flag (`PUT /transactions/{id}` keeps it when the request leaves it out).

## [0.6.0] - 2026-11-17

### Added

- Budget carry-over for every budget, including hand-made limits: carry nothing, what is left, or what is left or overspent into the next limit. The carried amount is worked out when limits are read, so a late edit in an earlier month updates the later ones; progress bars show it next to the base amount.
- A cash-flow forecast (`GET /reports/forecast`, Forecast page, "Next 30 days" card on the dashboard): the balance projected up to two years ahead from transactions already entered with a later date, recurring transactions and bills, with the lowest point and a warning when it goes below zero.
- Subscription suggestions: repeating payments without a bill are listed on the bills page (`GET /subscription-candidates`) and can be added as a bill, which links the past payments, or dismissed.

### Changed

- The `rollover` auto-budget type is gone: existing rollover budgets become automatic limits with carry "what is left", and their limits go back to the base amount (the leftover used to be stored inside it). The Firefly importer maps rollover budgets the same way.
- Write transactions that skip `BEGIN IMMEDIATE` are now rejected by the linter.

## [0.5.0] - 2026-11-17

### Added

- Merging tags: "Merge into…" on the tags page, and a "Case duplicates" page that merges groups of tags whose names differ only in case in one go (`GET /tags/duplicates`, `POST /tags/merge`). The kept tag takes over the others' transactions, recurring transactions, templates, rules and attachments.

### Changed

- Tag names are unique ignoring case: creating or renaming to "Food" when "food" exists is refused. Existing duplicates stay until merged.
- The Firefly importer maps a tag to an existing tag of the same name in another case instead of creating a duplicate, and keeps a tag's Saldo spelling when the names differ only in case.

## [0.4.0] - 2026-11-16

### Added

- Search on the accounts page, across all account types (`GET /accounts?q=`).
- An on/off switch on each bill, recurring transaction, rule and rule group in its list.

### Changed

- The accounts page loads assets and liabilities at once; expense, revenue and equity accounts load only when their card is opened, 50 at a time with "Load more".
- Inactive bills, recurring transactions and rules are dimmed. Inactive bills and recurring transactions move to a folded "Inactive" section; inactive rules stay in place (their order is the order they run in), and an inactive rule group's rules start folded.

## [0.3.0] - 2026-11-16

### Added

- A group with several splits shows its total next to its title in the transaction list.

### Changed

- Transaction list on phones: no more sideways scrolling; the accounts sit under the description, and tapping a description opens it. "New from template" moved to the new-transaction page on phones.
- The list's filters fold behind a "Filters" button (with the number of active filters); search stays in view.
- Accounts in the list show as chips with an icon for their type.
- The transaction editor offers only accounts that fit: never an expense account as source or a revenue account as destination, only own accounts opposite an expense, revenue or equity account, and not the account already on the other side.

## [0.2.2] - 2026-11-16

### Fixed

- Write transactions begin with `BEGIN IMMEDIATE`, so two concurrent writes no longer fail with "database is locked".

## [0.2.1] - 2026-11-16

### Changed

- The macOS app is signed with a stable self-signed certificate instead of ad hoc, so it keeps its keychain access after an update. The first update to this version asks once more.

## [0.2.0] - 2026-11-15

### Added

- In-app desktop updates from GitHub Releases: a check at start and "Check for updates" in the More menu; updates are signature-checked, installed and the app restarts.

## [0.1.3] - 2026-11-15

### Added

- Attachments on transactions and bills in the web app, and listing the attachments of one split, account, tag or bill.
- Sort report tables by clicking a column header.

### Fixed

- Editing a transaction keeps its split IDs and named splits; attachments are deleted with their owner.

## [0.1.2] - 2026-11-15

### Added

- Categories have an optional colour, shown in the transaction list.
- Transactions are listed by day with coloured kinds and signed amounts; the app opens on that list.
- Dates are picked from a calendar; descriptions suggest earlier ones and fields are not autocorrected.

## [0.1.1] - 2026-11-14

### Fixed

- The macOS app is signed ad hoc, so macOS no longer reports it as damaged.

## [0.1.0] - 2026-11-14

### Added

- Accounts, categories, tags and transactions with splits, budgets with auto-budget limits, bills with reminders until paid, piggy banks, recurring transactions, transaction templates and rules.
- Reports: net worth, cash flow, categories, tags and budgets, and a dashboard.
- Signed webhooks with a delivery log; notifications through ntfy, Gotify, email and Web Push.
- A shared household with live updates over server-sent events.
- Import from Firefly III, export as JSON or CSV, and consistent database backups.
- Log in with a password or through Authentik (OpenID Connect).
- The web app (installable as a PWA) and a desktop app for macOS, Windows and Linux with the token in the system keychain.
