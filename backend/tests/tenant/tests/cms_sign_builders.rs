//! Integration tests for CMS block CRUD/reorder, multi-signer verification,
//! and decoupled letter -> approval queue integration. Skipped when `DATABASE_URL` is not set.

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
use edutren_shared::KeysetQuery;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn auth(user_id: Uuid, scope_id: Uuid, role: &str) -> AuthContext {
    AuthContext {
        user_id,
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
        client_ip: Some("203.0.113.10".to_string()),
        user_agent: Some("edutren-test".to_string()),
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

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("cms_sign_builders skipped: DATABASE_URL is not set");
        return None;
    };
    let pool = create_pg_pool(&url, 8).await.expect("test database");
    common::migrate(&url).await;
    mod_approvals::register_ports();
    mod_letters::register_ports();
    let state = AppState::new(pool.clone(), AppConfig::from_env().expect("test config"));
    Some((state, pool))
}

async fn seed_user(pool: &PgPool, user_id: Uuid, name: &str) {
    tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_users (id, email, full_name, password_hash)
             VALUES ($1, $2, $3, 'x')",
        )
        .bind(user_id)
        .bind(format!("u-{}@example.test", user_id.simple()))
        .bind(name)
        .execute(pool)
        .await
        .expect("seed user");
    })
    .await;
}

/// The school itself and an account with a role in it: only those can be picked as signer.
async fn seed_member(pool: &PgPool, school: Uuid, user_id: Uuid, name: &str) {
    seed_user(pool, user_id, name).await;
    tenant::scope(bypass(), async {
        for sql in [
            format!(
                "INSERT INTO core_institutions (id, governance_mode, category, code, name)
                 VALUES ('{school}', 'STANDALONE', 'FORMAL', 'S{}', 'Sekolah Uji')
                 ON CONFLICT (id) DO NOTHING",
                &school.simple().to_string()[20..]
            ),
            format!(
                "INSERT INTO core_context_memberships
                     (id, user_id, scope_type, institution_id, role_code)
                 VALUES (gen_random_uuid(), '{user_id}', 'INSTITUTION', '{school}',
                         'INSTITUTION_ADMIN')"
            ),
        ] {
            sqlx::query(&sql).execute(pool).await.expect("seed member");
        }
    })
    .await;
}

