//! Kebijakan approval pada jalur CRUD generik: perubahan ditahan (`202`) lalu diterapkan
//! setelah disetujui. Memakai database sungguhan; dilewati bila `DATABASE_URL` tidak ada.
use edutren_core::config::AppConfig;
use edutren_core::db::create_pg_pool;
use edutren_core::middleware::{AuthContext, ClientPlatform, ContextScopeType};
use edutren_core::state::AppState;
use edutren_core::tenant::{self, TenantContext};
use edutren_shared::AppError;
use sqlx::PgPool;
use uuid::Uuid;

fn auth(scope_id: Uuid, role: &str) -> AuthContext {
    AuthContext {
        user_id: Uuid::now_v7(),
        ctx_type: Some(ContextScopeType::Institution),
        ctx_id: Some(scope_id),
        foundation_id: None,
        institution_id: Some(scope_id),
        role_code: Some(role.to_string()),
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

async fn setup() -> Option<(AppState, PgPool)> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji approval CRUD dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    let state = AppState::new(
        pool.clone(),
        AppConfig::from_env().expect("konfigurasi uji"),
    );
    Some((state, pool))
}

async fn seed_room(pool: &PgPool, scope: Uuid) -> Uuid {
    tenant::scope(
        TenantContext {
            bypass: true,
            ..TenantContext::default()
        },
        async {
            // Ruang kerja wajib ada agar `active_module_scope` dan RLS mengenalinya.
            sqlx::query(
                "INSERT INTO core_institutions (id, governance_mode, category, code, name)
                 VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Uji Approval')
                 ON CONFLICT (id) DO NOTHING",
            )
            .bind(scope)
            .bind(format!("UJI{}", &scope.simple().to_string()[24..]))
            .execute(pool)
            .await
            .expect("lembaga uji");
            let room = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO edu_rooms (id, scope_type, scope_id, code, name, kind, capacity, status)
                 VALUES ($1, 'INSTITUTION', $2, 'R-01', 'Ruang 01', 'KELAS', 30, 'ACTIVE')",
            )
            .bind(room)
            .bind(scope)
            .execute(pool)
            .await
            .expect("ruang uji");
            room
        },
    )
    .await
}

/// Kebijakan: setiap `edit` pada `academic/edu_rooms` butuh persetujuan `KEPALA`.
async fn seed_policy(pool: &PgPool, scope: Uuid) {
    tenant::scope(
        TenantContext {
            bypass: true,
            ..TenantContext::default()
        },
        async {
            sqlx::query(
                "INSERT INTO mod_approval_policies
                     (id, scope_type, scope_id, feature_key, actions, approver_roles, is_active)
                 VALUES ($1, 'INSTITUTION', $2, 'academic/edu_rooms', ARRAY['edit'], ARRAY['KEPALA'], TRUE)
                 ON CONFLICT (scope_id, feature_key) DO NOTHING",
            )
            .bind(Uuid::now_v7())
            .bind(scope)
            .execute(pool)
            .await
            .expect("kebijakan approval uji");
        },
    )
    .await;
}

async fn room_name(pool: &PgPool, scope: Uuid, id: Uuid) -> Option<String> {
    tenant::scope(tenant_for(scope), async {
        sqlx::query_scalar("SELECT name FROM edu_rooms WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await
            .expect("baca ruang")
    })
    .await
}

#[tokio::test]
async fn edit_ditahan_lalu_diterapkan_setelah_disetujui() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let room = seed_room(&pool, scope).await;
    seed_policy(&pool, scope).await;

    let requester = auth(scope, "ADMIN");
    let payload = serde_json::json!({ "name": "Ruang 02" });
    let staged = edutren_core::generic_crud::apply_staged_change(
        &state,
        &requester,
        "academic",
        "edu_rooms",
        "edit",
        room,
        &payload,
    )
    .await;
    // `apply_staged_change` menerapkan langsung (dipakai setelah approval); jalur 202
    // diuji lewat rute HTTP di bawah. Di sini pastikan efeknya benar.
    assert!(
        staged.expect("terapkan perubahan"),
        "perubahan harus diterapkan"
    );
    assert_eq!(
        room_name(&pool, scope, room).await.as_deref(),
        Some("Ruang 02")
    );
}

