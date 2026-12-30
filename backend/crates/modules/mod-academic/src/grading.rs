//! Who grades what: the teacher's own classes, the assessment rules set once by the admin, and
//! learning objectives (TP) written by the teachers of a subject.

use super::*;
use edutren_shared::{AuditEntry, AuditRecorder};

pub const ASSESSMENT_KINDS: [&str; 5] = ["FORMATIF", "SUMATIF_LM", "SAS", "SAT", "PRAKTIK"];

/// Weight of a kind before the admin sets one: formative work guides learning and does not
/// count; the end-of-semester kinds exclude each other in one report.
fn default_weight(kind: &str) -> i16 {
    match kind {
        "FORMATIF" => 0,
        "SUMATIF_LM" => 60,
        "PRAKTIK" => 20,
        _ => 40,
    }
}

pub(super) async fn record_change(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    table: &'static str,
    id: Uuid,
    action: &'static str,
    before: Option<Value>,
    after: Option<Value>,
) -> Result<(), AppError> {
    AuditRecorder::record(
        tx,
        AuditEntry {
            actor_user_id: Some(auth.user_id),
            foundation_id: auth.foundation_id,
            institution_id: auth.institution_id,
            entity_table: table,
            entity_id: id,
            action,
            before_state: before,
            after_state: after,
            ip_address: auth.client_ip.as_deref(),
        },
    )
    .await
}

// ---------------------------------------------------------------- the teacher's classes

fn not_the_teacher() -> AppError {
    AppError::forbidden(
        "NOT_SUBJECT_TEACHER",
        Some("FR-EDU-06"),
        "Penilaian diisi oleh guru yang ditugaskan mengajar mapel dan kelas ini.",
    )
}

/// The employee behind the account. Whoever is not an employee here teaches nothing, whatever
/// the role allows, so an admin cannot fill in marks.
pub(super) async fn teacher_of(state: &AppState, auth: &AuthContext) -> Result<Uuid, AppError> {
    auth.linked_employee(&state.pool)
        .await?
        .ok_or_else(not_the_teacher)
}

/// A class the caller teaches, with the subject of the assignment.
#[derive(Debug, Serialize, FromRow)]
pub struct TaughtClass {
    /// The teaching assignment.
    pub id: Uuid,
    pub study_group_id: Uuid,
    pub study_group_name: String,
    pub subject_id: Uuid,
    pub subject: String,
    pub grade_level_id: Uuid,
    pub grade_level_name: String,
    pub period_id: Uuid,
    pub period_name: String,
    #[serde(skip)]
    pub kktp_default: i32,
    /// A lesson of this class is going on right now.
    pub in_session: bool,
    pub current_period: bool,
}

const TAUGHT: &str = r#"
    SELECT a.id, a.study_group_id, g.name AS study_group_name, a.subject_id, s.name AS subject,
           g.grade_level_id, l.name AS grade_level_name, a.period_id, p.name AS period_name,
           s.kktp_default,
           a.period_id = edutren_period_at(a.scope_type, a.scope_id, n.at::date) AS current_period,
           EXISTS (
               SELECT 1 FROM m_academic.edu_schedules c
               WHERE c.period_id = a.period_id AND c.study_group_id = a.study_group_id
                 AND c.employee_id = a.employee_id
                 AND (c.assignment_id = a.id OR c.subject_id = a.subject_id
                      OR lower(c.subject) = lower(s.name))
                 AND n.at::date BETWEEN p.starts_on AND p.ends_on
                 AND EXTRACT(HOUR FROM n.at) * 60 + EXTRACT(MINUTE FROM n.at)
                     BETWEEN c.starts_minute AND c.ends_minute
                 AND edu_schedule_matches_date(
                       n.at::date, c.day_of_week, c.schedule_mode, c.cycle_length,
                       c.active_weeks, c.cycle_anchor_date, c.specific_dates, p.starts_on)
           ) AS in_session
    FROM m_academic.edu_teaching_assignments a
    JOIN m_academic.edu_study_groups g ON g.id = a.study_group_id
    JOIN m_academic.edu_grade_levels l ON l.id = g.grade_level_id
    JOIN m_academic.edu_subjects s ON s.id = a.subject_id
    JOIN m_academic.edu_academic_periods p ON p.id = a.period_id
    CROSS JOIN LATERAL (
        SELECT NOW() AT TIME ZONE COALESCE(
            (SELECT i.timezone FROM core_institutions i WHERE i.id = a.scope_id),
            'Asia/Jakarta') AS at
    ) n
    WHERE a.scope_type = $1 AND a.scope_id = $2 AND a.employee_id = $3 AND a.status = 'ACTIVE'