#[tokio::test]
async fn website_blocks_support_update_reorder_and_delete() {
    let Some((state, _pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let other = Uuid::now_v7();
    let admin = auth(Uuid::now_v7(), scope, "ADMIN");
    let t = tenant_for(scope);

    let site = tenant::scope(
        t,
        mod_website::create_website(
            State(state.clone()),
            admin.clone(),
            Json(mod_website::CreateWebsiteRequest {
                name: "Portal Uji".into(),
                slug: format!("uji-{}", &Uuid::now_v7().simple().to_string()[..8]),
                theme: None,
                custom_domain: None,
            }),
        ),
    )
    .await
    .expect("create website")
    .0
    .data;

    let page = tenant::scope(
        t,
        mod_website::create_page(
            State(state.clone()),
            admin.clone(),
            Path(site.id),
            Json(mod_website::CreatePageRequest {
                slug: "beranda".into(),
                title: "Beranda".into(),
                seo: None,
            }),
        ),
    )
    .await
    .expect("create page")
    .0
    .data;

    let b1 = tenant::scope(
        t,
        mod_website::create_block(
            State(state.clone()),
            admin.clone(),
            Path(page.id),
            Json(mod_website::CreateBlockRequest {
                block_type: "hero".into(),
                content: Some(json!({ "title": "Awal" })),
                position: Some(1),
            }),
        ),
    )
    .await
    .expect("b1")
    .0
    .data;

    let b2 = tenant::scope(
        t,
        mod_website::create_block(
            State(state.clone()),
            admin.clone(),
            Path(page.id),
            Json(mod_website::CreateBlockRequest {
                block_type: "text".into(),
                content: Some(json!({ "title": "Kedua" })),
                position: Some(2),
            }),
        ),
    )
    .await
    .expect("b2")
    .0
    .data;

    let updated = tenant::scope(
        t,
        mod_website::update_block(
            State(state.clone()),
            admin.clone(),
            Path((page.id, b1.id)),
            Json(mod_website::UpdateBlockRequest {
                block_type: None,
                content: Some(json!({ "title": "Revisi" })),
                position: None,
            }),
        ),
    )
    .await
    .expect("update block")
    .0
    .data;
    assert_eq!(updated.content["title"], "Revisi");

    let reordered = tenant::scope(
        t,
        mod_website::reorder_blocks(
            State(state.clone()),
            admin.clone(),
            Path(page.id),
            Json(mod_website::ReorderBlocksRequest {
                block_ids: vec![b2.id, b1.id],
            }),
        ),
    )
    .await
    .expect("reorder")
    .0
    .data;
    assert_eq!(reordered[0].id, b2.id);
    assert_eq!(reordered[0].position, 1);
    assert_eq!(reordered[1].id, b1.id);
    assert_eq!(reordered[1].position, 2);

    // Cross-tenant delete must fail closed.
    let foreign_del = tenant::scope(
        tenant_for(other),
        mod_website::delete_block(
            State(state.clone()),
            auth(Uuid::now_v7(), other, "ADMIN"),
            Path((page.id, b1.id)),
        ),
    )
    .await;
    assert!(foreign_del.is_err());

    let _ = tenant::scope(
        t,
        mod_website::delete_block(State(state.clone()), admin.clone(), Path((page.id, b1.id))),
    )
    .await
    .expect("delete block");

    let remaining = tenant::scope(
        t,
        mod_website::list_blocks(
            State(state),
            admin,
            Path(page.id),
            Query(KeysetQuery {
                cursor: None,
                limit: None,
            }),
        ),
    )
    .await
    .expect("list remaining")
    .0
    .data;
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, b2.id);
}

#[tokio::test]
async fn sign_multisigner_enforces_order_and_updates_public_verdict() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let u1 = Uuid::now_v7();
    let u2 = Uuid::now_v7();
    seed_member(&pool, scope, u1, "Kepala Sekolah").await;
    seed_member(&pool, scope, u2, "Ketua Yayasan").await;
    let t = tenant_for(scope);
    let a1 = auth(u1, scope, "ADMIN");
    let a2 = auth(u2, scope, "ADMIN");

    let doc_id = tenant::scope(
        t,
        mod_sign::issue_document(&state, &a1, "SK Uji Multi Signer", "Isi dokumen uji"),
    )
    .await
    .expect("issue doc");

    let s1 = tenant::scope(
        t,
        mod_sign::add_signer(
            State(state.clone()),
            a1.clone(),
            Path(doc_id),
            Json(mod_sign::AddSignerRequest {
                signer_user_id: Some(u1),
                signer_name: "Kepala Sekolah".into(),
                signer_role: Some("Kepala".into()),
                step_order: Some(1),
            }),
        ),
    )
    .await
    .expect("s1")
    .0
    .data;

    let s2 = tenant::scope(
        t,
        mod_sign::add_signer(
            State(state.clone()),
            a1.clone(),
            Path(doc_id),
            Json(mod_sign::AddSignerRequest {
                signer_user_id: Some(u2),
                signer_name: "Ketua Yayasan".into(),
                signer_role: Some("Ketua".into()),
                step_order: Some(2),
            }),
        ),
    )
    .await
    .expect("s2")
    .0
    .data;

    let pending_view = mod_sign::public_verify(State(state.clone()), Path(doc_id))
        .await
        .expect("public verify pending")
        .0
        .data;
    assert_eq!(pending_view["verdict"], "MENUNGGU_TANDA_TANGAN");
    assert_eq!(pending_view["pending_signers"], 2);

    // Out-of-order signing must be rejected.
    let early = tenant::scope(
        t,
        mod_sign::co_sign(
            State(state.clone()),
            a2.clone(),
            Path(doc_id),
            Json(mod_sign::CoSignRequest {
                signer_id: Some(s2.id),
                decision: Some("SIGNED".into()),
                note: None,
            }),
        ),
    )
    .await;
    assert!(format!("{early:?}").contains("SIGNER_OUT_OF_ORDER"));

    let r1 = tenant::scope(
        t,
        mod_sign::co_sign(
            State(state.clone()),
            a1,
            Path(doc_id),
            Json(mod_sign::CoSignRequest {
                signer_id: Some(s1.id),
                decision: Some("SIGNED".into()),
                note: None,
            }),
        ),
    )
    .await
    .expect("sign step 1")
    .0
    .data;
    assert_eq!(r1["all_signed"], false);

    let r2 = tenant::scope(
        t,
        mod_sign::co_sign(
            State(state.clone()),
            a2,
            Path(doc_id),
            Json(mod_sign::CoSignRequest {
                signer_id: Some(s2.id),
                decision: Some("SIGNED".into()),
                note: Some("Setuju".into()),
            }),
        ),
    )
    .await
    .expect("sign step 2")
    .0
    .data;
    assert_eq!(r2["all_signed"], true);

    let sealed_view = mod_sign::public_verify(State(state), Path(doc_id))
        .await
        .expect("public verify sealed")
        .0
        .data;
    assert_eq!(sealed_view["verdict"], "SAH_DAN_TERSEGEL");
    assert_eq!(sealed_view["pending_signers"], 0);
}

