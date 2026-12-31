//! Writes sample rows. Ids come from the workspace and a slot name, so a row is made once.

use std::collections::HashSet;

use chrono::{Datelike, Days, NaiveDate, Weekday};
use edutren_shared::AppError;
use serde_json::{Map, Value, json};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::{DevSeedSummary, Term, plan::Stage, scoped_uuid};
use crate::registry::ScopeType;

/// Tables that follow their parent row and have no `scope_type` and `scope_id` of their own.
const UNSCOPED: [&str; 7] = [
    "core_persons",
    "core_guardianships",
    "core_org_units",
    "m_invoicing.mod_invoice_payments",
    "m_wallet.mod_wallet_transactions",
    "m_wallet.mod_savings",
    "m_wallet.mod_wallet_mandates",
];

pub(super) struct Seeder<'a> {
    pub tx: Transaction<'a, Postgres>,
    pub scope_type: ScopeType,
    pub scope_id: Uuid,
    pub foundation_id: Option<Uuid>,
    pub institution_id: Option<Uuid>,
    pub actor: Uuid,
    pub workspace_name: String,
    pub stage: Stage,
    pub sub_type: String,
    pub modules: HashSet<String>,
    pub today: NaiveDate,
    /// Differs per workspace; picks other people and other numbers.
    pub mix: usize,
    pub summary: DevSeedSummary,
}

/// The semester that sample work belongs to, and where its school year is kept.
#[derive(Debug, Clone)]
pub(super) struct Semester {
    pub id: Uuid,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub name: String,
    /// The foundation for an institution under it, the workspace itself otherwise.
    pub basics: (ScopeType, Uuid),
    pub next_year_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub(super) struct Pupil {
    pub index: usize,
    pub id: Uuid,
    pub person_id: Uuid,
    pub full_name: String,
    pub girl: bool,
}

/// Runs one part so that a clash with the user's own data undoes that part only.
macro_rules! part {
    ($seeder:ident, $name:literal, $work:expr) => {{
        $seeder.run("SAVEPOINT dev_seed_part").await?;
        let before = $seeder.summary.clone();
        match $work.await {
            Ok(value) => {
                $seeder.run("RELEASE SAVEPOINT dev_seed_part").await?;
                Some(value)
            }
            Err(error) => {
                $seeder.run("ROLLBACK TO SAVEPOINT dev_seed_part").await?;
                tracing::warn!(%error, part = $name, scope_id = %$seeder.scope_id, "dev seed part skipped");
                $seeder.summary = before;
                $seeder.summary.skipped.push($name);
                None
            }
        }
    }};
}
pub(super) use part;

impl Seeder<'_> {
    pub(super) fn id(&self, slot: &str) -> Uuid {
        scoped_uuid(self.scope_id, slot)
    }

    pub(super) fn has(&self, module: &str) -> bool {
        self.modules.contains(module)
    }

    /// A number from 0 to `below - 1` that stays the same for a slot.
    pub(super) fn roll(&self, slot: &str, below: u64) -> u64 {
        (self.id(slot).as_u128() >> 64) as u64 % below
    }

    pub(super) async fn run(&mut self, sql: &'static str) -> Result<(), AppError> {
        sqlx::query(sql).execute(&mut *self.tx).await?;
        Ok(())
    }

    /// Inserts the rows that are not there yet and returns their ids. All rows of one call have
    /// the same keys; `id` is one of them.
    pub(super) async fn insert(
        &mut self,
        table: &str,
        rows: Vec<Value>,
    ) -> Result<HashSet<Uuid>, AppError> {
        let scope = (self.scope_type, self.scope_id);
        self.insert_in(scope, table, rows).await
    }

    pub(super) async fn insert_in(
        &mut self,
        (scope_type, scope_id): (ScopeType, Uuid),
        table: &str,
        mut rows: Vec<Value>,
    ) -> Result<HashSet<Uuid>, AppError> {
        let scoped = !UNSCOPED.contains(&table);
        for row in rows.iter_mut().filter_map(Value::as_object_mut) {
            if scoped {
                row.insert("scope_type".into(), json!(scope_type.as_str()));
                row.insert("scope_id".into(), json!(scope_id));
            }
        }
        let Some(first) = rows.first().and_then(Value::as_object) else {
            return Ok(HashSet::new());
        };
        debug_assert!(
            rows.iter()
                .filter_map(Value::as_object)
                .all(|row| same_keys(row, first)),
            "{table}: rows differ in columns"
        );
        let columns = first.keys().cloned().collect::<Vec<_>>().join(", ");
        // Table and column names are written in this module, never taken from a request.
        let sql = format!(
            "INSERT INTO {table} ({columns})
             SELECT {columns} FROM jsonb_populate_recordset(NULL::{table}, $1)
             ON CONFLICT DO NOTHING RETURNING id"
        );
        let added: Vec<Uuid> = sqlx::query_scalar(&sql)
            .bind(Value::Array(rows))
            .fetch_all(&mut *self.tx)
            .await?;
        Ok(added.into_iter().collect())
    }