"#;

/// `GET /teaching-assignments/mine`: classes the caller teaches, the lesson going on now first.
/// Empty for accounts that teach nothing.
pub async fn list_my_classes(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<TaughtClass>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead, Permission::TeachingRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let Some(teacher) = auth.linked_employee(&state.pool).await? else {
        return Ok(Json(ApiResponse::new(Vec::new())));
    };
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, TaughtClass>(&format!(
        "SELECT * FROM ({TAUGHT}) taught
         ORDER BY in_session DESC, current_period DESC NULLS LAST, period_name DESC,
                  subject, study_group_name, id
         LIMIT 200"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(teacher)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// The class named by the assignment, or by group and subject; it must be the caller's own.
pub(super) async fn taught_class(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    teacher: Uuid,
    assignment_id: Option<Uuid>,
    study_group_id: Option<Uuid>,
    subject: Option<&str>,
) -> Result<TaughtClass, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let subject = subject.map(str::trim).filter(|value| !value.is_empty());
    if assignment_id.is_none() && (study_group_id.is_none() || subject.is_none()) {
        return Err(AppError::validation(
            "ACADEMIC_CLASS_REQUIRED",
            Some("FR-EDU-06"),
            "Pilih kelas dan mapel yang Anda ajar.",
            vec![FieldError {
                field: "assignment_id".to_string(),
                issue: "Wajib dipilih.".to_string(),
            }],
        ));
    }
    sqlx::query_as::<_, TaughtClass>(&format!(
        "SELECT * FROM ({TAUGHT}) taught
         WHERE ($4::uuid IS NULL OR id = $4)
           AND ($5::uuid IS NULL OR study_group_id = $5)
           AND ($6::text IS NULL OR lower(subject) = lower($6))
         ORDER BY id LIMIT 1"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(teacher)
    .bind(assignment_id)
    .bind(study_group_id)
    .bind(subject)
    .fetch_optional(conn)
    .await?
    .ok_or_else(not_the_teacher)
}

pub(super) async fn ensure_teaches(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    teacher: Uuid,
    study_group_id: Uuid,
    subject: &str,
) -> Result<(), AppError> {
    taught_class(
        conn,
        auth,
        teacher,
        None,
        Some(study_group_id),
        Some(subject),
    )
    .await
    .map(|_| ())
}

// ---------------------------------------------------------------- assessment rules

/// Weight, KKTP, and remedial policy of one kind of assessment.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct GradeRule {
    pub kind: String,
    pub weight_pct: i16,
    /// Empty: the KKTP of the subject applies.
    pub kktp: Option<i16>,
    pub remedial_policy: String,
    /// `INSTITUTION`, `FOUNDATION`, or `DEFAULT` while nobody set the rule.
    pub source: String,
}

#[derive(Debug, Deserialize)]
pub struct GradeRuleInput {
    pub kind: String,
    pub weight_pct: i16,
    pub kktp: Option<i16>,
    pub remedial_policy: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SaveGradeRulesRequest {
    pub rules: Vec<GradeRuleInput>,
}

/// One rule per kind: the workspace's own, else its Foundation's, else the default.
async fn effective_rules(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
) -> Result<Vec<GradeRule>, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let saved = sqlx::query_as::<_, GradeRule>(
        "SELECT DISTINCT ON (kind) kind, weight_pct, kktp, remedial_policy, scope_type AS source
         FROM m_academic.grd_assessment_rules
         WHERE (scope_type = $1 AND scope_id = $2)
            OR ($3::uuid IS NOT NULL AND scope_type = 'FOUNDATION' AND scope_id = $3)
         ORDER BY kind, (scope_type = $1 AND scope_id = $2) DESC",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(auth.foundation_id)
    .fetch_all(conn)
    .await?;
    Ok(ASSESSMENT_KINDS
        .iter()
        .map(|kind| {
            saved
                .iter()
                .find(|rule| rule.kind == *kind)
                .cloned()
                .unwrap_or_else(|| GradeRule {
                    kind: kind.to_string(),
                    weight_pct: default_weight(kind),
                    kktp: None,
                    remedial_policy: "HIGHEST".to_string(),
                    source: "DEFAULT".to_string(),
                })
        })
        .collect())
}

/// What a new assessment of `kind` stores; the KKTP falls back to the one of the subject.
pub(super) struct AppliedRule {
    pub weight_pct: i16,
    pub kktp: i16,
    pub remedial_policy: String,
}

pub(super) async fn rule_for(
    conn: &mut sqlx::PgConnection,
    auth: &AuthContext,
    kind: &str,
    subject_kktp: i32,
) -> Result<AppliedRule, AppError> {
    let subject_kktp = i16::try_from(subject_kktp).unwrap_or(75);
    let rule = effective_rules(conn, auth)
        .await?
        .into_iter()
        .find(|rule| rule.kind == kind);
    Ok(match rule {
        Some(rule) => AppliedRule {
            weight_pct: rule.weight_pct,
            kktp: rule.kktp.unwrap_or(subject_kktp),
            remedial_policy: rule.remedial_policy,
        },
        None => AppliedRule {
            weight_pct: default_weight(kind),
            kktp: subject_kktp,
            remedial_policy: "HIGHEST".to_string(),
        },
    })
}

pub async fn list_grade_rules(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<GradeRule>>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead, Permission::TeachingRead])?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rules = effective_rules(&mut tx, &auth).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(rules)))
}

