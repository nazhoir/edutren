//! Letter requests: students and guardians send them from the portal, the office answers them.
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::post,
};
use chrono::NaiveDate;
use edutren_core::{
    input::{field_error, one_of, optional_text, required_text, today},
    middleware::AuthContext,
    notifications::{self, NotifyEvent},
    permissions::{Permission, require_any_permission, require_permission},
    portal_self::{PortalActor, actor, own_student_id, owned_student_ids},
    rbac::FeatureAction,
    records::{Records, id_of, require_status, text_in, uuid_in},
    refs,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

const REQUESTS: Records = Records {
    module: "letters",
    table: "ltr_requests",
    stamped: true,
    duplicate: "",
};

/// A kind of letter the portal offers. The body and the design stay with the office.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct RequestableTemplate {
    pub id: Uuid,
    pub name: String,
    pub category: String,
    pub description: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ChildChoice {
    pub id: Uuid,
    pub label: String,
}

#[derive(Debug, Deserialize)]
pub struct MyLetterRequest {
    pub template_id: Uuid,
    /// The child a guardian asks for; may be left out when there is only one.
    #[serde(default)]
    pub student_id: Option<Uuid>,
    pub purpose: String,
    #[serde(default)]
    pub needed_by: Option<NaiveDate>,
    #[serde(default)]
    pub note: Option<String>,
}

#[derive(Serialize)]
struct RequestValues {
    template_id: Uuid,
    requester_kind: &'static str,
    requester_name: String,
    requester_user_id: Uuid,
    student_id: Uuid,
    purpose: String,
    needed_by: Option<NaiveDate>,
    note: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/requests/{id}/status", post(answer_request))
}

/// Letters that may be requested from the portal.
pub async fn requestable_templates(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<RequestableTemplate>>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let actor = actor(&state, &auth).await?;
    let rows = sqlx::query_as(
        "SELECT id, name, category, description FROM m_letters.ltr_templates
         WHERE scope_type = $1 AND scope_id = $2 AND status = 'ACTIVE' AND requestable
         ORDER BY name",
    )
    .bind(&actor.scope_type)
    .bind(actor.scope_id)
    .fetch_all(&state.pool)
    .await?;
    Ok(Json(ApiResponse::new(rows)))
}

/// The students this account may request a letter for: the student, or a guardian's children.
pub async fn students_to_ask_for(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ChildChoice>>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let actor = actor(&state, &auth).await?;
    let ids = owned_student_ids(&state, &actor).await?;
    let names = refs::labels(
        &state.pool,
        "students",
        &actor.scope_type,
        actor.scope_id,
        actor.foundation_id,
        &ids,
    )
    .await?;
    let mut rows: Vec<ChildChoice> = names
        .into_iter()
        .map(|(id, label)| ChildChoice { id, label })
        .collect();
    rows.sort_by(|a, b| a.label.cmp(&b.label));
    Ok(Json(ApiResponse::new(rows)))
}

/// Which student the letter is about, checked against the token.
async fn subject_of(
    state: &AppState,
    auth: &AuthContext,
    actor: &PortalActor,
    asked: Option<Uuid>,
) -> Result<(&'static str, Uuid), AppError> {
    let own = own_student_id(state, actor).await?;
    let guardian = auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.eq_ignore_ascii_case("GUARDIAN"));
    if let (Some(own), false) = (own, guardian) {
        return Ok(("SISWA", own));
    }
    let children = owned_student_ids(state, actor).await?;
    match (asked, children.as_slice()) {
        (_, []) => Err(AppError::forbidden(
            "STUDENT_NOT_LINKED",
            None,
            "Akun ini belum terhubung dengan data siswa. Hubungi tata usaha.",
        )),
        (Some(asked), _) if children.contains(&asked) => Ok(("WALI", asked)),
        (None, [only]) => Ok(("WALI", *only)),
        _ => Err(field_error(
            "student_id",
            "STUDENT_REQUIRED",
            "Pilih anak yang membutuhkan surat ini.",
        )),
    }
}