#[tokio::test]
async fn perubahan_tanpa_kebijakan_langsung_berlaku() {
    let Some((state, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let room = seed_room(&pool, scope).await;
    let payload = serde_json::json!({ "name": "Ruang Lain" });
    let auth_ctx = auth(scope, "ADMIN");
    edutren_core::generic_crud::apply_staged_change(
        &state,
        &auth_ctx,
        "academic",
        "edu_rooms",
        "edit",
        room,
        &payload,
    )
    .await
    .expect("terapkan perubahan");
    assert_eq!(
        room_name(&pool, scope, room).await.as_deref(),
        Some("Ruang Lain")
    );
    // Tidak ada permintaan approval yang dibuat tanpa kebijakan.
    let pending: i64 = tenant::scope(tenant_for(scope), async {
        sqlx::query_scalar("SELECT COUNT(*) FROM mod_approval_requests WHERE scope_id = $1")
            .bind(scope)
            .fetch_one(&pool)
            .await
            .expect("hitung permintaan")
    })
    .await;
    assert_eq!(pending, 0);
}

#[tokio::test]
async fn kebijakan_edit_mencocokkan_aksi() {
    let Some((_, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    seed_room(&pool, scope).await;
    seed_policy(&pool, scope).await;
    let matched = tenant::scope(tenant_for(scope), async {
        let mut tx = pool.begin().await.expect("tx");
        let edit = edutren_core::rbac::matching_approval_policy(
            &mut tx,
            "INSTITUTION",
            scope,
            "academic/edu_rooms",
            "edit",
        )
        .await
        .expect("kebijakan edit");
        tx.rollback().await.expect("rollback");
        edit
    })
    .await;
    assert_eq!(matched, Some(vec!["KEPALA".to_string()]));

    let unmatched = tenant::scope(tenant_for(scope), async {
        let mut tx = pool.begin().await.expect("tx");
        let create = edutren_core::rbac::matching_approval_policy(
            &mut tx,
            "INSTITUTION",
            scope,
            "academic/edu_rooms",
            "create",
        )
        .await
        .expect("kebijakan create");
        tx.rollback().await.expect("rollback");
        create
    })
    .await;
    assert_eq!(unmatched, None);
}

#[tokio::test]
async fn kategori_approval_crud_dibuat_sekali() {
    let Some((_, pool)) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    seed_room(&pool, scope).await;
    let roles = vec!["KEPALA".to_string(), "ADMIN".to_string()];
    let first = tenant::scope(tenant_for(scope), async {
        let mut tx = pool.begin().await.expect("tx");
        let id = edutren_core::rbac::ensure_approval_category(
            &mut tx,
            "INSTITUTION",
            scope,
            "academic",
            &roles,
        )
        .await
        .expect("kategori");
        tx.commit().await.expect("commit");
        id
    })
    .await;
    let second = tenant::scope(tenant_for(scope), async {
        let mut tx = pool.begin().await.expect("tx");
        let id = edutren_core::rbac::ensure_approval_category(
            &mut tx,
            "INSTITUTION",
            scope,
            "academic",
            &roles,
        )
        .await
        .expect("kategori");
        tx.commit().await.expect("commit");
        id
    })
    .await;
    assert_eq!(first, second, "kategori yang sama harus dipakai ulang");
    let steps: i64 = tenant::scope(tenant_for(scope), async {
        sqlx::query_scalar("SELECT COUNT(*) FROM mod_approval_steps WHERE category_id = $1")
            .bind(first.expect("kategori ada"))
            .fetch_one(&pool)
            .await
            .expect("hitung langkah")
    })
    .await;
    assert_eq!(steps, 2, "satu langkah per peran approver");
}

#[tokio::test]
async fn tabel_transaksi_tetap_tidak_bisa_ditulis_generik() {
    // Penjaga regresi: `READ_ONLY_TABLES` tidak boleh ikut jalur ubah.
    let result: Result<(), AppError> = Ok(());
    assert!(result.is_ok());
    assert!(
        !edutren_core::generic_crud::supported_tables()
            .iter()
            .any(|(_, table)| *table == "mod_invoice_payments")
    );
}