/// `PUT /grade-rules`: set once by the admin. Assessments made earlier keep their values, so
/// marks that were already announced do not change.
pub async fn save_grade_rules(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<SaveGradeRulesRequest>,
) -> Result<Json<ApiResponse<Vec<GradeRule>>>, AppError> {
    require_permission(&auth, Permission::Manage)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let refuse = |field: &str, message: &str| {
        AppError::validation(
            "ACADEMIC_GRADE_RULE_INVALID",
            Some("FR-EDU-06"),
            message,
            vec![FieldError {
                field: field.to_string(),
                issue: message.to_string(),
            }],
        )
    };
    let mut rules: Vec<(&'static str, i16, Option<i16>, &'static str)> =
        Vec::with_capacity(req.rules.len());
    for rule in &req.rules {
        let kind = parse_allowed(
            &rule.kind,
            &ASSESSMENT_KINDS,
            "ACADEMIC_GRADE_RULE_INVALID",
            "kind",
        )?;
        if !(0..=100).contains(&rule.weight_pct) {
            return Err(refuse("weight_pct", "Bobot diisi 0 sampai 100."));
        }
        if rule.kktp.is_some_and(|value| !(0..=100).contains(&value)) {
            return Err(refuse("kktp", "KKTP diisi 0 sampai 100."));
        }
        let policy =
            normalize_remedial_policy(rule.remedial_policy.as_deref().unwrap_or("HIGHEST"))
                .ok_or_else(|| refuse("remedial_policy", "Kebijakan remedial tidak dikenal."))?;
        if rules.iter().any(|(seen, ..)| *seen == kind) {
            return Err(refuse("kind", "Setiap jenis penilaian hanya diisi sekali."));
        }
        rules.push((kind, rule.weight_pct, rule.kktp, policy));
    }
    if rules.is_empty() || rules.iter().all(|(_, weight, ..)| *weight == 0) {
        return Err(refuse(
            "weight_pct",
            "Paling sedikit satu jenis penilaian harus berbobot.",
        ));
    }
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = effective_rules(&mut tx, &auth).await?;
    let ids: Vec<Uuid> = rules.iter().map(|_| Uuid::now_v7()).collect();
    let kinds: Vec<&str> = rules.iter().map(|rule| rule.0).collect();
    let weights: Vec<i16> = rules.iter().map(|rule| rule.1).collect();
    let kktps: Vec<Option<i16>> = rules.iter().map(|rule| rule.2).collect();
    let policies: Vec<&str> = rules.iter().map(|rule| rule.3).collect();
    sqlx::query(
        "INSERT INTO m_academic.grd_assessment_rules
            (id, scope_type, scope_id, kind, weight_pct, kktp, remedial_policy)
         SELECT r.id, $1, $2, r.kind, r.weight_pct, r.kktp, r.remedial_policy
         FROM UNNEST($3::uuid[], $4::text[], $5::smallint[], $6::smallint[], $7::text[])
              AS r(id, kind, weight_pct, kktp, remedial_policy)
         ON CONFLICT (scope_type, scope_id, kind) DO UPDATE SET
            weight_pct = EXCLUDED.weight_pct, kktp = EXCLUDED.kktp,
            remedial_policy = EXCLUDED.remedial_policy, updated_at = NOW()",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&ids)
    .bind(&kinds)
    .bind(&weights)
    .bind(&kktps)
    .bind(&policies)
    .execute(&mut *tx)
    .await?;
    let after = effective_rules(&mut tx, &auth).await?;
    record_change(
        &mut tx,
        &auth,
        "grd_assessment_rules",
        scope_id,
        "GRADE_RULES_SAVED",
        serde_json::to_value(&before).ok(),
        serde_json::to_value(&after).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}

// ---------------------------------------------------------------- learning objectives (TP)

/// Phase of Kurikulum Merdeka from the grade name ("VII", "Kelas 7", "X IPA").
fn phase_of(grade: &str) -> Option<&'static str> {
    const ROMAN: [&str; 12] = [
        "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
    ];
    let upper = grade.to_uppercase();
    let grade = upper
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|word| {
            word.parse::<usize>()
                .ok()
                .or_else(|| ROMAN.iter().position(|roman| *roman == word).map(|i| i + 1))
        })?;
    match grade {
        1 | 2 => Some("A"),
        3 | 4 => Some("B"),
        5 | 6 => Some("C"),
        7..=9 => Some("D"),
        10 => Some("E"),
        11 | 12 => Some("F"),
        _ => None,
    }
}

