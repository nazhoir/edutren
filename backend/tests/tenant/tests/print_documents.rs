//! Printing administrative documents: the print profile read by every member, letter
//! drafts from the letter editor, card designs and card print data, and report card
//! print data. Uses a real database; skipped when `DATABASE_URL` is not set.

mod common;

use axum::{
    Json,
    extract::{Path, Query, State},
};
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn auth(scope_id: Uuid, role: &str) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some(role.to_string()),
        permissions: None,
        is_superadmin: false,
        token_version: 0,
        client_platform: ClientPlatform::Web,
        brand_app_id: None,
        client_ip: None,
        user_agent: None,
    }
}

fn tenant_for(scope_id: Uuid) -> TenantContext {
    TenantContext {
        foundation_id: None,
        institution_id: Some(scope_id),
        bypass: false,
    }
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

fn code<T>(result: &Result<T, AppError>) -> String {
    match result {
        Ok(_) => "OK".to_string(),
        Err(err) => format!("{err:?}"),
    }
}

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("print tests skipped: DATABASE_URL is not set");
        return None;
    };
    let pool = create_pg_pool(&url, 10).await.expect("test database");
    common::migrate(&url).await;
    let state = AppState::new(pool.clone(), AppConfig::from_env().expect("test config"));
    Some((state, pool))
}

async fn exec(pool: &PgPool, sql: &str, binds: &[Uuid]) {
    let mut q = sqlx::query(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.execute(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// A person with a student record in `scope`; returns (person_id, student_id).
async fn student(pool: &PgPool, scope: Uuid, name: &str, nis: &str) -> (Uuid, Uuid) {
    let person = Uuid::now_v7();
    let student = Uuid::now_v7();
    let nik = format!("{:016}", person.as_u128() % 10_000_000_000_000_000);
    sqlx::query(
        "INSERT INTO core_institutions (id, governance_mode, category, code, name)
         VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Sekolah Uji') ON CONFLICT (id) DO NOTHING",
    )
    .bind(scope)
    .bind(format!("P{}", &scope.simple().to_string()[20..]))
    .execute(pool)
    .await
    .expect("institution");
    sqlx::query(
        "INSERT INTO core_persons (id, nik, full_name, birth_date, owner_institution_id)
         VALUES ($1, $2, $3, '2012-01-01', $4)",
    )
    .bind(person)
    .bind(&nik)
    .bind(name)
    .bind(scope)
    .execute(pool)
    .await
    .expect("person");
    sqlx::query(
        "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date, grade, nis, nisn, person_id)
         VALUES ($1, 'INSTITUTION', $2, $3, $4, '2012-01-01', 'VII', $5, '0012345678', $6)",
    )
    .bind(student)
    .bind(scope)
    .bind(&nik)
    .bind(name)
    .bind(nis)
    .bind(person)
    .execute(pool)
    .await
    .expect("student");
    (person, student)
}

#[tokio::test]
async fn print_profile_is_readable_by_every_member() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let profile = json!({
        "paper": "F4", "orientation": "portrait",
        "margin_mm": {"top": 20, "right": 20, "bottom": 20, "left": 25},
        "font_family": "times_new_roman", "font_size_pt": 12, "line_height": 1.5,
        "letterhead": {"enabled": true, "lines": [{"text": "MTS CONTOH", "size": "xl", "bold": true}]}
    });
    edutren_core::print_profile::validate(&profile).expect("valid profile");
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_settings (id, scope_type, scope_id, setting_key, value) VALUES (gen_random_uuid(), 'INSTITUTION', $1, 'print_profile', $2)",
        )
        .bind(scope)
        .bind(&profile)
        .execute(&pool)
        .await
        .expect("setting");
    })
    .await;

    let read = tenant::scope(
        tenant_for(scope),
        edutren_core::print_profile::get_profile(State(state.clone()), auth(scope, "TEACHER")),
    )
    .await
    .expect("teacher reads the profile");
    assert_eq!(read.0.data.value.as_ref().unwrap()["paper"], "F4");

    // Another workspace sees nothing.
    let other = Uuid::now_v7();
    let empty = tenant::scope(
        tenant_for(other),
        edutren_core::print_profile::get_profile(State(state), auth(other, "TEACHER")),
    )
    .await
    .expect("empty profile");
    assert!(empty.0.data.value.is_none());
}

