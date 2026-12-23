//! Automatic journal engine across modules.
//!
//! Source modules call [`post_journal_in_tx`] inside the same tenant transaction
//! as their business transaction. Accounts are decided from the per-workspace mapping
//! (`mod_journal_account_mappings`); when the mapping is incomplete, the journal is skipped
//! so business recording does not fail. One source only produces one journal
//! (`mod_journal_sources`), and corrections use a reversing journal (BR-FIN-01).

use std::collections::HashMap;

use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{AppError, SequenceNumberEngine};

/// One journal line referencing a workspace account mapping key.
#[derive(Debug, Clone, Copy)]
pub struct JournalEntryLine<'a> {
    pub mapping_key: &'a str,
    pub debit_minor: i64,
    pub credit_minor: i64,
}

impl<'a> JournalEntryLine<'a> {
    /// The two lines of a journal that moves one amount from `credit` to `debit`.
    pub fn pair(debit: &'a str, credit: &'a str, amount_minor: i64) -> [Self; 2] {
        [
            Self {
                mapping_key: debit,
                debit_minor: amount_minor,
                credit_minor: 0,
            },
            Self {
                mapping_key: credit,
                debit_minor: 0,
                credit_minor: amount_minor,
            },
        ]
    }
}

/// Debits and credits must be equal, positive, and at least two lines.
pub fn lines_balanced(lines: &[JournalEntryLine<'_>]) -> Option<i64> {
    if lines.len() < 2 {
        return None;
    }
    if lines
        .iter()
        .any(|line| line.debit_minor < 0 || line.credit_minor < 0)
    {
        return None;
    }
    let debit: i64 = lines.iter().map(|line| line.debit_minor).sum();
    let credit: i64 = lines.iter().map(|line| line.credit_minor).sum();
    if debit == credit && debit > 0 {
        Some(debit)
    } else {
        None
    }
}

/// Records a balanced journal for one business source. Idempotent per
/// `(scope, source_type, source_id)`; returns `None` when the total is zero or the
/// account mapping is incomplete.
#[allow(clippy::too_many_arguments)]
pub async fn post_journal_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    source_type: &str,
    source_id: Uuid,
    description: &str,
    lines: &[JournalEntryLine<'_>],
) -> Result<Option<Uuid>, AppError> {
    let Some(total) = lines_balanced(lines) else {
        if lines
            .iter()
            .all(|line| line.debit_minor == 0 && line.credit_minor == 0)
        {
            return Ok(None);
        }
        return Err(AppError::bad_request(
            "UNBALANCED_JOURNAL",
            "Jurnal otomatis harus seimbang dan bernilai positif.",
        ));
    };
    let _ = total;

    let lock_key = format!("journal:{scope_type}:{scope_id}:{source_type}:{source_id}");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&lock_key)
        .execute(&mut **tx)
        .await?;

    let existing: Option<Uuid> = sqlx::query_scalar(
        "SELECT journal_id FROM m_accounting.mod_journal_sources
         WHERE scope_type = $1 AND scope_id = $2 AND source_type = $3 AND source_id = $4",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(source_type)
    .bind(source_id)
    .fetch_optional(&mut **tx)
    .await?;
    if existing.is_some() {
        return Ok(existing);
    }

    let keys: Vec<&str> = lines.iter().map(|line| line.mapping_key).collect();
    let rows: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT mapping_key, account_id FROM m_accounting.mod_journal_account_mappings
         WHERE scope_type = $1 AND scope_id = $2 AND mapping_key = ANY($3)",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(&keys)
    .fetch_all(&mut **tx)
    .await?;
    let mappings: HashMap<String, Uuid> = rows.into_iter().collect();
    let mut resolved = Vec::with_capacity(lines.len());
    for line in lines {
        let Some(account_id) = mappings.get(line.mapping_key).copied() else {
            tracing::debug!(
                %scope_id,
                mapping_key = line.mapping_key,
                source_type,
                "jurnal otomatis dilewati: pemetaan akun belum ada"
            );
            return Ok(None);
        };
        resolved.push((account_id, line.debit_minor, line.credit_minor));
    }

    let journal_id = Uuid::now_v7();
    let number = SequenceNumberEngine::next_formatted(&mut *tx, scope_id, "journal", "JRN").await?;
    sqlx::query(
        "INSERT INTO m_accounting.mod_journals (id, scope_type, scope_id, journal_number, description)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(journal_id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(&number)
    .bind(description)
    .execute(&mut **tx)
    .await?;
    for (account_id, debit_minor, credit_minor) in resolved {
        sqlx::query(
            "INSERT INTO m_accounting.mod_journal_lines
                (id, journal_id, account_id, debit_minor, credit_minor)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(journal_id)
        .bind(account_id)
        .bind(debit_minor)
        .bind(credit_minor)
        .execute(&mut **tx)
        .await?;
    }
    sqlx::query(
        "INSERT INTO m_accounting.mod_journal_sources
            (id, scope_type, scope_id, source_type, source_id, journal_id)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT (scope_type, scope_id, source_type, source_id) DO NOTHING",
    )
    .bind(Uuid::now_v7())
    .bind(scope_type)
    .bind(scope_id)
    .bind(source_type)
    .bind(source_id)
    .bind(journal_id)
    .execute(&mut **tx)
    .await?;
    Ok(Some(journal_id))
}

/// Creates a reversing journal for a posted journal. Returns `None` when the
/// journal is already reversed or does not exist in that workspace.
pub async fn reverse_journal_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    journal_id: Uuid,
    description: &str,
) -> Result<Option<Uuid>, AppError> {
    let status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM m_accounting.mod_journals
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE",
    )
    .bind(journal_id)
    .bind(scope_type)
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?;
    if status.as_deref() != Some("POSTED") {
        return Ok(None);
    }
    let reversal_id = Uuid::now_v7();
    let number = SequenceNumberEngine::next_formatted(&mut *tx, scope_id, "journal", "JRN").await?;
    sqlx::query(
        "INSERT INTO m_accounting.mod_journals
            (id, scope_type, scope_id, journal_number, description, reverses_journal_id)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(reversal_id)
    .bind(scope_type)
    .bind(scope_id)
    .bind(&number)
    .bind(description)
    .bind(journal_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "INSERT INTO m_accounting.mod_journal_lines
            (id, journal_id, account_id, debit_minor, credit_minor)
         SELECT gen_random_uuid(), $1, account_id, credit_minor, debit_minor
         FROM m_accounting.mod_journal_lines WHERE journal_id = $2",
    )
    .bind(reversal_id)
    .bind(journal_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query(
        "UPDATE m_accounting.mod_journals SET status = 'REVERSED', reversed_by_journal_id = $1
         WHERE id = $2 AND scope_type = $3 AND scope_id = $4",
    )
    .bind(reversal_id)
    .bind(journal_id)
    .bind(scope_type)
    .bind(scope_id)
    .execute(&mut **tx)
    .await?;
    Ok(Some(reversal_id))
}

/// Reverses the journal of one business source (e.g. when a sale is voided).
pub async fn reverse_source_journal_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    source_type: &str,
    source_id: Uuid,
    description: &str,
) -> Result<Option<Uuid>, AppError> {
    let journal_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT journal_id FROM m_accounting.mod_journal_sources
         WHERE scope_type = $1 AND scope_id = $2 AND source_type = $3 AND source_id = $4",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(source_type)
    .bind(source_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some(journal_id) = journal_id else {
        return Ok(None);
    };
    reverse_journal_in_tx(tx, scope_type, scope_id, journal_id, description).await
}

/// Reverses the journal of a source that may happen again (a payment marked by mistake), so the
/// same source can be posted anew. Both journals stay in the ledger.
pub async fn undo_source_journal_in_tx(
    tx: &mut Transaction<'_, Postgres>,
    scope_type: &str,
    scope_id: Uuid,
    source_type: &str,
    source_id: Uuid,
    description: &str,
) -> Result<Option<Uuid>, AppError> {
    let reversal = reverse_source_journal_in_tx(
        tx,
        scope_type,
        scope_id,
        source_type,
        source_id,
        description,
    )
    .await?;
    sqlx::query(
        "DELETE FROM m_accounting.mod_journal_sources
         WHERE scope_type = $1 AND scope_id = $2 AND source_type = $3 AND source_id = $4",
    )
    .bind(scope_type)
    .bind(scope_id)
    .bind(source_type)
    .bind(source_id)
    .execute(&mut **tx)
    .await?;
    Ok(reversal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(debit: i64, credit: i64) -> JournalEntryLine<'static> {
        JournalEntryLine {
            mapping_key: "CASH",
            debit_minor: debit,
            credit_minor: credit,
        }
    }

    #[test]
    fn balanced_lines_pass() {
        assert_eq!(lines_balanced(&[line(100, 0), line(0, 100)]), Some(100));
        assert_eq!(lines_balanced(&[line(0, 0), line(0, 0)]), None);
    }

    #[test]
    fn a_pair_is_always_balanced() {
        let pair = JournalEntryLine::pair("INVENTORY", "ACCOUNTS_PAYABLE", 500);
        assert_eq!(lines_balanced(&pair), Some(500));
        assert_eq!((pair[0].debit_minor, pair[1].credit_minor), (500, 500));
    }

    #[test]
    fn unbalanced_or_negative_lines_fail() {
        assert_eq!(lines_balanced(&[line(100, 0), line(0, 90)]), None);
        assert_eq!(lines_balanced(&[line(100, 0)]), None);
        assert_eq!(lines_balanced(&[line(-100, 0), line(0, -100)]), None);
    }
}