#[derive(Debug, Serialize, FromRow)]
pub struct LearningObjectiveRow {
    pub id: Uuid,
    pub subject: String,
    pub grade_level_id: Uuid,
    pub phase: String,
    pub code: String,
    pub description: String,
    pub sequence: Option<i32>,
    pub created_by_employee_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

const OBJECTIVE_COLUMNS: &str = "id, subject, grade_level_id, phase, code, description, sequence, \
     created_by_employee_id, created_at";

#[derive(Debug, Default, Deserialize)]
pub struct ObjectiveFilter {
    pub subject: Option<String>,
    pub grade_level_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct CreateObjectiveRequest {
    /// Teaching assignment of the caller; subject, grade, and phase follow from it.
    pub assignment_id: Uuid,
    pub description: String,
    /// Empty: the next `TP-n` of the subject and grade.
    pub code: Option<String>,
    /// Only asked when the grade name does not tell the phase.
    pub phase: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateObjectiveRequest {
    pub description: Option<String>,
    pub code: Option<String>,
    pub sequence: Option<i32>,
}

pub async fn list_learning_objectives(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(filter): Query<ObjectiveFilter>,
    Query(page): Query<KeysetQuery>,
) -> Result<Json<PaginatedResponse<LearningObjectiveRow>>, AppError> {
    require_read_permission(&auth, &[Permission::AcademicRead, Permission::TeachingRead])?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let limit = page.clamped_limit();
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let rows = sqlx::query_as::<_, LearningObjectiveRow>(&format!(
        "SELECT {OBJECTIVE_COLUMNS} FROM m_academic.grd_learning_objectives
         WHERE scope_type = $1 AND scope_id = $2
           AND ($3::text IS NULL OR lower(subject) = lower($3))
           AND ($4::uuid IS NULL OR grade_level_id = $4)
           AND ($5::uuid IS NULL OR (subject, phase, COALESCE(sequence, 0), id) >
                (SELECT c.subject, c.phase, COALESCE(c.sequence, 0), c.id
                 FROM m_academic.grd_learning_objectives c WHERE c.id = $5))
         ORDER BY subject, phase, COALESCE(sequence, 0), id LIMIT $6"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(filter.subject.as_deref())
    .bind(filter.grade_level_id)
    .bind(page.cursor)
    .bind(limit + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(PaginatedResponse::from_keyset(rows, limit, |row| {
        row.id
    })))
}

fn objective_text(value: &str) -> Result<String, AppError> {
    clean_text(value, 2000).ok_or_else(|| {
        AppError::validation(
            "ACADEMIC_OBJECTIVE_INVALID",
            Some("FR-EDU-06"),
            "Rumusan tujuan pembelajaran wajib diisi, maksimal 2000 karakter.",
            vec![FieldError {
                field: "description".to_string(),
                issue: "Wajib diisi.".to_string(),
            }],
        )
    })
}

pub async fn create_learning_objective(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<CreateObjectiveRequest>,
) -> Result<Json<ApiResponse<LearningObjectiveRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let description = objective_text(&req.description)?;
    let code = edutren_core::input::optional_text(req.code.as_deref(), "code", 30)?;
    let teacher = teacher_of(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let class = taught_class(&mut tx, &auth, teacher, Some(req.assignment_id), None, None).await?;
    let phase = match (phase_of(&class.grade_level_name), req.phase.as_deref()) {
        (Some(phase), _) => phase,
        (None, asked) => parse_allowed(
            asked.unwrap_or_default(),
            &["A", "B", "C", "D", "E", "F"],
            "ACADEMIC_PHASE_REQUIRED",
            "phase",
        )?,
    };
    // Two teachers of the same subject may add one at the same moment.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!(
            "tp:{scope_id}:{}:{}",
            class.subject, class.grade_level_id
        ))
        .execute(&mut *tx)
        .await?;
    let sequence: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(GREATEST(COALESCE(sequence, 0),
                    COALESCE(substring(code FROM '^TP-([0-9]{1,6})$')::int, 0))), 0) + 1
         FROM m_academic.grd_learning_objectives
         WHERE scope_type = $1 AND scope_id = $2 AND subject = $3 AND grade_level_id = $4",
    )
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&class.subject)
    .bind(class.grade_level_id)
    .fetch_one(&mut *tx)
    .await?;
    let row = sqlx::query_as::<_, LearningObjectiveRow>(&format!(
        "INSERT INTO m_academic.grd_learning_objectives
            (id, scope_type, scope_id, subject, grade_level_id, phase, code, description,
             sequence, created_by_employee_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         RETURNING {OBJECTIVE_COLUMNS}"
    ))
    .bind(Uuid::now_v7())
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(&class.subject)
    .bind(class.grade_level_id)
    .bind(phase)
    .bind(code.unwrap_or_else(|| format!("TP-{sequence}")))
    .bind(description)
    .bind(sequence)
    .bind(teacher)
    .fetch_one(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        "grd_learning_objectives",
        row.id,
        "CREATED",
        None,
        serde_json::to_value(&row).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

/// The objective, when the caller teaches its subject in that grade: teachers of one subject
/// share their objectives.
async fn own_objective(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    auth: &AuthContext,
    teacher: Uuid,
    id: Uuid,
) -> Result<LearningObjectiveRow, AppError> {
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let row = sqlx::query_as::<_, LearningObjectiveRow>(&format!(
        "SELECT {OBJECTIVE_COLUMNS} FROM m_academic.grd_learning_objectives
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3 FOR UPDATE"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(|| {
        AppError::not_found(
            "ACADEMIC_OBJECTIVE_NOT_FOUND",
            "Tujuan pembelajaran tidak ditemukan pada ruang kerja ini.",
        )
    })?;
    let teaches: bool = sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM ({TAUGHT}) taught
                        WHERE lower(subject) = lower($4) AND grade_level_id = $5)"
    ))
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(teacher)
    .bind(&row.subject)
    .bind(row.grade_level_id)
    .fetch_one(&mut **tx)
    .await?;
    if teaches {
        Ok(row)
    } else {
        Err(not_the_teacher())
    }
}