#[tokio::test]
async fn letter_editor_drafts_are_editable_until_processed() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let other = Uuid::now_v7();
    let template = Uuid::now_v7();
    let foreign_template = Uuid::now_v7();
    tenant::scope(bypass(), async {
        for (id, owner) in [(template, scope), (foreign_template, other)] {
            exec(
                &pool,
                "INSERT INTO ltr_templates (id, scope_type, scope_id, name, category, classification_code, body, signer_role)
                 VALUES ($1, 'INSTITUTION', $2, 'Undangan rapat', 'UNDANGAN', '005', '<p>Isi</p>', 'Kepala Madrasah')",
                &[id, owner],
            )
            .await;
        }
    })
    .await;
    let t = tenant_for(scope);
    let admin = auth(scope, "ADMIN");
    tenant::scope(bypass(), async {
        sqlx::query("INSERT INTO core_users (id, email, full_name, password_hash) VALUES ($1, $2, 'Tata Usaha', 'x')")
            .bind(admin.user_id)
            .bind(format!("tu-{}@example.test", admin.user_id.simple()))
            .execute(&pool)
            .await
            .expect("user");
    })
    .await;
    let request = |template_id: Uuid| {
        serde_json::from_value::<mod_letters::CreateRequest>(json!({
            "title": "Undangan rapat wali murid",
            "body": "<p>Dengan hormat, {{tujuan}}</p>",
            "kind": "UNDANGAN",
            "template_id": template_id,
            "recipient": "Wali murid kelas VII",
            "classification_code": "005",
            "letter_date": "2026-12-21"
        }))
        .unwrap()
    };

    let foreign = tenant::scope(
        t,
        mod_letters::create(
            State(state.clone()),
            admin.clone(),
            Json(request(foreign_template)),
        ),
    )
    .await;
    assert!(
        code(&foreign).contains("LETTER_TEMPLATE_NOT_FOUND"),
        "{}",
        code(&foreign)
    );

    let created = tenant::scope(
        t,
        mod_letters::create(State(state.clone()), admin.clone(), Json(request(template))),
    )
    .await
    .expect("create letter")
    .0
    .data;
    assert_eq!(created.status, "DRAFT");
    assert_eq!(created.template_id, Some(template));
    assert_eq!(created.recipient.as_deref(), Some("Wali murid kelas VII"));
    assert!(!created.letter_number.is_empty());

    let patch = serde_json::from_value::<mod_letters::UpdateRequest>(json!({
        "body": "<p>Isi baru</p>", "recipient": "Bapak/Ibu guru"
    }))
    .unwrap();
    let updated = tenant::scope(
        t,
        mod_letters::update_letter(
            State(state.clone()),
            admin.clone(),
            Path(created.id),
            Json(patch),
        ),
    )
    .await
    .expect("edit draft")
    .0
    .data;
    assert_eq!(updated.body, "<p>Isi baru</p>");
    assert_eq!(updated.recipient.as_deref(), Some("Bapak/Ibu guru"));
    assert_eq!(updated.letter_number, created.letter_number);

    tenant::scope(bypass(), async {
        exec(
            &pool,
            "UPDATE mod_letters SET status = 'APPROVED' WHERE id = $1",
            &[created.id],
        )
        .await;
    })
    .await;
    let frozen = tenant::scope(
        t,
        mod_letters::update_letter(
            State(state.clone()),
            admin.clone(),
            Path(created.id),
            Json(serde_json::from_value(json!({ "title": "Ubah" })).unwrap()),
        ),
    )
    .await;
    assert!(
        code(&frozen).contains("LETTER_NOT_EDITABLE"),
        "{}",
        code(&frozen)
    );

    // Another workspace cannot read the letter.
    let other_read = tenant::scope(
        tenant_for(other),
        mod_letters::get_letter(State(state.clone()), auth(other, "ADMIN"), Path(created.id)),
    )
    .await;
    assert!(
        code(&other_read).contains("LETTER_NOT_FOUND"),
        "{}",
        code(&other_read)
    );

    // Teachers without letter rights cannot write.
    let teacher = tenant::scope(
        t,
        mod_letters::create(
            State(state.clone()),
            auth(scope, "TEACHER"),
            Json(request(template)),
        ),
    )
    .await;
    assert!(
        code(&teacher).contains("Forbidden") || code(&teacher).contains("ROLE"),
        "{}",
        code(&teacher)
    );
}

