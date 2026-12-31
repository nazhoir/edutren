//! Class promotion and graduation: gather the students with their results, decide, then apply.
//!
//! Applying is what makes the meeting's decisions count: promoted and retained students join their
//! class of the new year, graduates leave with the status `GRADUATED`.
use std::collections::{BTreeSet, HashMap};

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::change_log::{Change, record_change};
use edutren_core::input::{field_error, one_of, optional_text, required_text};
use edutren_core::permissions::{Permission, require_permission};
use edutren_core::registry::ScopeType;
use edutren_core::{
    classes, db::begin_tenant_tx, middleware::AuthContext, people, state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::setup::{INHERITED_SCOPE_FILTER, basic_read_scopes};

/// The system's suggestion only: more weak subjects or a lower attendance is for the meeting.
const WEAK_SUBJECTS_ALLOWED: i64 = 3;
const ATTENDANCE_NEEDED: f64 = 75.0;
const BATCH_COLUMNS: &str =
    "id, name, kind, period_from_id, academic_year_to, status, meeting_on, minutes_number, note";

#[derive(Debug, Serialize, FromRow)]
pub struct PromotionBatchRow {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
    pub period_from_id: Uuid,
    pub academic_year_to: String,
    pub status: String,
    pub meeting_on: Option<NaiveDate>,
    pub minutes_number: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreatePromotionBatchRequest {
    pub name: String,
    pub kind: String,
    pub period_from_id: Uuid,
    pub academic_year_to: String,
    pub meeting_on: Option<NaiveDate>,
    pub minutes_number: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FillRequest {
    /// One class; empty means every class this kind of batch is for.
    #[serde(default)]
    pub study_group_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct DecideRequest {
    /// `SUGGESTION` follows the system, `ALL_PASS` promotes or graduates everyone left.
    pub decision: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/promotions", get(list_promotions).post(create_promotion))
        .route("/promotions/{id}/fill", post(fill_promotion))
        .route("/promotions/{id}/decide", post(decide_promotion))
        .route("/promotions/{id}/apply", post(apply_promotion))
}

async fn list_promotions(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<PromotionBatchRow>>>, AppError> {
    require_permission(&auth, Permission::AcademicRead)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as(&format!(
        "SELECT {BATCH_COLUMNS} FROM m_academic.edu_promotion_batches
         WHERE scope_type = $1 AND scope_id = $2 ORDER BY created_at DESC"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

async fn create_promotion(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreatePromotionBatchRequest>,
) -> Result<Json<ApiResponse<PromotionBatchRow>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(&auth)?;
    let name = required_text(&req.name, "name", 160)?;
    let kind = one_of(&req.kind, "kind", &["KENAIKAN", "KELULUSAN"])?;
    let year_to = required_text(&req.academic_year_to, "academic_year_to", 20)?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    // scope-lint: allow — INHERITED_SCOPE_FILTER keeps it to this workspace and its foundation.
    let known: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM m_academic.edu_academic_periods
                        WHERE {INHERITED_SCOPE_FILTER} AND id = $4)"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(req.period_from_id)
    .fetch_one(&mut *tx)
    .await?;
    if !known {
        return Err(field_error(
            "period_from_id",
            "ACADEMIC_PERIOD_NOT_FOUND",
            "Semester tidak ditemukan pada ruang kerja ini.",
        ));
    }
    let row: PromotionBatchRow = sqlx::query_as(&format!(
        "INSERT INTO m_academic.edu_promotion_batches
            (id, scope_type, scope_id, name, kind, period_from_id, academic_year_to, meeting_on, minutes_number, note)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING {BATCH_COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(name)
    .bind(kind)
    .bind(req.period_from_id)
    .bind(year_to)
    .bind(req.meeting_on)
    .bind(optional_text(req.minutes_number.as_deref(), "minutes_number", 80)?)
    .bind(optional_text(req.note.as_deref(), "note", 2000)?)
    .fetch_one(&mut *tx)
    .await?;
    log(
        &mut tx,
        &auth,
        row.id,
        "PROMOTION_CREATED",
        json!({ "name": row.name, "kind": row.kind }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn log(
    tx: &mut PgConnection,
    auth: &AuthContext,
    id: Uuid,
    action: &'static str,
    after: Value,
) -> Result<(), AppError> {
    record_change(
        tx,
        auth,
        Change {
            action,
            table: "edu_promotion_batches",
            id,
            before: None,
            after: Some(after),
        },
    )
    .await
}

/// The batch, locked, and still open for changes.
async fn open_batch(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    id: Uuid,
) -> Result<PromotionBatchRow, AppError> {
    let batch: PromotionBatchRow = sqlx::query_as(&format!(
        "SELECT {BATCH_COLUMNS} FROM m_academic.edu_promotion_batches
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_PROMOTION_NOT_FOUND",
            "Proses kenaikan tidak ditemukan.",
        )
    })?;
    if batch.status == "APPLIED" {
        return Err(AppError::conflict(
            "ACADEMIC_PROMOTION_APPLIED",
            None,
            "Proses ini sudah diterapkan dan tidak bisa diubah lagi.",
        ));
    }
    Ok(batch)
}

#[derive(Debug, Clone, FromRow)]
struct ClassSpot {
    id: Uuid,
    name: String,
    level: String,
    sequence: i32,
    /// A higher grade exists where this class's grade is defined.
    has_next: bool,
}

async fn home_classes(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    period_id: Uuid,
) -> Result<Vec<ClassSpot>, AppError> {
    Ok(sqlx::query_as(
        "SELECT g.id, g.name, l.name AS level, l.sequence,
                EXISTS (SELECT 1 FROM m_academic.edu_grade_levels n
                        WHERE n.scope_type = l.scope_type AND n.scope_id = l.scope_id
                          AND n.sequence > l.sequence) AS has_next
         FROM m_academic.edu_study_groups g
         JOIN m_academic.edu_grade_levels l ON l.id = g.grade_level_id
         WHERE g.scope_type = $1 AND g.scope_id = $2 AND g.period_id = $3
           AND g.group_type = 'PRIMARY_HOMEROOM'
         ORDER BY l.sequence, g.name",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(period_id)
    .fetch_all(tx)
    .await?)
}

/// First semester of the year the students move into; `None` while it has not been made.
async fn first_period_of_year(
    tx: &mut PgConnection,
    auth: &AuthContext,
    year: &str,
) -> Result<Option<Uuid>, AppError> {
    let (scope_type, scope_id, foundation_id) = basic_read_scopes(auth)?;
    Ok(sqlx::query_scalar(
        "SELECT p.id FROM m_academic.edu_academic_periods p
         JOIN m_academic.edu_academic_years y ON y.id = p.academic_year_id
         WHERE LOWER(TRIM(y.name)) = LOWER(TRIM($4))
           AND ((p.scope_type = $1 AND p.scope_id = $2)
                OR (p.scope_type = 'FOUNDATION' AND p.scope_id = $3))
         ORDER BY (p.scope_id = $2) DESC, p.starts_on LIMIT 1",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(foundation_id)
    .bind(year)
    .fetch_optional(tx)
    .await?)
}

/// What is left of a class name without its grade: `VII A` in grade `VII` gives `A`.
fn parallel<'a>(class: &'a str, level: &str) -> &'a str {
    let class = class.trim();
    let bare = strip_word(class, "kelas").unwrap_or(class);
    let level = strip_word(level.trim(), "kelas").unwrap_or(level.trim());
    strip_word(bare, level)
        .unwrap_or(bare)
        .trim_matches([' ', '-', '.', '/'])
}

/// `text` without `word` in front, unless the word runs on: `VIII A` does not start with `VII`.
fn strip_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let head = text.get(..word.len())?;
    let rest = &text[word.len()..];
    let runs_on = |a: Option<char>, b: Option<char>| match (a, b) {
        (Some(a), Some(b)) => {
            (a.is_ascii_digit() && b.is_ascii_digit())
                || (matches!(a, 'I' | 'V' | 'X' | 'i' | 'v' | 'x')
                    && matches!(b, 'I' | 'V' | 'X' | 'i' | 'v' | 'x'))
        }
        _ => false,
    };
    (!word.is_empty()
        && head.eq_ignore_ascii_case(word)
        && !runs_on(word.chars().last(), rest.chars().next()))
    .then_some(rest)
}

/// The class of the new year for a student who moves up, or stays when `up` is false.
fn next_class<'a>(
    from: &ClassSpot,
    up: bool,
    wanted: Option<&str>,
    classes: &'a [ClassSpot],
) -> Option<&'a ClassSpot> {
    let fits = |class: &&ClassSpot| {
        if up {
            class.sequence > from.sequence
        } else {
            class.sequence == from.sequence
        }
    };
    if let Some(wanted) = wanted.map(str::trim).filter(|name| !name.is_empty())
        && let Some(found) = classes
            .iter()
            .filter(fits)
            .find(|class| class.name.trim().eq_ignore_ascii_case(wanted))
    {
        return Some(found);
    }
    let level = classes.iter().filter(fits).map(|c| c.sequence).min()?;
    let of_level: Vec<&ClassSpot> = classes.iter().filter(|c| c.sequence == level).collect();
    if let [only] = of_level[..] {
        return Some(only);
    }
    let mine = parallel(&from.name, &from.level);
    of_level
        .into_iter()
        .find(|class| parallel(&class.name, &class.level).eq_ignore_ascii_case(mine))
}

#[derive(Debug, Default, Clone, Copy, FromRow)]
struct Results {
    average: Option<f64>,
    weak: i64,
}

/// Average over the subjects of the whole school year, weighted as on the report card.
async fn results(
    tx: &mut PgConnection,
    scope_type: ScopeType,
    scope_id: Uuid,
    periods: &[Uuid],
    students: &[Uuid],
) -> Result<HashMap<Uuid, Results>, AppError> {
    let rows: Vec<(Uuid, Option<f64>, i64)> = sqlx::query_as(
        r#"
        SELECT student_id, ROUND(AVG(score), 2)::float8,
               COUNT(*) FILTER (WHERE score < kktp)
        FROM (
            SELECT student_id, subject,
                   COALESCE(SUM(score * weight) / NULLIF(SUM(weight), 0), AVG(score)) AS score,
                   AVG(kktp) AS kktp
            FROM (
                SELECT sc.student_id, gc.subject, sc.score, gc.kktp,
                       CASE WHEN gc.weight_basis = 'KIND'
                            THEN gc.weight_pct::numeric / COUNT(*) OVER (
                                PARTITION BY sc.student_id, g.id, gc.subject, gc.kind, gc.weight_basis)
                            ELSE gc.weight_pct END AS weight
                FROM m_academic.grd_components gc
                JOIN m_academic.edu_study_groups g ON g.id = gc.study_group_id
                JOIN m_academic.grd_scores sc ON sc.component_id = gc.id
                WHERE gc.scope_type = $1 AND gc.scope_id = $2
                  AND g.period_id = ANY($3) AND sc.student_id = ANY($4)
            ) weighted
            GROUP BY student_id, subject
        ) subjects
        GROUP BY student_id
        "#,
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(periods)
    .bind(students)
    .fetch_all(tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, average, weak)| (id, Results { average, weak }))
        .collect())
}

/// `None` without any score: nothing to base a suggestion on.
fn suggestion(kind: &str, results: Results, attendance: Option<f64>) -> Option<&'static str> {
    results.average?;
    let passes = results.weak <= WEAK_SUBJECTS_ALLOWED
        && attendance.is_none_or(|rate| rate >= ATTENDANCE_NEEDED);
    Some(match (kind, passes) {
        ("KELULUSAN", true) => "LULUS",
        ("KELULUSAN", false) => "TIDAK_LULUS",
        (_, true) => "NAIK",
        (_, false) => "TINGGAL",
    })
}

/// `POST /promotions/{id}/fill`: add the students with their results; decisions already made stay.
async fn fill_promotion(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<FillRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let batch = open_batch(&mut tx, scope_type, scope_id, id).await?;
    let mut classes = home_classes(&mut tx, scope_type, scope_id, batch.period_from_id).await?;
    if let Some(chosen) = req.study_group_id {
        classes.retain(|class| class.id == chosen);
    } else if batch.kind == "KELULUSAN" {
        let last = classes.iter().map(|class| class.sequence).max();
        classes.retain(|class| Some(class.sequence) == last);
    } else {
        classes.retain(|class| class.has_next);
    }
    if classes.is_empty() {
        return Err(AppError::conflict(
            "ACADEMIC_PROMOTION_NO_CLASS",
            None,
            "Tidak ada rombel induk untuk proses ini pada semester asal. Periksa semester asal dan tingkat kelasnya.",
        ));
    }

    let ids: Vec<Uuid> = classes.iter().map(|class| class.id).collect();
    let members: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT student_id, study_group_id FROM m_academic.edu_study_group_memberships
         WHERE study_group_id = ANY($1)",
    )
    .bind(&ids)
    .fetch_all(&mut *tx)
    .await?;
    let active: BTreeSet<Uuid> = people::active_students(&mut *tx, scope_type, scope_id)
        .await?
        .into_iter()
        .map(|(student_id, ..)| student_id)
        .collect();
    let members: Vec<(Uuid, Uuid)> = members
        .into_iter()
        .filter(|(student_id, _)| active.contains(student_id))
        .collect();
    let students: Vec<Uuid> = members.iter().map(|(student_id, _)| *student_id).collect();

    // Both semesters of the school year count, up to the one the meeting is about.
    // scope-lint: allow — the period of the batch, checked when it was made; it may be the foundation's.
    let periods: Vec<(Uuid, NaiveDate, NaiveDate)> = sqlx::query_as(
        "SELECT p.id, p.starts_on, p.ends_on
         FROM m_academic.edu_academic_periods p
         JOIN m_academic.edu_academic_periods base ON base.id = $1
         WHERE p.id = base.id
            OR (p.academic_year_id = base.academic_year_id AND p.starts_on <= base.starts_on)",
    )
    .bind(batch.period_from_id)
    .fetch_all(&mut *tx)
    .await?;
    let period_ids: Vec<Uuid> = periods.iter().map(|(period, ..)| *period).collect();
    let results = results(&mut tx, scope_type, scope_id, &period_ids, &students).await?;
    let (from, to) = (
        periods.iter().map(|(_, start, _)| *start).min(),
        periods.iter().map(|(.., end)| *end).max(),
    );
    let attendance: HashMap<Uuid, f64> = match (from, to) {
        (Some(from), Some(to)) => {
            people::attendance_rates(&mut *tx, scope_type, scope_id, &students, from, to)
                .await?
                .into_iter()
                .collect()
        }
        _ => HashMap::new(),
    };
    let new_classes = match first_period_of_year(&mut tx, &auth, &batch.academic_year_to).await? {
        Some(period) => home_classes(&mut tx, scope_type, scope_id, period).await?,
        None => Vec::new(),
    };

    let mut without_scores = 0;
    for (student_id, class_id) in &members {
        let Some(from) = classes.iter().find(|class| class.id == *class_id) else {
            continue;
        };
        let result = results.get(student_id).copied().unwrap_or_default();
        let rate = attendance.get(student_id).copied();
        let advice = suggestion(&batch.kind, result, rate);
        without_scores += usize::from(advice.is_none());
        let up = !matches!(advice, Some("TINGGAL" | "TIDAK_LULUS"));
        let target = (batch.kind == "KENAIKAN" || !up)
            .then(|| next_class(from, up, None, &new_classes))
            .flatten()
            .map(|class| class.name.as_str());
        sqlx::query(
            "INSERT INTO m_academic.edu_promotion_items
                (id, scope_type, scope_id, batch_id, student_id, from_group_id, to_group_name,
                 average_score, attendance_pct, below_kktp_count, recommendation)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8::float8::numeric, $9::float8::numeric, $10, $11)
             ON CONFLICT (batch_id, student_id) DO UPDATE SET
                from_group_id = EXCLUDED.from_group_id,
                to_group_name = COALESCE(edu_promotion_items.to_group_name, EXCLUDED.to_group_name),
                average_score = EXCLUDED.average_score,
                attendance_pct = EXCLUDED.attendance_pct,
                below_kktp_count = EXCLUDED.below_kktp_count,
                recommendation = EXCLUDED.recommendation,
                updated_at = NOW()",
        )
        .bind(Uuid::now_v7())
        .bind(scope_type.as_str())
        .bind(scope_id)
        .bind(batch.id)
        .bind(student_id)
        .bind(class_id)
        .bind(target)
        .bind(result.average)
        .bind(rate)
        .bind(
            result
                .average
                .map(|_| i32::try_from(result.weak).unwrap_or(i32::MAX)),
        )
        .bind(advice)
        .execute(&mut *tx)
        .await?;
    }
    log(
        &mut tx,
        &auth,
        batch.id,
        "PROMOTION_FILLED",
        json!({ "students": members.len() }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({
        "students": members.len(), "without_scores": without_scores
    }))))
}

/// `POST /promotions/{id}/decide`: one answer for everyone still undecided.
async fn decide_promotion(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<DecideRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let choice = one_of(&req.decision, "decision", &["SUGGESTION", "ALL_PASS"])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let batch = open_batch(&mut tx, scope_type, scope_id, id).await?;
    let pass = (choice == "ALL_PASS").then_some(if batch.kind == "KELULUSAN" {
        "LULUS"
    } else {
        "NAIK"
    });
    let decided = sqlx::query(
        "UPDATE m_academic.edu_promotion_items
         SET decision = COALESCE($2, recommendation), updated_at = NOW()
         WHERE batch_id = $1 AND decision = 'PENDING' AND COALESCE($2, recommendation) IS NOT NULL",
    )
    .bind(batch.id)
    .bind(pass)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    let undecided: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM m_academic.edu_promotion_items
         WHERE batch_id = $1 AND decision = 'PENDING'",
    )
    .bind(batch.id)
    .fetch_one(&mut *tx)
    .await?;
    log(
        &mut tx,
        &auth,
        batch.id,
        "PROMOTION_DECIDED",
        json!({ "choice": choice, "decided": decided }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(
        json!({ "decided": decided, "undecided": undecided }),
    )))
}

#[derive(Debug, FromRow)]
struct Decided {
    student_id: Uuid,
    from_group_id: Option<Uuid>,
    to_group_name: Option<String>,
    decision: String,
}

fn refuse(code: &'static str, message: impl Into<String>) -> AppError {
    AppError::conflict(code, None, message)
}

/// `POST /promotions/{id}/apply`: put every decision into effect, all of them or none.
async fn apply_promotion(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::AcademicWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let batch = open_batch(&mut tx, scope_type, scope_id, id).await?;
    let items: Vec<Decided> = sqlx::query_as(
        "SELECT student_id, from_group_id, to_group_name, decision
         FROM m_academic.edu_promotion_items WHERE batch_id = $1 ORDER BY student_id",
    )
    .bind(batch.id)
    .fetch_all(&mut *tx)
    .await?;
    if items.is_empty() {
        return Err(refuse(
            "ACADEMIC_PROMOTION_EMPTY",
            "Belum ada peserta. Pakai Isi peserta lebih dulu.",
        ));
    }
    let answers: [&str; 2] = if batch.kind == "KELULUSAN" {
        ["LULUS", "TIDAK_LULUS"]
    } else {
        ["NAIK", "TINGGAL"]
    };
    let open = items
        .iter()
        .filter(|item| !answers.contains(&item.decision.as_str()))
        .count();
    if open > 0 {
        return Err(refuse(
            "ACADEMIC_PROMOTION_UNDECIDED",
            format!("{open} siswa belum punya keputusan yang sesuai dengan jenis proses ini."),
        ));
    }

    let active: BTreeSet<Uuid> = people::active_students(&mut *tx, scope_type, scope_id)
        .await?
        .into_iter()
        .map(|(student_id, ..)| student_id)
        .collect();
    let (items, gone): (Vec<_>, Vec<_>) = items
        .into_iter()
        .partition(|item| active.contains(&item.student_id));
    let (graduates, movers): (Vec<_>, Vec<_>) =
        items.into_iter().partition(|item| item.decision == "LULUS");

    let mut plan: Vec<(Uuid, Uuid)> = Vec::new();
    if !movers.is_empty() {
        let year = &batch.academic_year_to;
        let period = first_period_of_year(&mut tx, &auth, year)
            .await?
            .ok_or_else(|| {
                refuse(
                    "ACADEMIC_PROMOTION_NO_YEAR",
                    format!("Tahun ajaran {year} beserta semesternya belum dibuat."),
                )
            })?;
        let old = home_classes(&mut tx, scope_type, scope_id, batch.period_from_id).await?;
        let new = home_classes(&mut tx, scope_type, scope_id, period).await?;
        let mut lost = Vec::new();
        for item in &movers {
            let from = old
                .iter()
                .find(|class| Some(class.id) == item.from_group_id);
            let up = item.decision == "NAIK";
            match from.and_then(|from| next_class(from, up, item.to_group_name.as_deref(), &new)) {
                Some(class) => plan.push((class.id, item.student_id)),
                None => lost.push(item.student_id),
            }
        }
        if !lost.is_empty() {
            let mut names: Vec<String> =
                people::student_labels(&mut *tx, scope_type, scope_id, &lost)
                    .await?
                    .into_iter()
                    .map(|(_, name, _)| name)
                    .collect();
            names.sort();
            let more = names.len().saturating_sub(5);
            names.truncate(5);
            let rest = if more > 0 {
                format!(" dan {more} siswa lain")
            } else {
                String::new()
            };
            return Err(refuse(
                "ACADEMIC_PROMOTION_NO_TARGET",
                format!(
                    "Rombel tujuan di tahun ajaran {year} belum ada untuk {}{rest}. Buat rombelnya, atau isi Rombel tujuan pada keputusan siswa dengan nama rombel yang tepat.",
                    names.join(", ")
                ),
            ));
        }
        // Classes in one order, students ascending: see `classes::Class`.
        plan.sort_unstable();
        let mut class: Option<classes::Class> = None;
        for (class_id, student_id) in &plan {
            if class.as_ref().is_none_or(|current| current.id != *class_id) {
                class = Some(classes::lock(&mut tx, scope_type, scope_id, *class_id).await?);
            }
            let target = class.as_ref().expect("kelas tujuan terkunci");
            let there: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM m_academic.edu_study_group_memberships
                                WHERE study_group_id = $1 AND student_id = $2)",
            )
            .bind(class_id)
            .bind(student_id)
            .fetch_one(&mut *tx)
            .await?;
            if !there {
                classes::join(&mut tx, scope_type, scope_id, target, *student_id, true).await?;
            }
        }
    }
    let graduates: Vec<Uuid> = graduates.iter().map(|item| item.student_id).collect();
    people::graduate_students(&mut tx, scope_type, scope_id, &graduates).await?;
    for student_id in &graduates {
        record_change(
            &mut tx,
            &auth,
            Change {
                action: "STATUS_CHANGED",
                table: "mod_students",
                id: *student_id,
                before: Some(json!({ "status": "ACTIVE" })),
                after: Some(json!({ "status": "GRADUATED", "promotion_id": batch.id })),
            },
        )
        .await?;
    }
    sqlx::query(
        "UPDATE m_academic.edu_promotion_batches
         SET status = 'APPLIED', updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(batch.id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    let outcome = json!({
        "status": "APPLIED",
        "moved": plan.len(),
        "graduated": graduates.len(),
        "skipped": gone.len(),
    });
    log(
        &mut tx,
        &auth,
        batch.id,
        "PROMOTION_APPLIED",
        outcome.clone(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(outcome)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(name: &str, level: &str, sequence: i32) -> ClassSpot {
        ClassSpot {
            id: Uuid::now_v7(),
            name: name.into(),
            level: level.into(),
            sequence,
            has_next: true,
        }
    }

    #[test]
    fn the_parallel_class_is_found_by_its_letter() {
        let new = [
            spot("VII A", "VII", 7),
            spot("VII B", "VII", 7),
            spot("VIII A", "VIII", 8),
            spot("VIII B", "VIII", 8),
            spot("IX A", "IX", 9),
        ];
        let from = spot("VII B", "VII", 7);
        let name = |up, wanted| next_class(&from, up, wanted, &new).map(|c| c.name.as_str());
        assert_eq!(name(true, None), Some("VIII B"));
        assert_eq!(name(false, None), Some("VII B"));
        assert_eq!(name(true, Some("viii a")), Some("VIII A"));
        // A class of the wrong grade is not where a retained student goes.
        assert_eq!(name(false, Some("VIII A")), Some("VII B"));
        let odd = spot("VII C", "VII", 7);
        assert!(next_class(&odd, true, None, &new).is_none());
        assert!(next_class(&spot("IX A", "IX", 9), true, None, &new).is_none());
    }

    #[test]
    fn grade_names_are_not_cut_in_the_middle() {
        assert_eq!(parallel("10 IPA 1", "10"), "IPA 1");
        assert_eq!(parallel("Kelas 7-A", "Kelas 7"), "A");
        assert_eq!(parallel("VIII A", "VII"), "VIII A");
        assert_eq!(parallel("Abu Bakar", "1"), "Abu Bakar");
    }

    #[test]
    fn suggestions_need_scores() {
        let good = Results {
            average: Some(81.0),
            weak: 3,
        };
        assert_eq!(suggestion("KENAIKAN", good, None), Some("NAIK"));
        assert_eq!(suggestion("KENAIKAN", good, Some(60.0)), Some("TINGGAL"));
        assert_eq!(suggestion("KELULUSAN", good, Some(90.0)), Some("LULUS"));
        assert_eq!(suggestion("KENAIKAN", Results::default(), Some(99.0)), None);
    }
}
