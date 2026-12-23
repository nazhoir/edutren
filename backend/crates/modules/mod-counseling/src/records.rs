//! What counselors write down besides sessions and cases: referrals to other professionals,
//! behavior contracts, classical services, and anecdotal notes.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::NaiveDate;
use edutren_core::{
    input::{field_error, not_in_future, one_of, optional_text, required_text, today},
    middleware::AuthContext,
    permissions::{Permission, require_permission, require_read_permission},
    rbac::FeatureAction,
    records::{Records, deleted, require_status, text_in},
    refs::ensure_reference,
    state::AppState,
};
use edutren_shared::{ApiResponse, AppError, ListQuery, PaginatedResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

const REFERRALS: Records = Records {
    module: "counseling",
    table: "bk_referrals",
    stamped: true,
    duplicate: "",
};
const BEHAVIOR_CONTRACTS: Records = Records {
    module: "counseling",
    table: "bk_behavior_contracts",
    stamped: true,
    duplicate: "",
};
const CLASSICAL_SERVICES: Records = Records {
    module: "counseling",
    table: "bk_classical_services",
    stamped: true,
    duplicate: "",
};
const ANECDOTAL_NOTES: Records = Records {
    module: "counseling",
    table: "bk_anecdotal_notes",
    stamped: false,
    duplicate: "",
};

/// Longest story one field takes.
const STORY: usize = 5000;

const REFERRAL_KINDS: &[&str] = &[
    "PSIKOLOG",
    "PSIKIATER",
    "PUSKESMAS",
    "KEPOLISIAN",
    "UPTD_PPA",
    "WALI_KELAS",
    "ORANG_TUA",
];
const METHODS: &[&str] = &["CERAMAH", "DISKUSI", "PERMAINAN", "SIMULASI", "STUDI_KASUS"];

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/referrals", get(list_referrals).post(create_referral))
        .route(
            "/referrals/{id}",
            get(show_referral)
                .patch(update_referral)
                .delete(delete_referral),
        )
        .route("/referrals/{id}/status", post(set_referral_status))
        .route(
            "/behavior-contracts",
            get(list_behavior_contracts).post(create_behavior_contract),
        )
        .route(
            "/behavior-contracts/{id}",
            get(show_behavior_contract)
                .patch(update_behavior_contract)
                .delete(delete_behavior_contract),
        )
        .route(
            "/behavior-contracts/{id}/status",
            post(set_behavior_contract_status),
        )
        .route(
            "/classical-services",
            get(list_classical_services).post(create_classical_service),
        )
        .route(
            "/classical-services/{id}",
            get(show_classical_service)
                .patch(update_classical_service)
                .delete(delete_classical_service),
        )
        .route(
            "/classical-services/{id}/status",
            post(set_classical_service_status),
        )
        .route(
            "/anecdotal-notes",
            get(list_anecdotal_notes).post(create_anecdotal_note),
        )
        .route(
            "/anecdotal-notes/{id}",
            get(show_anecdotal_note)
                .patch(update_anecdotal_note)
                .delete(delete_anecdotal_note),
        )
}

/// The rows of one student.
#[derive(Debug, Deserialize)]
pub struct StudentFilter {
    student_id: Option<Uuid>,
}

/// The new status alone, or with it the text that explains it.
#[derive(Serialize)]
struct StatusValue {
    status: &'static str,
}

// Referrals

#[derive(Debug, Deserialize)]
pub struct ReferralRequest {
    pub student_id: Uuid,
    pub kind: String,
    pub referred_to: String,
    pub reason: String,
    pub referred_on: Option<NaiveDate>,
}

#[derive(Serialize)]
struct ReferralValues {
    student_id: Uuid,
    kind: &'static str,
    referred_to: String,
    reason: String,
    referred_on: NaiveDate,
}

/// `outcome` is what the referral led to; closing one needs it.
#[derive(Debug, Deserialize)]
pub struct ReferralStatusRequest {
    pub status: String,
    pub outcome: Option<String>,
}

#[derive(Serialize)]
struct ReferralOutcome {
    status: &'static str,
    outcome: Option<String>,
}

impl ReferralRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<ReferralValues, AppError> {
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        Ok(ReferralValues {
            student_id: self.student_id,
            kind: one_of(&self.kind, "kind", REFERRAL_KINDS)?,
            referred_to: required_text(&self.referred_to, "referred_to", 200)?,
            reason: required_text(&self.reason, "reason", STORY)?,
            referred_on: not_in_future(self.referred_on.unwrap_or_else(today), "referred_on")?,
        })
    }
}