/// A student or guardian asks for a letter; who asks comes from the token, never from the body.
pub async fn request_mine(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<MyLetterRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::PortalSelf)?;
    let actor = actor(&state, &auth).await?;
    let purpose = required_text(&req.purpose, "purpose", 500)?;
    let note = optional_text(req.note.as_deref(), "note", 1000)?;
    if req.needed_by.is_some_and(|date| date < today()) {
        return Err(field_error(
            "needed_by",
            "DATE_IN_PAST",
            "Tanggal ini sudah lewat.",
        ));
    }
    let (requester_kind, student_id) = subject_of(&state, &auth, &actor, req.student_id).await?;

    let mut tx = REQUESTS.begin(&state, &auth, FeatureAction::Create).await?;
    let offered: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM m_letters.ltr_templates
         WHERE id = $1 AND scope_type = $2 AND scope_id = $3
           AND status = 'ACTIVE' AND requestable)",
    )
    .bind(req.template_id)
    .bind(&actor.scope_type)
    .bind(actor.scope_id)
    .fetch_one(&mut *tx)
    .await?;
    if !offered {
        return Err(field_error(
            "template_id",
            "LETTER_NOT_REQUESTABLE",
            "Surat ini tidak dapat diajukan dari portal.",
        ));
    }
    let requester_name: String =
        sqlx::query_scalar("SELECT full_name FROM core_users WHERE id = $1")
            .bind(auth.user_id)
            .fetch_one(&mut *tx)
            .await?;
    let row = REQUESTS
        .insert(
            &mut tx,
            &auth,
            &RequestValues {
                template_id: req.template_id,
                requester_kind,
                requester_name,
                requester_user_id: auth.user_id,
                student_id,
                purpose,
                needed_by: req.needed_by,
                note,
            },
        )
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

#[derive(Debug, Deserialize)]
pub struct AnswerRequest {
    /// `PROCESSING`, `DONE`, or `REJECTED`.
    pub status: String,
    /// What the requester reads: where to pick the letter up, or why it is refused.
    #[serde(default)]
    pub reply: Option<String>,
}

#[derive(Serialize)]
struct AnswerValues {
    status: &'static str,
    reply: Option<String>,
}

/// The words of the notification for each answer.
fn answer_words(status: &str) -> &'static str {
    match status {
        "DONE" => "selesai",
        "REJECTED" => "ditolak",
        _ => "sedang diproses",
    }
}

/// The office answers a request; the requester is told.
pub async fn answer_request(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AnswerRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_any_permission(&auth, &[Permission::LetterProcess, Permission::HrWrite])?;
    let status = one_of(&req.status, "status", &["PROCESSING", "DONE", "REJECTED"])?;
    let reply = optional_text(req.reply.as_deref(), "reply", 1000)?;
    if status == "REJECTED" && reply.is_none() {
        return Err(field_error(
            "reply",
            "REPLY_REQUIRED",
            "Tulis alasan penolakan agar pemohon tahu.",
        ));
    }
    let (scope_type, scope_id) = auth.active_module_scope()?;
    let mut tx = REQUESTS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = REQUESTS.lock(&mut tx, &auth, id).await?;
    require_status(
        &before,
        &["SUBMITTED", "PROCESSING", "APPROVED", "SIGNED"],
        "Ajuan ini sudah selesai atau ditolak.",
    )?;
    let after = REQUESTS
        .update(
            &mut tx,
            &auth,
            &before,
            &AnswerValues {
                status,
                reply: reply.clone(),
            },
        )
        .await?;

    let requester = uuid_in(&after, "requester_user_id").filter(|user| *user != auth.user_id);
    if let Some(user_id) = requester.filter(|_| text_in(&before, "status") != status) {
        let template: Option<String> = sqlx::query_scalar(
            "SELECT name FROM m_letters.ltr_templates
             WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
        )
        .bind(uuid_in(&after, "template_id"))
        .bind(scope_type.as_str())
        .bind(scope_id)
        .fetch_optional(&mut *tx)
        .await?;
        let vars: Map<String, Value> = [
            ("template", json!(template.as_deref().unwrap_or("surat"))),
            ("status", json!(answer_words(status))),
            ("reply", json!(reply.unwrap_or_default())),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
        let (audience, link) = match text_in(&after, "requester_kind") {
            "SISWA" => ("siswa", "/student/letters"),
            "WALI" => ("wali", "/guardian/letters"),
            "PEGAWAI" => ("guru", "/staff/letters"),
            _ => ("guru", "/teacher/letters"),
        };
        notifications::publish(
            &state,
            &mut tx,
            NotifyEvent {
                scope_type,
                scope_id,
                user_id: Some(user_id),
                role_code: None,
                audience,
                kind: "INFO",
                event_code: "letters.request.answered",
                link: Some(link),
                dedupe_key: Some(&format!("letter-request:{}:{status}", id_of(&after))),
                vars,
            },
        )
        .await?;
    }
    tx.commit().await?;
    Ok(Json(ApiResponse::new(after)))
}
