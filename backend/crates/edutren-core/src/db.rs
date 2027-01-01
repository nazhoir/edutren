use std::time::Duration;

use edutren_shared::AppError;
use sqlx::{PgConnection, PgPool, Postgres, Transaction, postgres::PgPoolOptions};
use uuid::Uuid;

/// Module schemas that have already been split out. Module queries intentionally stay
/// unqualified; the `search_path` of every pool connection includes these schemas.
/// Add to this list when a migration moves the next module's tables.
pub const MODULE_SCHEMAS: &str = "public, m_academic, m_accounting, m_ai_assistant, m_alumni, m_appraisals, m_approvals, m_assets, m_attendance, m_blog, m_boarding, m_cbt, m_cooperative, m_counseling, m_courses, m_dapodik_emis, m_discipline, m_elearning, m_employees, m_evote, m_expenses, m_front_office, m_google_workspace, m_guest_house, m_id_cards, m_industry, m_installments, m_inventory, m_invoicing, m_journal, m_kiosk, m_letters, m_library, m_lppm_activities, m_obe, m_open_api, m_parent_shop, m_payroll, m_pddikti_connector, m_pos, m_quality_assurance, m_recruitment, m_repository, m_sign, m_student_affairs, m_students, m_teaching_modules, m_time_off, m_transport, m_wallet, m_website, m_whatsapp, m_ziswaf";

/// Copies this task's tenant context into connection GUCs. Used by the pool hook: RLS
/// needs `app.current_*`, module queries need `search_path`, and `CURRENT_DATE` must be the
/// day in Indonesia: in UTC it is still yesterday until 07.00.
async fn apply_connection_gucs(
    conn: &mut PgConnection,
    time_zone: &str,
) -> Result<(), sqlx::Error> {
    let ctx = crate::tenant::current().unwrap_or_default();
    let foundation = ctx
        .foundation_id
        .map(|id| id.to_string())
        .unwrap_or_default();
    let institution = ctx
        .institution_id
        .map(|id| id.to_string())
        .unwrap_or_default();
    sqlx::query(
        "SELECT set_config('app.current_foundation_id', $1, false),
            set_config('app.current_institution_id', $2, false),
            set_config('app.bypass_rls', $3, false),
            set_config('search_path', $4, false),
            set_config('TimeZone', $5, false),
            set_config('app.impersonator_id', $6, false)",
    )
    .bind(foundation)
    .bind(institution)
    .bind(if ctx.bypass { "on" } else { "off" })
    .bind(MODULE_SCHEMAS)
    .bind(time_zone)
    .bind(
        crate::impersonation::current()
            .map(|visit| visit.admin_id.to_string())
            .unwrap_or_default(),
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// F1.01: `DATABASE_URL` role attributes that defeat RLS (D-09). The production application
/// role must be non-superuser and without `BYPASSRLS`; the username check in
/// `config.rs` does not catch a superuser with another name. Messages only name the
/// variable, not the role name or its password.
pub async fn app_role_privilege_issues(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    let (superuser, bypass_rls): (bool, bool) =
        sqlx::query_as("SELECT rolsuper, rolbypassrls FROM pg_roles WHERE rolname = current_user")
            .fetch_one(pool)
            .await?;
    let mut issues = Vec::new();
    if superuser {
        issues.push(
            "DATABASE_URL memakai peran superuser; gunakan peran aplikasi non-owner.".to_string(),
        );
    }
    if bypass_rls {
        issues.push(
            "DATABASE_URL memakai peran dengan BYPASSRLS; isolasi tenant tidak berlaku."
                .to_string(),
        );
    }
    Ok(issues)
}

pub async fn create_pg_pool(
    database_url: &str,
    max_connections: u32,
) -> Result<PgPool, sqlx::Error> {
    pool_in_zone(database_url, max_connections, "Asia/Jakarta").await
}

/// The connection the core migrations run on. It stays in UTC: the monthly audit partitions are
/// cut at midnight UTC, in the migrations and by `edutren_ensure_audit_partitions` afterwards.
pub async fn create_migration_pool(database_url: &str) -> Result<PgPool, sqlx::Error> {
    pool_in_zone(database_url, 1, "UTC").await
}

async fn pool_in_zone(
    database_url: &str,
    max_connections: u32,
    time_zone: &'static str,
) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        // sqlx only calls `before_acquire` for idle connections that are
        // reused, so new connections get their GUCs here.
        .after_connect(move |conn, _meta| {
            Box::pin(async move { apply_connection_gucs(conn, time_zone).await })
        })
        .before_acquire(move |conn, _meta| {
            Box::pin(async move { apply_connection_gucs(conn, time_zone).await.map(|()| true) })
        })
        .connect(database_url)
        .await
}

/// Begins a transaction with PostgreSQL Row-Level Security (RLS) variables bound to the active tenant.
pub async fn begin_tenant_tx(
    pool: &PgPool,
    foundation_id: Option<Uuid>,
    institution_id: Option<Uuid>,
) -> Result<Transaction<'_, Postgres>, AppError> {
    let mut tx = pool.begin().await?;

    if let Some(fid) = foundation_id {
        sqlx::query("SELECT set_config('app.current_foundation_id', $1, true)")
            .bind(fid.to_string())
            .execute(&mut *tx)
            .await?;
    }
    if let Some(iid) = institution_id {
        sqlx::query("SELECT set_config('app.current_institution_id', $1, true)")
            .bind(iid.to_string())
            .execute(&mut *tx)
            .await?;
    }

    Ok(tx)
}

/// Begins a transaction with RLS bypass for global authentication and cross-tenant lookup.
pub async fn begin_system_tx(pool: &PgPool) -> Result<Transaction<'_, Postgres>, AppError> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.bypass_rls', 'on', true)")
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}
