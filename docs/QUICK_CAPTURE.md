# Quick capture: logging a purchase from the phone

Three ways to record a purchase in seconds. Each one books a normal transaction. When the bank statement arrives, the statement import matches it with the bank line instead of booking it twice.

## How a line is read

Type one line: the amount, who you paid, and optionally the account and the date, in any order.

| You type | Saldo books |
|---|---|
| `4.50 caffè satispay` | 4.50 from the Satispay account to the payee "caffè" |
| `4,50 bar roma` | 4.50 to Bar Roma, from the account you used for Bar Roma last time, with that payment's category and description |
| `12 spesa amazon` | 12.00 to the payee of your last payment described "Spesa Amazon", with its account, category, budget and tags |
| `€ 12,30 farmacia ieri` | 12.30, dated yesterday (`oggi`, `ieri`, `today`, `yesterday`, `30/11`, `2026-11-30`) |
| `+1200 stipendio widiba` | income: 1200 into Widiba from the payer "stipendio" |

- **Amount**: the first number in the line. `4.50`, `4,50`, `€4,50` and `1.234,56` all work. Put `+` in front for income.
- **Account**: a word equal to one of your accounts' names, or to the first word of its name (`widiba` for "Widiba Conto"). Without one, Saldo uses the account of your last payment to the same payee.
- **Payee**: the remaining words, looked for in this order:
  1. a payee with exactly that name, ignoring case;
  2. an earlier payment with exactly that description, ignoring case (accented letters must match in case), whose payee is then used: type `kindle` to repeat your "Kindle" payments to Amazon;
  3. a payee whose name contains the words, or is contained in them, so the Wallet's "BAR ROMA SRL" finds "Bar Roma";
  4. otherwise a new payee is created.
- **Category, budget, tags and description** come from that earlier payment. Found by payee, it is the last payment to the payee from the account you named, or from any account if that account never paid it. Found by description, a payment from the named account is preferred. Your rules run as well. A new payee gets no category, so the transaction shows up under "Needs attention".

## 1. Quick add in the app

Tap the lightning button in the header, or long-press the installed app's icon and choose **Quick add**. Type the line and Saldo shows what it will book. You can change the account, the category, the budget, the tags or the description, add a photo of the receipt, and press **Save**.

## 2. iPhone Shortcuts

All Shortcuts use a personal access token. Create one in **More › Sessions › Access tokens** (for example named `shortcuts`). Anyone holding it acts as you, so revoke it there if the phone is lost.

### "Saldo" (type or dictate a line)

1. Shortcuts › **+** › name it "Saldo".
2. Add **Ask for Input** (Text), prompt "Spesa?".
3. Add **Get Contents of URL**:
   - URL: `https://saldo.example.com/api/v1/quick-capture`
   - Method: **POST**
   - Headers: `Authorization` = `Bearer <token>`
   - Request Body: **JSON**, with one field `text` (Text) = *Provided Input*.
4. Add **Show Notification** with *Contents of URL* if you want a confirmation.

Then say "Hey Siri, Saldo" and dictate "quattro e cinquanta caffè satispay". Siri writes "4,50", which Saldo reads.

### Every card payment, automatically (Wallet automation)

1. Shortcuts › **Automation** › **+** › **Transaction**. Choose your cards, then **Run Immediately**.
2. Action **Get Contents of URL**, as above, with a JSON body of three Text fields:
   - `amount` = *Shortcut Input › Amount*
   - `payee` = *Shortcut Input › Merchant*
   - `account` = *Shortcut Input › Card* (or type the account name, such as `widiba`)

Every tap of the iPhone then books the payment within seconds. An amount Saldo cannot read, or a card that matches no account, makes the request fail (422). The automation then shows the error and books nothing.

### A receipt from the share sheet

1. New Shortcut, "Receipt to Saldo". In its settings, turn on **Show in Share Sheet** and accept **Images** and **PDFs**.
2. **Ask for Input** (Text): "Amount and payee?".
3. **Get Contents of URL**: URL `…/api/v1/quick-capture/with-photo`, method POST, the same header, Request Body **Form** with `text` = *Provided Input* and `photo` (File) = *Shortcut Input*.

In Photos, tap Share › Receipt to Saldo, then type `23,90 farmacia`.

## 3. Sharing a receipt on Android (or desktop Chrome)

Install Saldo as an app from the browser's menu. Then share a photo or PDF from the gallery or another app and pick **Saldo**. Quick add opens with the receipt attached: type the line and save. iPhones do not offer installed web apps in the share sheet, so use the Shortcut above.

## The API

| Endpoint | Body |
|---|---|
| `POST /api/v1/quick-capture/preview` | `{ "text": "4.50 caffè satispay" }` or `{ "amount": "€4,50", "payee": "Bar Roma", "account": "widiba" }`, plus optional `account_id` and `date`. Returns what would be booked, or 422 naming the part it could not resolve (`text`, `amount`, `account`) |
| `POST /api/v1/quick-capture` | The same body, plus optional `category_id`, `budget_id`, `tag_ids` (a list; `[]` books no tags) and `description` to replace the proposal. Returns 201 with the transaction |
| `POST /api/v1/quick-capture/with-photo` | The same fields as a multipart form (one `tag_ids` part per tag, or a single empty one for none), plus `photo` (an image or PDF, at most 20 MiB), attached to the transaction |

Captured splits carry `meta.captured = "quick_capture"`.