    /// The same, counted under `other_records`.
    pub(super) async fn add(
        &mut self,
        table: &str,
        rows: Vec<Value>,
    ) -> Result<HashSet<Uuid>, AppError> {
        let added = self.insert(table, rows).await?;
        self.summary.other_records += added.len();
        Ok(added)
    }

    /// `days` ago, but not before the semester began.
    pub(super) fn ago(&self, semester: &Semester, days: u64) -> NaiveDate {
        (self.today - Days::new(days)).max(semester.starts_on.min(self.today))
    }

    /// The last four weeks: exams are held and report cards are being prepared.
    pub(super) fn near_end(&self, semester: &Semester) -> bool {
        self.today + Days::new(28) >= semester.ends_on
    }

    /// The last `count` working days before today, newest first, without holidays.
    pub(super) fn working_days(&self, count: usize) -> Vec<NaiveDate> {
        let term = Term::on(self.today);
        let mut breaks = holidays(term.first_year());
        breaks.extend(holidays(term.first_year() - 1));
        std::iter::successors(self.today.pred_opt(), NaiveDate::pred_opt)
            .filter(|day| !matches!(day.weekday(), Weekday::Sat | Weekday::Sun))
            .filter(|day| !breaks.iter().any(|(_, from, to)| from <= day && day <= to))
            .take(count)
            .collect()
    }

    pub(super) async fn fill(&mut self) -> Result<(), AppError> {
        let semester = if self.has("academic") {
            part!(self, "tahun ajaran", self.school_year()).flatten()
        } else {
            None
        };
        let posts = self.posts();
        let staff = if self.has("employees") {
            self.staff(&posts).await?
        } else {
            Vec::new()
        };
        if self.scope_type == ScopeType::Foundation {
            part!(self, "unit organisasi", self.org_units());
            part!(self, "pengumuman", self.announcements());
            return Ok(());
        }
        let campus = match (&semester, self.stage) {
            (Some(_), Stage::Higher) => part!(self, "program studi", self.programs(&staff)),
            _ => None,
        };
        let pupils = if self.has("students") {
            self.pupils(campus.as_ref(), &staff).await?
        } else {
            Vec::new()
        };
        if let Some(semester) = &semester {
            if let Some(campus) = &campus {
                part!(
                    self,
                    "KRS dan nilai",
                    self.study(campus, semester, &pupils, &staff)
                );
            } else if self.stage != Stage::Higher {
                part!(
                    self,
                    "kelas dan jadwal",
                    self.classes(semester, &pupils, &staff)
                );
            }
        }
        if self.has("attendance") {
            part!(self, "presensi", self.attendance(&pupils, &staff));
        }
        if self.has("invoicing") {
            part!(self, "tagihan", self.bills(&pupils));
        }
        if self.has("library") {
            part!(self, "perpustakaan", self.library(&pupils));
        }
        if self.has("discipline") {
            part!(self, "kedisiplinan", self.discipline(&pupils));
        }
        if let Some(semester) = &semester {
            if self.has("student_affairs") {
                part!(
                    self,
                    "kesiswaan",
                    self.activities(semester, &pupils, &staff)
                );
            }
            if self.has("counseling") {
                part!(
                    self,
                    "bimbingan konseling",
                    self.counseling(&pupils, &staff)
                );
            }
            if self.has("admissions") {
                part!(
                    self,
                    "penerimaan siswa baru",
                    self.admissions(semester, campus.as_ref())
                );
            }
        }
        if self.has("boarding") {
            part!(self, "asrama", self.boarding(&pupils, &staff));
        }
        if self.has("wallet") {
            part!(self, "dompet", self.wallets(&pupils));
        }
        if self.has("courses") {
            part!(self, "program kursus", self.courses(&pupils, &staff));
        }
        part!(self, "pengumuman", self.announcements());
        Ok(())
    }
}

fn same_keys(one: &Map<String, Value>, other: &Map<String, Value>) -> bool {
    one.len() == other.len() && one.keys().all(|key| other.contains_key(key))
}

fn on(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap_or_default()
}

/// Days without lessons in the school year that began in `year`.
pub(super) fn holidays(year: i32) -> Vec<(&'static str, NaiveDate, NaiveDate)> {
    vec![
        ("Hari Kemerdekaan RI", on(year, 8, 17), on(year, 8, 17)),
        (
            "Libur akhir semester ganjil",
            on(year, 12, 21),
            on(year + 1, 1, 3),
        ),
        ("Hari Buruh", on(year + 1, 5, 1), on(year + 1, 5, 1)),
        (
            "Hari Lahir Pancasila",
            on(year + 1, 6, 1),
            on(year + 1, 6, 1),
        ),
        (
            "Libur kenaikan kelas",
            on(year + 1, 6, 22),
            on(year + 1, 6, 30),
        ),
    ]
}

/// `day` at `minute` after midnight in Jakarta.
pub(super) fn at(day: NaiveDate, minute: i64) -> String {
    format!("{day}T{:02}:{:02}:00+07:00", minute / 60, minute % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_holidays_are_valid() {
        assert_eq!(at(on(2026, 12, 31), 425), "2026-12-31T07:05:00+07:00");
        assert!(holidays(2026).iter().all(|(_, from, to)| from <= to));
    }
}