async fn list_referrals(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<StudentFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    REFERRALS
        .list(&state, &auth, &query, &[("student_id", only.student_id)])
        .await
}

async fn show_referral(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    REFERRALS.show(&state, &auth, id).await
}

async fn create_referral(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ReferralRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = REFERRALS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = REFERRALS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_referral(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReferralRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = REFERRALS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = REFERRALS.lock(&mut tx, &auth, id).await?;
    require_status(
        &before,
        &["OPEN", "IN_PROGRESS"],
        "Rujukan yang sudah selesai tidak dapat diubah. Buka lagi dulu.",
    )?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = REFERRALS.update(&mut tx, &auth, &before, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_referral(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = REFERRALS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = REFERRALS.lock(&mut tx, &auth, id).await?;
    require_status(
        &before,
        &["OPEN"],
        "Rujukan yang sudah ditindaklanjuti tidak dapat dihapus.",
    )?;
    REFERRALS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

async fn set_referral_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ReferralStatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = REFERRALS.begin(&state, &auth, FeatureAction::Edit).await?;
    let before = REFERRALS.lock(&mut tx, &auth, id).await?;
    let status = one_of(&req.status, "status", &["OPEN", "IN_PROGRESS", "CLOSED"])?;
    let outcome = optional_text(req.outcome.as_deref(), "outcome", STORY)?;
    if status == "CLOSED" && outcome.is_none() {
        return Err(field_error(
            "outcome",
            "COUNSELING_OUTCOME_REQUIRED",
            "Tulis hasil rujukan sebelum menutupnya.",
        ));
    }
    // Reopening keeps the outcome that was written before.
    let row = if outcome.is_some() {
        let values = ReferralOutcome { status, outcome };
        REFERRALS.update(&mut tx, &auth, &before, &values).await?
    } else {
        REFERRALS
            .update(&mut tx, &auth, &before, &StatusValue { status })
            .await?
    };
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

// Behavior contracts

#[derive(Debug, Deserialize)]
pub struct BehaviorContractRequest {
    pub student_id: Uuid,
    pub agreed_on: Option<NaiveDate>,
    pub commitments: String,
    pub review_on: Option<NaiveDate>,
}

#[derive(Serialize)]
struct BehaviorContractValues {
    student_id: Uuid,
    agreed_on: NaiveDate,
    commitments: String,
    review_on: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct ContractStatusRequest {
    pub status: String,
}

impl BehaviorContractRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
    ) -> Result<BehaviorContractValues, AppError> {
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        let agreed_on = not_in_future(self.agreed_on.unwrap_or_else(today), "agreed_on")?;
        if self.review_on.is_some_and(|review| review < agreed_on) {
            return Err(field_error(
                "review_on",
                "COUNSELING_REVIEW_BEFORE_START",
                "Tanggal tinjau tidak boleh sebelum tanggal kesepakatan.",
            ));
        }
        Ok(BehaviorContractValues {
            student_id: self.student_id,
            agreed_on,
            commitments: required_text(&self.commitments, "commitments", STORY)?,
            review_on: self.review_on,
        })
    }
}

async fn list_behavior_contracts(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<StudentFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    BEHAVIOR_CONTRACTS
        .list(&state, &auth, &query, &[("student_id", only.student_id)])
        .await
}

async fn show_behavior_contract(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    BEHAVIOR_CONTRACTS.show(&state, &auth, id).await
}

async fn create_behavior_contract(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<BehaviorContractRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = BEHAVIOR_CONTRACTS
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = BEHAVIOR_CONTRACTS.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_behavior_contract(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<BehaviorContractRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = BEHAVIOR_CONTRACTS
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = BEHAVIOR_CONTRACTS.lock(&mut tx, &auth, id).await?;
    require_status(
        &before,
        &["ACTIVE"],
        "Kontrak yang sudah dinilai tidak dapat diubah. Aktifkan lagi dulu.",
    )?;
    let values = req.checked(&mut tx, &auth).await?;
    let row = BEHAVIOR_CONTRACTS
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_behavior_contract(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = BEHAVIOR_CONTRACTS
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = BEHAVIOR_CONTRACTS.lock(&mut tx, &auth, id).await?;
    require_status(
        &before,
        &["ACTIVE"],
        "Kontrak yang sudah dinilai tidak dapat dihapus.",
    )?;
    BEHAVIOR_CONTRACTS.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

async fn set_behavior_contract_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ContractStatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = BEHAVIOR_CONTRACTS
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = BEHAVIOR_CONTRACTS.lock(&mut tx, &auth, id).await?;
    let status = one_of(&req.status, "status", &["ACTIVE", "FULFILLED", "BROKEN"])?;
    let row = BEHAVIOR_CONTRACTS
        .update(&mut tx, &auth, &before, &StatusValue { status })
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

// Classical services

#[derive(Debug, Deserialize)]
pub struct ClassicalServiceRequest {
    pub program_id: Option<Uuid>,
    pub study_group_id: Uuid,
    pub held_on: NaiveDate,
    pub topic: String,
    pub method: String,
    /// The counselor who holds it; without one, the counselor who writes it down.
    pub counselor_employee_id: Option<Uuid>,
    pub evaluation_process: Option<String>,
    pub evaluation_result: Option<String>,
}

#[derive(Serialize)]
struct ClassicalServiceValues {
    program_id: Option<Uuid>,
    study_group_id: Uuid,
    held_on: NaiveDate,
    topic: String,
    method: &'static str,
    counselor_employee_id: Option<Uuid>,
    evaluation_process: Option<String>,
    evaluation_result: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ClassicalServiceStatusRequest {
    pub status: String,
    pub evaluation_process: Option<String>,
    pub evaluation_result: Option<String>,
}

#[derive(Serialize)]
struct ClassicalServiceResult {
    status: &'static str,
    evaluation_process: Option<String>,
    evaluation_result: Option<String>,
}

impl ClassicalServiceRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        own: Option<Uuid>,
    ) -> Result<ClassicalServiceValues, AppError> {
        for (source, field, id) in [
            ("m_counseling.bk_programs", "program_id", self.program_id),
            ("study-groups", "study_group_id", Some(self.study_group_id)),
            (
                "employees",
                "counselor_employee_id",
                self.counselor_employee_id,
            ),
        ] {
            ensure_reference(&mut **tx, source, field, auth, id).await?;
        }
        Ok(ClassicalServiceValues {
            program_id: self.program_id,
            study_group_id: self.study_group_id,
            held_on: self.held_on,
            topic: required_text(&self.topic, "topic", 200)?,
            method: one_of(&self.method, "method", METHODS)?,
            counselor_employee_id: self.counselor_employee_id.or(own),
            evaluation_process: optional_text(
                self.evaluation_process.as_deref(),
                "evaluation_process",
                STORY,
            )?,
            evaluation_result: optional_text(
                self.evaluation_result.as_deref(),
                "evaluation_result",
                STORY,
            )?,
        })
    }
}

/// Narrows the list to one parent record.
#[derive(Debug, Deserialize)]
pub struct ClassicalServiceFilter {
    program_id: Option<Uuid>,
    study_group_id: Option<Uuid>,
}

async fn list_classical_services(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<ClassicalServiceFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    CLASSICAL_SERVICES
        .list(
            &state,
            &auth,
            &query,
            &[
                ("program_id", only.program_id),
                ("study_group_id", only.study_group_id),
            ],
        )
        .await
}

async fn show_classical_service(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    CLASSICAL_SERVICES.show(&state, &auth, id).await
}

async fn create_classical_service(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<ClassicalServiceRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let own = auth.linked_employee(&state.pool).await?;
    let mut tx = CLASSICAL_SERVICES
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth, own).await?;
    let row = CLASSICAL_SERVICES.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_classical_service(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ClassicalServiceRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = CLASSICAL_SERVICES
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = CLASSICAL_SERVICES.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth, None).await?;
    let row = CLASSICAL_SERVICES
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_classical_service(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = CLASSICAL_SERVICES
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = CLASSICAL_SERVICES.lock(&mut tx, &auth, id).await?;
    require_status(
        &before,
        &["PLANNED"],
        "Layanan yang sudah terlaksana tidak dapat dihapus.",
    )?;
    CLASSICAL_SERVICES.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}

async fn set_classical_service_status(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<ClassicalServiceStatusRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = CLASSICAL_SERVICES
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = CLASSICAL_SERVICES.lock(&mut tx, &auth, id).await?;
    let status = one_of(&req.status, "status", &["PLANNED", "DONE"])?;
    if status == "DONE" {
        let held_on = text_in(&before, "held_on")
            .parse()
            .unwrap_or_else(|_| today());
        not_in_future(held_on, "status")?;
    }
    // Text that is left out stays as it was written before.
    let kept = |new: Option<String>, column: &str| {
        new.or_else(|| Some(text_in(&before, column).to_string()).filter(|text| !text.is_empty()))
    };
    let values = ClassicalServiceResult {
        status,
        evaluation_process: kept(
            optional_text(
                req.evaluation_process.as_deref(),
                "evaluation_process",
                STORY,
            )?,
            "evaluation_process",
        ),
        evaluation_result: kept(
            optional_text(req.evaluation_result.as_deref(), "evaluation_result", STORY)?,
            "evaluation_result",
        ),
    };
    let row = CLASSICAL_SERVICES
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

// Anecdotal notes

#[derive(Debug, Deserialize)]
pub struct AnecdotalNoteRequest {
    pub student_id: Uuid,
    pub observed_on: Option<NaiveDate>,
    pub situation: String,
    pub behavior: String,
    /// Who saw it; without one, the counselor who writes it down.
    pub observer_employee_id: Option<Uuid>,
}

#[derive(Serialize)]
struct AnecdotalNoteValues {
    student_id: Uuid,
    observed_on: NaiveDate,
    situation: String,
    behavior: String,
    observer_employee_id: Option<Uuid>,
}

impl AnecdotalNoteRequest {
    async fn checked(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        auth: &AuthContext,
        own: Option<Uuid>,
    ) -> Result<AnecdotalNoteValues, AppError> {
        ensure_reference(
            &mut **tx,
            "students",
            "student_id",
            auth,
            Some(self.student_id),
        )
        .await?;
        ensure_reference(
            &mut **tx,
            "employees",
            "observer_employee_id",
            auth,
            self.observer_employee_id,
        )
        .await?;
        Ok(AnecdotalNoteValues {
            student_id: self.student_id,
            observed_on: not_in_future(self.observed_on.unwrap_or_else(today), "observed_on")?,
            situation: required_text(&self.situation, "situation", STORY)?,
            behavior: required_text(&self.behavior, "behavior", STORY)?,
            observer_employee_id: self.observer_employee_id.or(own),
        })
    }
}

async fn list_anecdotal_notes(
    State(state): State<AppState>,
    auth: AuthContext,
    Query(query): Query<ListQuery>,
    Query(only): Query<StudentFilter>,
) -> Result<Json<PaginatedResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    ANECDOTAL_NOTES
        .list(&state, &auth, &query, &[("student_id", only.student_id)])
        .await
}

async fn show_anecdotal_note(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_read_permission(&auth, &[Permission::CounselingRead])?;
    ANECDOTAL_NOTES.show(&state, &auth, id).await
}

async fn create_anecdotal_note(
    State(state): State<AppState>,
    auth: AuthContext,
    Json(req): Json<AnecdotalNoteRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let own = auth.linked_employee(&state.pool).await?;
    let mut tx = ANECDOTAL_NOTES
        .begin(&state, &auth, FeatureAction::Create)
        .await?;
    let values = req.checked(&mut tx, &auth, own).await?;
    let row = ANECDOTAL_NOTES.insert(&mut tx, &auth, &values).await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn update_anecdotal_note(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
    Json(req): Json<AnecdotalNoteRequest>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = ANECDOTAL_NOTES
        .begin(&state, &auth, FeatureAction::Edit)
        .await?;
    let before = ANECDOTAL_NOTES.lock(&mut tx, &auth, id).await?;

    let values = req.checked(&mut tx, &auth, None).await?;
    let row = ANECDOTAL_NOTES
        .update(&mut tx, &auth, &before, &values)
        .await?;
    tx.commit().await?;
    Ok(Json(ApiResponse::new(row)))
}

async fn delete_anecdotal_note(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Value>>, AppError> {
    require_permission(&auth, Permission::CounselingWrite)?;
    let mut tx = ANECDOTAL_NOTES
        .begin(&state, &auth, FeatureAction::Delete)
        .await?;
    let before = ANECDOTAL_NOTES.lock(&mut tx, &auth, id).await?;

    ANECDOTAL_NOTES.delete(&mut tx, &auth, &before).await?;
    tx.commit().await?;
    Ok(deleted())
}
