//! Turning a capture request into a proposal: which own account, which
//! payee, and what to copy from the payee's last transaction (Phase 15
//! brief, decision 2). Each step is "first match wins", written as a chain
//! of `Option`s: `a.or_else(|| b)` tries `b` only when `a` found nothing,
//! like PHP's `$a ?? $b` but lazy.

use chrono::NaiveDate;
use saldo_core::capture::{CaptureText, parse_amount, parse_capture};
use sqlx::SqliteConnection;

use super::{CaptureProposal, CaptureRequest, NamedRef, PayeeRef};
use crate::ctx::HouseholdCtx;
use crate::error::AppError;

/// Shorter names are only matched exactly, never by "contains".
const MIN_FUZZY_CHARS: usize = 4;

struct AccountRow {
    id: String,
    name: String,
    kind: String,
    currency: String,
}

/// What the payee's last transaction of the same kind had.
struct History {
    own_account_id: String,
    category: Option<NamedRef>,
    budget: Option<NamedRef>,
    description: String,
}

pub(super) async fn propose(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    request: &CaptureRequest,
    today: NaiveDate,
) -> Result<CaptureProposal, AppError> {
    let parsed = read(request, today)?;
    let accounts = load_accounts(conn, ctx).await?;
    let own: Vec<&AccountRow> = accounts
        .iter()
        .filter(|a| a.kind == "asset" || a.kind == "liability")
        .collect();
    let (chosen, words) = own_account(request, &own, parsed.words)?;
    let payee_text = words.join(" ");
    if payee_text.trim().is_empty() {
        return Err(AppError::invalid(
            "text",
            "say who was paid, as in 4.50 caffè",
        ));
    }
    let (kind, payee_kind) = if parsed.income {
        ("deposit", "revenue")
    } else {
        ("withdrawal", "expense")
    };
    let payees: Vec<&AccountRow> = accounts.iter().filter(|a| a.kind == payee_kind).collect();
    let payee = match_name(&payees, &payee_text, MIN_FUZZY_CHARS);
    let history = match payee {
        Some(p) => last_transaction(conn, ctx, kind, &p.id).await?,
        None => None,
    };
    let account = chosen
        .or_else(|| {
            let id = &history.as_ref()?.own_account_id;
            own.iter().copied().find(|a| &a.id == id)
        })
        .ok_or_else(|| {
            AppError::invalid("account", "name the account, as in 4.50 caffè satispay")
        })?;
    let description = history
        .as_ref()
        .map(|h| h.description.clone())
        .or_else(|| payee.map(|p| p.name.clone()))
        .unwrap_or_else(|| payee_text.clone());
    let (category, budget) = match history {
        Some(h) => (h.category, h.budget.filter(|_| kind == "withdrawal")),
        None => (None, None),
    };
    Ok(CaptureProposal {
        kind: kind.to_string(),
        date: parsed.date.to_string(),
        amount: parsed.amount,
        currency: account.currency.clone(),
        account: NamedRef {
            id: account.id.clone(),
            name: account.name.clone(),
        },
        payee: PayeeRef {
            id: payee.map(|p| p.id.clone()),
            name: payee.map_or(payee_text, |p| p.name.clone()),
        },
        category,
        budget,
        description,
    })
}

/// The text, or the amount and payee fields, read into a [`CaptureText`].
fn read(request: &CaptureRequest, today: NaiveDate) -> Result<CaptureText, AppError> {
    let text = request.text.as_deref().filter(|t| !t.trim().is_empty());
    let mut parsed = match (text, request.amount.as_deref()) {
        (Some(text), _) => {
            parse_capture(text, today).map_err(|e| AppError::invalid("text", e.to_string()))?
        }
        (None, Some(amount)) => {
            let compact: String = amount.split_whitespace().collect();
            let (amount, income) = parse_amount(&compact)
                .ok_or_else(|| AppError::invalid("amount", "not an amount, such as 4.50"))?;
            let words = request
                .payee
                .as_deref()
                .unwrap_or_default()
                .split_whitespace()
                .map(str::to_string)
                .collect();
            CaptureText {
                amount,
                income,
                date: today,
                words,
            }
        }
        (None, None) => return Err(AppError::invalid("text", "write a text or an amount")),
    };
    if let Some(date) = request.date {
        parsed.date = date;
    }
    Ok(parsed)
}