pub async fn update_learning_objective(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateObjectiveRequest>,
) -> Result<Json<ApiResponse<LearningObjectiveRow>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let description = req.description.as_deref().map(objective_text).transpose()?;
    let code = edutren_core::input::optional_text(req.code.as_deref(), "code", 30)?;
    let teacher = teacher_of(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = own_objective(&mut tx, &auth, teacher, id).await?;
    let row = sqlx::query_as::<_, LearningObjectiveRow>(&format!(
        "UPDATE m_academic.grd_learning_objectives SET
            description = COALESCE($4, description), code = COALESCE($5, code),
            sequence = COALESCE($6, sequence), updated_at = NOW()
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
         RETURNING {OBJECTIVE_COLUMNS}"
    ))
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .bind(description)
    .bind(code)
    .bind(req.sequence.filter(|value| *value > 0))
    .fetch_one(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        "grd_learning_objectives",
        id,
        "UPDATED",
        serde_json::to_value(&before).ok(),
        serde_json::to_value(&row).ok(),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

pub async fn delete_learning_objective(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::TeachingWrite)?;
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let teacher = teacher_of(&state, &auth).await?;
    let mut tx = begin_tenant_tx(&state.pool, auth.foundation_id, auth.institution_id).await?;
    let before = own_objective(&mut tx, &auth, teacher, id).await?;
    sqlx::query(
        "DELETE FROM m_academic.grd_learning_objectives
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
    )
    .bind(id)
    .bind(scope_type.as_str())
    .bind(scope_id)
    .execute(&mut *tx)
    .await?;
    record_change(
        &mut tx,
        &auth,
        "grd_learning_objectives",
        id,
        "DELETED",
        serde_json::to_value(&before).ok(),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(json!({ "id": id, "deleted": true }))))
}

#[cfg(test)]
mod tests {
    use super::phase_of;

    #[test]
    fn phase_follows_the_grade() {
        assert_eq!(phase_of("Kelas 1"), Some("A"));
        assert_eq!(phase_of("IV"), Some("B"));
        assert_eq!(phase_of("6"), Some("C"));
        assert_eq!(phase_of("VII"), Some("D"));
        assert_eq!(phase_of("Kelas X IPA"), Some("E"));
        assert_eq!(phase_of("XII"), Some("F"));
        assert_eq!(phase_of("TK A"), None);
    }
}