#[tokio::test]
async fn card_designs_and_print_data() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let other = Uuid::now_v7();
    let (person, _) =
        tenant::scope(bypass(), student(&pool, scope, "Ahmad Fauzan", "2026.0001")).await;
    let t = tenant_for(scope);
    let admin = auth(scope, "ADMIN");

    let template = tenant::scope(
        t,
        mod_id_cards::create_template(
            State(state.clone()),
            admin.clone(),
            Json(
                serde_json::from_value(
                    json!({ "name": "Kartu siswa", "front_json": { "elements": [] } }),
                )
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("template")
    .0
    .data["id"]
        .as_str()
        .unwrap()
        .parse::<Uuid>()
        .unwrap();

    let design = json!({ "background": "#ffffff", "elements": [{ "type": "qr", "x": 60, "y": 20, "w": 18, "h": 18 }] });
    let saved = tenant::scope(
        t,
        mod_id_cards::update_template(
            State(state.clone()),
            admin.clone(),
            Path(template),
            Json(
                serde_json::from_value(json!({ "size_code": "A7", "front_json": design })).unwrap(),
            ),
        ),
    )
    .await
    .expect("save design")
    .0
    .data;
    assert_eq!(saved["size_code"], "A7");
    assert_eq!(saved["front_json"]["elements"][0]["type"], "qr");

    let bad = tenant::scope(
        t,
        mod_id_cards::update_template(
            State(state.clone()),
            admin.clone(),
            Path(template),
            Json(serde_json::from_value(json!({ "back_json": [1, 2] })).unwrap()),
        ),
    )
    .await;
    assert!(code(&bad).contains("CARD_DESIGN_INVALID"), "{}", code(&bad));

    let foreign = tenant::scope(
        tenant_for(other),
        mod_id_cards::update_template(
            State(state.clone()),
            auth(other, "ADMIN"),
            Path(template),
            Json(serde_json::from_value(json!({ "name": "Ambil alih" })).unwrap()),
        ),
    )
    .await;
    assert!(
        code(&foreign).contains("TEMPLATE_NOT_FOUND"),
        "{}",
        code(&foreign)
    );

    let card = tenant::scope(
        t,
        mod_id_cards::issue(
            State(state.clone()),
            admin.clone(),
            Json(
                serde_json::from_value(json!({
                    "template_id": template, "person_id": person, "holder_name": "Ahmad Fauzan"
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("issue card")
    .0
    .data;

    // The card is printed with this design, so the design stays.
    let removed = tenant::scope(
        t,
        mod_id_cards::delete_template(State(state.clone()), admin.clone(), Path(template)),
    )
    .await;
    assert!(
        code(&removed).contains("TEMPLATE_IN_USE"),
        "{}",
        code(&removed)
    );

    let print = tenant::scope(
        t,
        mod_id_cards::print_data(
            State(state.clone()),
            admin.clone(),
            Query(mod_id_cards::PrintDataQuery {
                ids: card.id.to_string(),
            }),
        ),
    )
    .await
    .expect("print data")
    .0
    .data;
    assert_eq!(print.len(), 1);
    assert_eq!(print[0].role, "STUDENT");
    assert_eq!(print[0].number.as_deref(), Some("2026.0001"));
    assert_eq!(print[0].template_id, Some(template));
    assert!(print[0].qr_payload.starts_with("POSTCARD:"));

    // Another workspace gets nothing for the same id.
    let foreign_print = tenant::scope(
        tenant_for(other),
        mod_id_cards::print_data(
            State(state.clone()),
            auth(other, "ADMIN"),
            Query(mod_id_cards::PrintDataQuery {
                ids: card.id.to_string(),
            }),
        ),
    )
    .await
    .expect("empty print data")
    .0
    .data;
    assert!(foreign_print.is_empty());

    let invalid = tenant::scope(
        t,
        mod_id_cards::print_data(
            State(state),
            admin,
            Query(mod_id_cards::PrintDataQuery {
                ids: "bukan-uuid".to_string(),
            }),
        ),
    )
    .await;
    assert!(
        code(&invalid).contains("CARD_IDS_INVALID"),
        "{}",
        code(&invalid)
    );
}

#[tokio::test]
async fn cards_for_many_members_leave_nobody_out() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let t = tenant_for(scope);
    let admin = auth(scope, "ADMIN");
    // More members than one candidate page, and the asked one sorts last.
    let person = tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO m_students.mod_students
                 (id, scope_type, scope_id, nik, full_name, birth_date, nis)
             SELECT gen_random_uuid(), 'INSTITUTION', $1, 'N' || n || left($1::text, 8),
                    'Anggota ' || lpad(n::text, 4, '0'), DATE '2012-01-01', 'M' || n
             FROM generate_series(1, 510) n",
        )
        .bind(scope)
        .execute(&pool)
        .await
        .expect("members");
        sqlx::query_scalar::<_, Uuid>(
            "SELECT COALESCE(person_id, id) FROM m_students.mod_students
             WHERE scope_id = $1 AND nis = 'M510'",
        )
        .bind(scope)
        .fetch_one(&pool)
        .await
        .expect("last member")
    })
    .await;
    let issue = |body: serde_json::Value| {
        tenant::scope(
            t,
            mod_id_cards::bulk_issue(
                State(state.clone()),
                admin.clone(),
                Json(serde_json::from_value(body).unwrap()),
            ),
        )
    };
    let cards = issue(json!({ "person_ids": [person] }))
        .await
        .expect("bulk issue")
        .0
        .data;
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].holder_name, "Anggota 0510");

    let stranger = issue(json!({ "person_ids": [person, Uuid::now_v7()] })).await;
    assert!(
        code(&stranger).contains("CARD_HOLDER_NOT_FOUND"),
        "{}",
        code(&stranger)
    );
    let past = issue(json!({ "person_ids": [person], "valid_until": "2020-01-01" })).await;
    assert!(
        code(&past).contains("INVALID_VALID_UNTIL"),
        "{}",
        code(&past)
    );

    // One UID that is already taken is skipped; the rows around it are kept.
    let ids: Vec<Uuid> = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT COALESCE(person_id, id) FROM m_students.mod_students
             WHERE scope_id = $1 AND nis IN ('M1', 'M2', 'M3') ORDER BY nis",
        )
        .bind(scope)
        .fetch_all(&pool)
        .await
        .expect("members")
    })
    .await;
    let issued = issue(json!({ "person_ids": ids })).await.expect("cards").0;
    assert_eq!(issued.data.len(), 3);

    // The list finds a card by name or UID among all cards, not just the loaded page.
    let found = |query: mod_id_cards::CardListQuery| {
        tenant::scope(
            t,
            mod_id_cards::list(State(state.clone()), admin.clone(), Query(query)),
        )
    };
    let by_name = found(mod_id_cards::CardListQuery {
        q: Some("anggota 0002".into()),
        ..Default::default()
    })
    .await
    .expect("list")
    .0;
    assert_eq!(by_name.data.len(), 1);
    assert_eq!(by_name.data[0].holder_name, "Anggota 0002");
    let revoked = found(mod_id_cards::CardListQuery {
        status: Some("REVOKED".into()),
        ..Default::default()
    })
    .await
    .expect("list")
    .0;
    assert!(revoked.data.is_empty());
    let imported = tenant::scope(
        t,
        mod_id_cards::import_uids(
            State(state.clone()),
            admin.clone(),
            Json(
                serde_json::from_value(json!({ "items": [
                    { "number": "M1", "card_uid": "AA01" },
                    { "number": "M2", "card_uid": "AA01" },
                    { "number": "M3", "card_uid": "AA03" },
                ]}))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("import")
    .0
    .data;
    assert_eq!(imported["updated"], 2, "{imported}");
    assert_eq!(imported["errors"][0]["number"], "M2", "{imported}");
}

#[tokio::test]
async fn report_card_print_weights_scores_per_subject() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let period = Uuid::now_v7();
    let grade = Uuid::now_v7();
    let group = Uuid::now_v7();
    let template = Uuid::now_v7();
    let card = Uuid::now_v7();
    let c1 = Uuid::now_v7();
    let c2 = Uuid::now_v7();
    let extra = Uuid::now_v7();
    let (_, student_id) =
        tenant::scope(bypass(), student(&pool, scope, "Siti Aminah", "2026.0002")).await;
    tenant::scope(bypass(), async {
        exec(&pool, "INSERT INTO edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on) VALUES ($1, 'INSTITUTION', $2, '2026/2027 Ganjil', '2026-07-01', '2026-12-31')", &[period, scope]).await;
        exec(&pool, "INSERT INTO edu_grade_levels (id, scope_type, scope_id, name) VALUES ($1, 'INSTITUTION', $2, 'VII')", &[grade, scope]).await;
        exec(&pool, "INSERT INTO edu_study_groups (id, scope_type, scope_id, period_id, grade_level_id, name, group_type) VALUES ($1, 'INSTITUTION', $2, $3, $4, 'VII-A', 'PRIMARY_HOMEROOM')", &[group, scope, period, grade]).await;
        exec(&pool, "INSERT INTO edu_study_group_memberships (id, scope_type, scope_id, study_group_id, student_id, primary_period_id) VALUES ($1, 'INSTITUTION', $2, $3, $4, $5)", &[Uuid::now_v7(), scope, group, student_id, period]).await;
        exec(&pool, "INSERT INTO rpt_templates (id, scope_type, scope_id, name, format) VALUES ($1, 'INSTITUTION', $2, 'Rapor semester', 'ACADEMIC')", &[template, scope]).await;
        exec(&pool, "INSERT INTO rpt_cards (id, scope_type, scope_id, period_id, student_id, template_id) VALUES ($1, 'INSTITUTION', $2, $3, $4, $5)", &[card, scope, period, student_id, template]).await;
        exec(&pool, "INSERT INTO grd_components (id, scope_type, scope_id, study_group_id, subject, name, weight_pct, kktp) VALUES ($1, 'INSTITUTION', $2, $3, 'Matematika', 'Tugas', 40, 75)", &[c1, scope, group]).await;
        exec(&pool, "INSERT INTO grd_components (id, scope_type, scope_id, study_group_id, subject, name, weight_pct, kktp) VALUES ($1, 'INSTITUTION', $2, $3, 'Matematika', 'Ujian', 60, 75)", &[c2, scope, group]).await;
        exec(&pool, "INSERT INTO grd_scores (id, scope_type, scope_id, component_id, student_id, score) VALUES ($1, 'INSTITUTION', $2, $3, $4, 80)", &[Uuid::now_v7(), scope, c1, student_id]).await;
        exec(&pool, "INSERT INTO grd_scores (id, scope_type, scope_id, component_id, student_id, score) VALUES ($1, 'INSTITUTION', $2, $3, $4, 90)", &[Uuid::now_v7(), scope, c2, student_id]).await;
        exec(&pool, "INSERT INTO saf_extracurriculars (id, scope_type, scope_id, name) VALUES ($1, 'INSTITUTION', $2, 'Pramuka')", &[extra, scope]).await;
        exec(&pool, "INSERT INTO rpt_extracurricular_grades (id, scope_type, scope_id, student_id, period_id, extracurricular_id, predicate) VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, 'BAIK')", &[Uuid::now_v7(), scope, student_id, period, extra]).await;
    })
    .await;

    let data = tenant::scope(
        tenant_for(scope),
        mod_academic::report_card_print(State(state.clone()), auth(scope, "TEACHER"), Path(card)),
    )
    .await
    .expect("print data")
    .0
    .data;
    assert_eq!(data["student"]["full_name"], "Siti Aminah");
    assert_eq!(data["student"]["nis"], "2026.0002");
    assert!(data["student"].get("nik").is_none());
    assert_eq!(data["study_group"], "VII-A");
    assert_eq!(data["subjects"][0]["subject"], "Matematika");
    assert_eq!(data["subjects"][0]["score"], 86.0);
    assert_eq!(data["extracurriculars"][0]["name"], "Pramuka");
    assert_eq!(data["period_name"], "2026/2027 Ganjil");

    let other = Uuid::now_v7();
    let foreign = tenant::scope(
        tenant_for(other),
        mod_academic::report_card_print(State(state), auth(other, "TEACHER"), Path(card)),
    )
    .await;
    assert!(
        code(&foreign).contains("ACADEMIC_CARD_NOT_FOUND"),
        "{}",
        code(&foreign)
    );
}