/// The own account the request names, and the words left for the payee.
fn own_account<'a>(
    request: &CaptureRequest,
    own: &[&'a AccountRow],
    words: Vec<String>,
) -> Result<(Option<&'a AccountRow>, Vec<String>), AppError> {
    if let Some(id) = request.account_id {
        let id = id.to_string();
        let found = own.iter().copied().find(|a| a.id == id);
        let found =
            found.ok_or_else(|| AppError::invalid("account_id", "not one of your accounts"))?;
        return Ok((Some(found), words));
    }
    if let Some(name) = request.account.as_deref().filter(|n| !n.trim().is_empty()) {
        let found = match_name(own, name, MIN_FUZZY_CHARS)
            .ok_or_else(|| AppError::invalid("account", format!("no account matches {name:?}")))?;
        return Ok((Some(found), words));
    }
    // One word naming an account (its name or its first word), looked for
    // from the end: "4.50 caffè satispay".
    for index in (0..words.len()).rev() {
        let word = words[index].to_lowercase();
        let fits: Vec<&AccountRow> = own
            .iter()
            .copied()
            .filter(|a| {
                let name = a.name.to_lowercase();
                name == word || name.split_whitespace().next() == Some(word.as_str())
            })
            .collect();
        if let [only] = fits.as_slice() {
            let rest = words
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, w)| w.clone())
                .collect();
            return Ok((Some(only), rest));
        }
    }
    Ok((None, words))
}

/// The account named `text` ignoring case; else the only one whose name
/// contains `text`; else the only one whose name `text` contains (a
/// merchant such as "BAR ROMA SRL"). Fuzzy matches need `min_fuzzy` chars.
fn match_name<'a>(
    accounts: &[&'a AccountRow],
    text: &str,
    min_fuzzy: usize,
) -> Option<&'a AccountRow> {
    let wanted = text.trim().to_lowercase();
    let exact = accounts
        .iter()
        .copied()
        .find(|a| a.name.trim().to_lowercase() == wanted);
    if exact.is_some() || wanted.chars().count() < min_fuzzy {
        return exact;
    }
    let lower = |a: &AccountRow| a.name.trim().to_lowercase();
    let fuzzy: Vec<&'a AccountRow> = accounts
        .iter()
        .copied()
        .filter(|a| a.name.trim().chars().count() >= min_fuzzy)
        .collect();
    only(fuzzy.iter().copied().filter(|a| lower(a).contains(&wanted)))
        .or_else(|| only(fuzzy.iter().copied().filter(|a| wanted.contains(&lower(a)))))
}

/// The single item, or `None` for none or several.
fn only<'a>(mut found: impl Iterator<Item = &'a AccountRow>) -> Option<&'a AccountRow> {
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

async fn load_accounts(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
) -> Result<Vec<AccountRow>, AppError> {
    let household_id = ctx.household_id.to_string();
    let rows = sqlx::query!(
        "SELECT id, name, type AS kind, currency_code FROM accounts
         WHERE household_id = ? AND active = 1 AND type IN ('asset', 'liability', 'expense', 'revenue')
         ORDER BY sort_order, name, id",
        household_id,
    )
    .fetch_all(&mut *conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| AccountRow {
            id: r.id,
            name: r.name,
            kind: r.kind,
            currency: r.currency_code,
        })
        .collect())
}

