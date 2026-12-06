//! Checking an import again: which existing transactions its statement does
//! not explain, now that lines were linked or created. The file is not kept,
//! so this works from the stored lines; only `summary.findings` changes,
//! never a line the owner reviewed.

use chrono::NaiveDate;
use saldo_core::matching::{Candidate, Line, ledger_candidates, match_ledger};
use saldo_core::{AccountId, Currency, DateRange, Money, SplitId};
use serde_json::Value;
use sqlx::SqliteConnection;

use super::classify::{
    LEDGER_WINDOW_DAYS, describe_candidate, finding_json, ledger_splits, matcher_line,
    statement_range,
};
use super::import_repo::{self, ImportRow, LineRow};
use super::parse::StatementLine;
use super::views::{ImportView, import_view};
use super::{StatementService, TransferRule, ledger_repo, profile_repo, source_lookup};
use crate::ctx::{HouseholdCtx, Origin};
use crate::currencies;
use crate::error::{AppError, parse_stored};
use crate::external_refs::{BANK_STATEMENT, ExternalRefs};

impl StatementService {
    /// Finds the existing transactions to check again and stores them in the
    /// import's summary, appending `statement_import.rechecked`. For drafts
    /// and committed imports (409 otherwise). Like `upload`, the matching
    /// only reads and runs before the write transaction.
    pub async fn recheck(
        &self,
        ctx: &HouseholdCtx,
        origin: Origin,
        id: &str,
    ) -> Result<ImportView, AppError> {
        let household_id = ctx.household_id.to_string();
        let (findings, currency) = {
            let mut conn = self.pool.acquire().await?;
            let import = open_import(&mut conn, &household_id, id).await?;
            let currency = currencies::find(&mut conn, &import.currency_code, "currency").await?;
            let findings = current_findings(&mut conn, ctx, &import, &currency).await?;
            (findings, currency)
        };
        let mut tx = crate::db::begin(&self.pool).await?;
        // Read again: it may have been discarded or reverted meanwhile.
        let mut row = open_import(&mut tx, &household_id, id).await?;
        let mut summary: Value = serde_json::from_str(&row.summary)
            .map_err(|e| AppError::Internal(format!("stored summary: {e}")))?;
        summary["findings"] = Value::Array(findings);
        row.summary = summary.to_string();
        import_repo::set_summary(&mut tx, &household_id, id, &row.summary).await?;
        let view = import_view(row, &currency)?;
        self.emit_import(&mut tx, ctx, origin, &view, "rechecked")
            .await?;
        tx.commit().await?;
        Ok(view)
    }
}

/// The import, if it is a draft or committed (409 otherwise).
async fn open_import(
    conn: &mut SqliteConnection,
    household_id: &str,
    id: &str,
) -> Result<ImportRow, AppError> {
    let row = import_repo::find(conn, household_id, id).await?;
    if row.status != "draft" && row.status != "committed" {
        return Err(AppError::Conflict(format!(
            "the import is {}; there is nothing to check",
            row.status
        )));
    }
    Ok(row)
}

/// Matches the stored lines with the account's transactions as they are now.
///
/// A line that already has its transaction (linked, created or imported
/// before) is pinned to it. The others are matched like at upload, so a
/// skipped line still explains the transaction it stands for. When a draft
/// line about to *create* matches one, that is a finding of its own: the
/// commit would book it a second time.
async fn current_findings(
    conn: &mut SqliteConnection,
    ctx: &HouseholdCtx,
    import: &ImportRow,
    currency: &Currency,
) -> Result<Vec<Value>, AppError> {
    let household_id = ctx.household_id.to_string();
    let account_id: AccountId = parse_stored(&import.account_id)?;
    let rows = import_repo::lines(conn, &import.id).await?;
    let lines: Vec<StatementLine> = rows
        .iter()
        .map(|row| stored_line(row, currency))
        .collect::<Result<_, _>>()?;
    let Some(range) = statement_range(&lines) else {
        return Ok(Vec::new());
    };
    let rules = transfer_rules(conn, &household_id, import).await?;
    let enrichments = source_lookup::enrichments(conn, &household_id, &lines, currency).await?;
    let refs = ExternalRefs::load(conn, ctx, BANK_STATEMENT).await?;
    // This statement's own linked splits too, so a copy of one is recognised.
    let own_keys: Vec<String> = rows.iter().map(|row| row.ref_key.clone()).collect();
    let ledger = ledger_repo::ledger_around(
        conn,
        &household_id,
        &import.account_id,
        &lines,
        &enrichments,
        &own_keys,
    )
    .await?;
    let candidates = ledger_candidates(&ledger_splits(&ledger)?, account_id);

    let mut input = MatchInput::default();
    for ((row, line), enrichment) in rows.iter().zip(&lines).zip(&enrichments) {
        if line.amount.minor() == 0 {
            continue; // paid with parts alone: nothing moved on this account
        }
        if let Some(split) = settled_split(import, row, &refs) {
            // A split outside the loaded dates explains nothing in here, but
            // its line must not match another transaction either.
            let Some(candidate) = candidate_of(&candidates, parse_stored(split)?, line.amount)
            else {
                continue;
            };
            input.pinned.push((input.lines.len(), candidate));
        }
        input
            .lines
            .push(matcher_line(line, enrichment.as_ref(), &rules));
        input
            .creates
            .push(import.status == "draft" && row.action == "create");
    }
    Ok(input.findings(&candidates, range, currency))
}