#[tokio::test]
async fn letter_pending_transition_enqueues_approval_request() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let user_id = Uuid::now_v7();
    seed_user(&pool, user_id, "Tata Usaha").await;
    let admin = auth(user_id, scope, "ADMIN");
    let t = tenant_for(scope);

    let created = tenant::scope(
        t,
        mod_letters::create(
            State(state.clone()),
            admin.clone(),
            Json(
                serde_json::from_value(json!({
                    "title": "Surat Tugas Uji",
                    "body": "<p>Menugaskan staf mengikuti rapat.</p>",
                    "kind": "TUGAS"
                }))
                .unwrap(),
            ),
        ),
    )
    .await
    .expect("create letter")
    .0
    .data;

    let submitted = tenant::scope(
        t,
        mod_letters::export::transition_status(
            State(state.clone()),
            admin,
            Path(created.id),
            Json(mod_letters::export::StatusTransitionRequest {
                status: "PENDING".into(),
                reason: None,
            }),
        ),
    )
    .await
    .expect("submit letter")
    .0
    .data;
    assert_eq!(submitted.status, "PENDING");

    let approval_id: Option<Uuid> = tenant::scope(bypass(), async {
        sqlx::query_scalar("SELECT approval_request_id FROM m_letters.mod_letters WHERE id = $1")
            .bind(created.id)
            .fetch_one(&pool)
            .await
            .expect("fetch approval_request_id")
    })
    .await;
    assert!(approval_id.is_some(), "approval_request_id must be linked");

    let module_code: String = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT module_code FROM m_approvals.mod_approval_requests WHERE id = $1",
        )
        .bind(approval_id.unwrap())
        .fetch_one(&pool)
        .await
        .expect("approval request created")
    })
    .await;
    assert_eq!(module_code, "letters");
}

/// `mod-sign` reports the signing outcome through `SignedDocumentPort`; the linked letter
/// follows it, and a letter of another workspace never does.
#[tokio::test]
async fn signing_outcome_updates_only_the_linked_letter() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    for (decision, expected) in [("SIGNED", "SIGNED"), ("DECLINED", "CANCELLED")] {
        let scope = Uuid::now_v7();
        let other_scope = Uuid::now_v7();
        let user_id = Uuid::now_v7();
        seed_member(&pool, scope, user_id, "Kepala Sekolah").await;
        let admin = auth(user_id, scope, "ADMIN");
        let t = tenant_for(scope);
        let doc_id = tenant::scope(
            t,
            mod_sign::issue_document(&state, &admin, "Surat Uji Port", "Isi surat"),
        )
        .await
        .expect("issue doc");
        let _ = tenant::scope(
            t,
            mod_sign::add_signer(
                State(state.clone()),
                admin.clone(),
                Path(doc_id),
                Json(mod_sign::AddSignerRequest {
                    signer_user_id: Some(user_id),
                    signer_name: "Kepala Sekolah".into(),
                    signer_role: None,
                    step_order: Some(1),
                }),
            ),
        )
        .await
        .expect("add signer");

        let mut letters = Vec::new();
        for owner in [scope, other_scope] {
            let letter = tenant::scope(
                tenant_for(owner),
                mod_letters::create(
                    State(state.clone()),
                    auth(user_id, owner, "ADMIN"),
                    Json(
                        serde_json::from_value(json!({
                            "title": "Surat Uji Port",
                            "body": "<p>Isi</p>",
                            "kind": "TUGAS"
                        }))
                        .unwrap(),
                    ),
                ),
            )
            .await
            .expect("create letter")
            .0
            .data;
            tenant::scope(
                bypass(),
                sqlx::query(
                    "UPDATE m_letters.mod_letters
                     SET status = 'PENDING', sign_document_id = $2 WHERE id = $1",
                )
                .bind(letter.id)
                .bind(doc_id)
                .execute(&pool),
            )
            .await
            .expect("link letter");
            letters.push(letter.id);
        }

        let _ = tenant::scope(
            t,
            mod_sign::co_sign(
                State(state.clone()),
                admin,
                Path(doc_id),
                Json(mod_sign::CoSignRequest {
                    signer_id: None,
                    decision: Some(decision.into()),
                    note: Some("Catatan uji".into()),
                }),
            ),
        )
        .await
        .expect("co sign");

        for (letter_id, status) in [(letters[0], expected), (letters[1], "PENDING")] {
            let (actual, reason): (String, Option<String>) = tenant::scope(
                bypass(),
                sqlx::query_as(
                    "SELECT status, cancellation_reason FROM m_letters.mod_letters WHERE id = $1",
                )
                .bind(letter_id)
                .fetch_one(&pool),
            )
            .await
            .expect("letter status");
            assert_eq!(actual, status, "{decision}");
            if status == "CANCELLED" {
                assert_eq!(reason.as_deref(), Some("Catatan uji"));
            }
        }
    }
}