/// The payee's newest split of `kind`, with category and budget names.
async fn last_transaction(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    kind: &str,
    payee_id: &str,
) -> Result<Option<History>, AppError> {
    let household_id = ctx.household_id.to_string();
    let row = sqlx::query!(
        r#"SELECT CASE WHEN s.kind = 'deposit' THEN s.destination_account_id
                       ELSE s.source_account_id END AS "own_account_id!: String",
                  s.description, c.id AS "category_id?", c.name AS "category_name?",
                  b.id AS "budget_id?", b.name AS "budget_name?"
           FROM splits s
           LEFT JOIN categories c ON c.id = s.category_id
           LEFT JOIN budgets b ON b.id = s.budget_id
           WHERE s.household_id = ?1 AND s.kind = ?2
             AND (CASE WHEN s.kind = 'deposit' THEN s.source_account_id
                       ELSE s.destination_account_id END) = ?3
           ORDER BY s.date DESC, s.created_at DESC, s.id DESC
           LIMIT 1"#,
        household_id,
        kind,
        payee_id,
    )
    .fetch_optional(&mut *conn)
    .await?;
    Ok(row.map(|r| {
        let named = |id: Option<String>, name: Option<String>| {
            Some(NamedRef {
                id: id?,
                name: name?,
            })
        };
        History {
            own_account_id: r.own_account_id,
            category: named(r.category_id, r.category_name),
            budget: named(r.budget_id, r.budget_name),
            description: r.description,
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, name: &str) -> AccountRow {
        AccountRow {
            id: id.into(),
            name: name.into(),
            kind: "expense".into(),
            currency: "EUR".into(),
        }
    }

    #[test]
    fn matches_names_exactly_then_by_containment() {
        let (bar, coop, coop2) = (
            row("1", "Bar Roma"),
            row("2", "Coop"),
            row("3", "Coop Lombardia"),
        );
        let all = [&bar, &coop, &coop2];
        let id = |text: &str| match_name(&all, text, MIN_FUZZY_CHARS).map(|a| a.id.clone());
        assert_eq!(id("bar roma").as_deref(), Some("1"));
        assert_eq!(
            id("BAR ROMA SRL").as_deref(),
            Some("1"),
            "the Wallet's merchant"
        );
        assert_eq!(id("coop").as_deref(), Some("2"), "exact beats fuzzy");
        assert_eq!(id("coop lomb").as_deref(), Some("3"));
        assert_eq!(id("COOP ITALIA").as_deref(), Some("2"));
        assert_eq!(id("roma").as_deref(), Some("1"));
        let (a, b) = (row("4", "Esselunga Milano"), row("5", "Esselunga Roma"));
        let shops = [&a, &b];
        assert!(
            match_name(&shops, "esselunga", MIN_FUZZY_CHARS).is_none(),
            "two: none"
        );
        assert_eq!(id("bar"), None, "too short to guess");
    }

    #[test]
    fn finds_the_account_word_from_the_end() {
        let (satispay, widiba) = (row("1", "Satispay"), row("2", "Widiba Conto"));
        let own = [&satispay, &widiba];
        let words = |text: &str| text.split(' ').map(str::to_string).collect::<Vec<_>>();
        let request = CaptureRequest::default();
        let (found, rest) = own_account(&request, &own, words("caffè satispay")).unwrap();
        assert_eq!(found.map(|a| a.id.as_str()), Some("1"));
        assert_eq!(rest, ["caffè"]);
        let (found, rest) = own_account(&request, &own, words("pane widiba")).unwrap();
        assert_eq!(found.map(|a| a.id.as_str()), Some("2"));
        assert_eq!(rest, ["pane"]);
        let (found, rest) = own_account(&request, &own, words("pane")).unwrap();
        assert!(found.is_none());
        assert_eq!(rest, ["pane"]);
        let named = CaptureRequest {
            account: Some("nope".into()),
            ..CaptureRequest::default()
        };
        assert!(own_account(&named, &own, words("pane")).is_err());
    }
}