/// The lines taking part in the matching.
#[derive(Default)]
struct MatchInput {
    lines: Vec<Line>,
    /// For each line, whether committing would create a transaction for it.
    creates: Vec<bool>,
    /// `(line, candidate)` for the lines that have their transaction.
    pinned: Vec<(usize, usize)>,
}

impl MatchInput {
    fn findings(
        &self,
        candidates: &[Candidate],
        range: DateRange,
        currency: &Currency,
    ) -> Vec<Value> {
        let window = LEDGER_WINDOW_DAYS;
        let result = match_ledger(&self.lines, candidates, window, range, &self.pinned);
        let created_again = result
            .matched
            .iter()
            .filter(|pair| self.creates[pair.0] && !self.pinned.contains(pair))
            .map(|(_, c)| describe_candidate("created_again", &candidates[*c], currency));
        let leftovers = result
            .findings
            .iter()
            .map(|finding| finding_json(finding, candidates, currency));
        created_again.chain(leftovers).collect()
    }
}

/// The split a line already stands for. The recorded bank-statement link
/// comes first, since deleting a split forgets it (decision 11) while the
/// line keeps the old ID; a draft's chosen link is not recorded yet.
fn settled_split<'a>(
    import: &ImportRow,
    row: &'a LineRow,
    refs: &'a ExternalRefs,
) -> Option<&'a str> {
    refs.resolve("split", &row.ref_key).or_else(|| {
        (import.status == "draft" && row.action == "link")
            .then_some(row.split_id.as_deref())
            .flatten()
    })
}

/// What a line linked to `split` explains: the split itself when the amounts
/// agree, otherwise its whole group (only a group's first split is recorded
/// as the link), otherwise the split after all.
fn candidate_of(candidates: &[Candidate], split: SplitId, amount: Money) -> Option<usize> {
    let single = candidates.iter().position(|c| c.splits == [split])?;
    if candidates[single].amount == amount {
        return Some(single);
    }
    candidates
        .iter()
        .position(|c| c.splits.len() > 1 && c.splits.contains(&split))
        .or(Some(single))
}

/// The profile's transfer rules; none when the profile is gone.
async fn transfer_rules(
    conn: &mut SqliteConnection,
    household_id: &str,
    import: &ImportRow,
) -> Result<Vec<TransferRule>, AppError> {
    let Some(profile_id) = &import.profile_id else {
        return Ok(Vec::new());
    };
    match profile_repo::find(conn, household_id, profile_id).await {
        Ok(profile) => serde_json::from_str(&profile.transfer_rules)
            .map_err(|e| AppError::Internal(format!("stored profile: {e}"))),
        Err(AppError::NotFound) => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// A stored line as the parser gave it, without the notes and parts, which
/// the matching does not read.
fn stored_line(row: &LineRow, currency: &Currency) -> Result<StatementLine, AppError> {
    let date = |text: &str| {
        text.parse::<NaiveDate>()
            .map_err(|_| AppError::Internal(format!("stored date {text}")))
    };
    Ok(StatementLine {
        row: usize::try_from(row.row_number).map_err(|e| AppError::Internal(e.to_string()))?,
        accounting_date: date(&row.accounting_date)?,
        value_date: date(&row.value_date)?,
        booked_date: date(&row.booked_date)?,
        amount: Money::new(row.amount_minor, currency.code()),
        description: row.description.clone(),
        category: row.category.clone(),
        counterparty: row.counterparty_name.clone(),
        counterparty_iban: row.counterparty_iban.clone(),
        external_id: row.external_id.clone(),
        notes: Vec::new(),
        parts: Vec::new(),
    })
}
