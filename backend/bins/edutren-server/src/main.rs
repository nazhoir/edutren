use std::{net::SocketAddr, time::Duration};

use axum::middleware::from_fn_with_state;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderValue, Method, StatusCode, header},
    middleware::{Next, from_fn},
    response::Response,
    routing::get,
};
use edutren_api::api_v1_router;
#[cfg(feature = "embedded")]
use edutren_core::idempotency::idempotency_guard;
#[cfg(feature = "embedded")]
use edutren_core::middleware::{AuthContext, RouteAudience, module_guard};
use edutren_core::{
    config::{AppConfig, AppMode, ModulesMode},
    db::create_pg_pool,
    state::AppState,
};
#[cfg(feature = "embedded")]
use edutren_shared::ModuleCode;
use mimalloc::MiMalloc;
use tower_http::{cors::CorsLayer, timeout::TimeoutLayer, trace::TraceLayer};
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};
use utoipa_swagger_ui::SwaggerUi;

mod dashboard;
mod installer;
mod lifecycle;
#[cfg(feature = "embedded")]
mod notifications;
#[cfg(feature = "embedded")]
mod outbox;
mod seed;
mod updater;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// Request body limit; endpoints that need more must set their own
/// `DefaultBodyLimit` explicitly.
const MAX_BODY_BYTES: usize = 2 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);

async fn security_headers(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let mut response = next.run(req).await;
    apply_security_headers(&path, response.headers_mut());
    response
}

/// Response security headers (F1.05). `/swagger-ui` only exists outside production and
/// needs inline scripts, so it is excluded from the strict CSP.
fn apply_security_headers(path: &str, headers: &mut axum::http::HeaderMap) {
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    // Browsers ignore HSTS received over HTTP, so it is safe to set without a production check.
    headers.insert(
        header::STRICT_TRANSPORT_SECURITY,
        HeaderValue::from_static("max-age=31536000"),
    );
    headers.insert(
        axum::http::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), payment=()"),
    );
    if !path.starts_with("/swagger-ui") {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
        );
    }
}

#[cfg(test)]
mod security_header_tests {
    use super::apply_security_headers;
    use axum::http::{HeaderMap, header};

    #[test]
    fn api_response_mendapat_header_keamanan_lengkap() {
        let mut headers = HeaderMap::new();
        apply_security_headers("/api/v1/invoicing", &mut headers);
        assert_eq!(headers["x-content-type-options"], "nosniff");
        assert_eq!(headers[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
        assert_eq!(
            headers[header::STRICT_TRANSPORT_SECURITY],
            "max-age=31536000"
        );
        assert_eq!(
            headers["permissions-policy"],
            "camera=(), microphone=(), payment=()"
        );
        assert_eq!(
            headers[header::CONTENT_SECURITY_POLICY],
            "default-src 'none'; frame-ancestors 'none'"
        );
    }

    #[test]
    fn swagger_ui_dikecualikan_dari_csp_ketat() {
        let mut headers = HeaderMap::new();
        apply_security_headers("/swagger-ui/index.html", &mut headers);
        assert!(headers.get(header::CONTENT_SECURITY_POLICY).is_none());
        assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
    }
}

/// CORS only for registered origins (`CORS_ALLOWED_ORIGINS`).
fn cors_layer(config: &AppConfig) -> CorsLayer {
    let origins: Vec<HeaderValue> = config
        .cors_allowed_origins
        .iter()
        .filter_map(|o| o.parse::<HeaderValue>().ok())
        .collect();

    CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::HeaderName::from_static("x-client-platform"),
            axum::http::HeaderName::from_static("x-brand-app-id"),
            axum::http::HeaderName::from_static("x-tenant-brand-id"),
            axum::http::HeaderName::from_static("idempotency-key"),
        ])
}

/// Final router: health routes, `/api/v1`, Swagger UI (when `docs` is set), then the edge
/// layers. Swagger is merged before the layers so it also gets the security headers (F1.05).
fn assemble_app(
    state: AppState,
    api: Router<AppState>,
    cors: CorsLayer,
    docs: Option<serde_json::Value>,
) -> Router {
    let mut app = Router::new()
        .route("/health/live", get(health_live))
        .route("/health/ready", get(health_ready))
        .nest("/api/v1", api);
    if let Some(openapi) = docs {
        app = app.merge(
            SwaggerUi::new("/swagger-ui").external_url_unchecked("/api/docs/openapi.json", openapi),
        );
    }
    app.layer(from_fn_with_state(
        state.clone(),
        edutren_core::middleware::tenant_scope,
    ))
    // Console license: writes are rejected with `LICENSE_LOCKED` after `lock_after` or when
    // the token is revoked/expired; reads, login, and the license page stay open.
    .layer(from_fn_with_state(
        state.clone(),
        edutren_core::license_lock::lock_guard,
    ))
    .layer(cors)
    // F1.06: the span only holds method + path. The query string can carry personal data
    // (e.g. `/persons/lookup?nik=`), so it is never written to the log.
    .layer(
        TraceLayer::new_for_http().make_span_with(|request: &axum::http::Request<_>| {
            tracing::debug_span!(
                "request",
                method = %request.method(),
                path = %request.uri().path(),
            )
        }),
    )
    .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
    .layer(from_fn(security_headers))
    .layer(TimeoutLayer::with_status_code(
        StatusCode::REQUEST_TIMEOUT,
        REQUEST_TIMEOUT,
    ))
    .with_state(state)
}

/// F1.05 integration test: the full router response (the same layer stack as production)
/// carries the security headers, and CORS only allows registered origins. The database pool
/// is created lazily (never connects); skipped when the env configuration is unavailable.
#[cfg(test)]
mod router_security_tests {
    use super::{assemble_app, cors_layer};
    use axum::{
        Router,
        body::Body,
        http::{Method, Request, StatusCode, header},
    };
    use edutren_core::{config::AppConfig, state::AppState};
    use tower::ServiceExt;

    const ALLOWED: &str = "https://app.uji.test";

    fn app(docs: bool) -> Option<Router> {
        let mut config = match AppConfig::from_env() {
            Ok(config) => config,
            Err(err) => {
                eprintln!("uji router dilewati: {err}");
                return None;
            }
        };
        config.cors_allowed_origins = vec![ALLOWED.to_string()];
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://uji@127.0.0.1:1/uji")
            .expect("pool malas");
        let cors = cors_layer(&config);
        let state = AppState::new(pool, config);
        let api = Router::new().route("/ping", axum::routing::get(|| async { "pong" }));
        let docs = docs.then(|| serde_json::json!({"openapi": "3.1.0", "info": {"title": "uji", "version": "0"}, "paths": {}}));
        Some(assemble_app(state, api, cors, docs))
    }

    async fn send(app: &Router, request: Request<Body>) -> axum::response::Response {
        app.clone().oneshot(request).await.expect("router uji")
    }

    fn get(uri: &str) -> Request<Body> {
        Request::builder().uri(uri).body(Body::empty()).unwrap()
    }

    fn assert_base_headers(response: &axum::response::Response, path: &str) {
        let headers = response.headers();
        assert_eq!(headers["x-content-type-options"], "nosniff", "{path}");
        assert_eq!(headers[header::REFERRER_POLICY], "no-referrer", "{path}");
        assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY", "{path}");
        assert_eq!(
            headers[header::STRICT_TRANSPORT_SECURITY],
            "max-age=31536000",
            "{path}"
        );
        assert_eq!(
            headers["permissions-policy"], "camera=(), microphone=(), payment=()",
            "{path}"
        );
    }

    #[tokio::test]
    async fn respons_api_kesehatan_dan_404_membawa_header_keamanan() {
        let Some(app) = app(false) else { return };
        for (path, status) in [
            ("/health/live", StatusCode::OK),
            ("/api/v1/ping", StatusCode::OK),
            ("/api/v1/tidak-ada", StatusCode::NOT_FOUND),
        ] {
            let response = send(&app, get(path)).await;
            assert_eq!(response.status(), status, "{path}");
            assert_base_headers(&response, path);
            assert_eq!(
                response.headers()[header::CONTENT_SECURITY_POLICY],
                "default-src 'none'; frame-ancestors 'none'",
                "{path}"
            );
        }
    }

    #[tokio::test]
    async fn swagger_ui_membawa_header_keamanan_tanpa_csp_ketat() {
        let Some(app) = app(true) else { return };
        let response = send(&app, get("/swagger-ui/")).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_base_headers(&response, "/swagger-ui/");
        assert!(
            response
                .headers()
                .get(header::CONTENT_SECURITY_POLICY)
                .is_none()
        );
    }

    #[tokio::test]
    async fn tanpa_dokumen_swagger_ui_tidak_dipasang() {
        let Some(app) = app(false) else { return };
        let response = send(&app, get("/swagger-ui/")).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn cors_hanya_untuk_origin_terdaftar() {
        let Some(app) = app(false) else { return };
        let preflight = |origin: &str| {
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/api/v1/ping")
                .header(header::ORIGIN, origin)
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
                .body(Body::empty())
                .unwrap()
        };
        let allowed = send(&app, preflight(ALLOWED)).await;
        assert_eq!(
            allowed.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
            ALLOWED
        );
        let denied = send(&app, preflight("https://jahat.example")).await;
        assert!(
            denied
                .headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none()
        );
    }
}

#[cfg(feature = "embedded")]
fn module_route(state: &AppState, code: ModuleCode, router: Router<AppState>) -> Router<AppState> {
    router.layer(from_fn_with_state(
        state.clone(),
        move |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
            module_guard(State(s), auth, RouteAudience::Staff, code, req, next)
        },
    ))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("install") => return installer::run(),
        Some("sso-key") => {
            let (key, kid) = edutren_identity::sso::generate_signing_key()
                .map_err(|error| anyhow::anyhow!("kunci tidak dapat dibuat: {error}"))?;
            println!("EDUTREN_SSO_SIGNING_KEY={key}\nEDUTREN_SSO_KEY_ID={kid}");
            return Ok(());
        }
        Some("apply-update") => return updater::apply(),
        Some("enable-web-update") => return updater::enable(),
        Some(command @ ("upgrade" | "rollback" | "uninstall")) => {
            return lifecycle::run(command);
        }
        _ => {}
    }

    tracing_subscriber::registry()
        .with(
            // `warn` for the rest: `edutren_shared` writes the cause of every 500 answer.
            EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "warn,edutren_server=info,edutren_core=info,tower_http=info".into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let mut config = AppConfig::from_env().map_err(|e| anyhow::anyhow!(e))?;
    // Sidecar: the internal identity key is created once per start when it does not exist yet.
    // Modules only receive the public key, so they never hold the gateway's `JWT_*`.
    if config.modules_mode == ModulesMode::Sidecar && config.module_identity_private_key.is_none() {
        let (private_key, public_key) = edutren_module_gateway::module_host::generate_identity()
            .map_err(|message| anyhow::anyhow!(message))?;
        config.module_identity_private_key = Some(private_key);
        config.module_identity_public_key = Some(public_key);
    }
    tracing::info!(
        mode = ?config.mode,
        modules = ?config.modules_mode,
        "Starting Edutren Server"
    );

    let migration_url = config
        .migration_database_url
        .as_deref()
        .unwrap_or(&config.database_url);
    let migration_pool = edutren_core::db::create_migration_pool(migration_url).await?;
    // Migrations run as the schema owner, which is still subject to FORCE RLS, so
    // data migrations need an explicit bypass (same as `begin_system_tx`).
    let core_migrations = sqlx::migrate!("../../migrations");
    edutren_core::tenant::scope(
        edutren_core::tenant::TenantContext {
            bypass: true,
            ..edutren_core::tenant::TenantContext::default()
        },
        core_migrations.run(&migration_pool),
    )
    .await?;
    // Old migrations are recorded as `legacy` on the module that owns their tables, then
    // migrations of the installed modules are applied from
    // `<modules_dir>/migrations/<module_id>/`.
    let legacy = edutren_core::migrate::backfill_legacy(&migration_pool, &core_migrations).await?;
    let installed = edutren_core::migrate::apply_installed(
        &migration_pool,
        &config.modules_dir.join("migrations"),
    )
    .await?;
    tracing::info!(legacy, installed, "PostgreSQL migrations verified");
    migration_pool.close().await;

    if config.mode == AppMode::Migrate {
        tracing::info!("Migration-only mode completed; exiting.");
        return Ok(());
    }

    if config.mode == AppMode::Seed || std::env::args().nth(1).as_deref() == Some("seed") {
        let seed_pool = create_pg_pool(migration_url, 2).await?;
        edutren_core::tenant::scope(
            edutren_core::tenant::TenantContext {
                bypass: true,
                ..edutren_core::tenant::TenantContext::default()
            },
            seed::run(&seed_pool),
        )
        .await?;
        seed_pool.close().await;
        tracing::info!("Database seeding completed; exiting.");
        return Ok(());
    }

    let pool = create_pg_pool(&config.database_url, config.database_max_connections).await?;
    if config.is_production() {
        let mut issues = edutren_core::db::app_role_privilege_issues(&pool).await?;
        // F3.05: module processes must use a per-module database role, not the shared DATABASE_URL.
        if config
            .module_db_secret
            .as_deref()
            .is_none_or(|secret| secret.len() < edutren_core::module_db::MIN_SECRET_LEN)
        {
            issues.push(format!(
                "EDUTREN_MODULE_DB_SECRET wajib diisi (minimal {} karakter) agar proses modul memakai peran database per modul.",
                edutren_core::module_db::MIN_SECRET_LEN
            ));
        }
        if !issues.is_empty() {
            anyhow::bail!(
                "Konfigurasi produksi tidak valid:\n- {}",
                issues.join("\n- ")
            );
        }
    }
    let state = AppState::new(pool, config.clone());
    // Cross-module port (F3.02): the wallet is used by `mod-invoicing` credit notes.
    // In sidecar mode the module code is not linked here; the module host registers
    // the port in the invoicing process instead.
    #[cfg(feature = "embedded")]
    {
        mod_wallet::register_ports();
        mod_approvals::register_ports();
        mod_letters::register_ports();
        mod_invoicing::register_ports();
    }
    // Module catalog/versions/instances are derived from the manifest on every start.
    if let Err(err) = state.modules.sync_catalog().await {
        tracing::warn!(error = %err, "sinkronisasi katalog modul gagal; memakai manifest tertanam");
    }
    // Registry changes in another instance drop the local cache within ≤ 5 seconds.
    state.modules.spawn_invalidation_listener().await;
    edutren_core::write_audit::spawn_partition_maintenance(state.pool.clone());

    #[cfg(feature = "embedded")]
    state
        .jobs
        .register(mod_google_workspace::departures::job())
        .await;
    #[cfg(feature = "embedded")]
    state.jobs.register(mod_invoicing::job()).await;

    // Scheduled job runner; claims take a DB lock, so it is safe across many
    // instances (SaaS profile).
    edutren_core::scheduler::spawn(state.clone());

    // The outbox consumer runs in the gateway (not in module processes).
    #[cfg(feature = "embedded")]
    outbox::spawn(state.clone());
    #[cfg(feature = "embedded")]
    outbox::spawn_webhooks(state.clone());

    #[cfg(not(feature = "embedded"))]
    if config.modules_mode == ModulesMode::Embedded {
        tracing::warn!(
            "Binary ini dibangun tanpa modul embedded; EDUTREN_MODULES=embedded tidak menyediakan rute modul. Gunakan sidecar."
        );
    }

    // Runtime route/service/port table from the manifests in the registry.
    // Catalog/placement changes apply without restarting the gateway.
    let runtime = state.runtime().await?;

    // Old sidecars stay alive until the core process stops; restarting the service
    // loads newly downloaded module binaries.
    let sidecars = edutren_module_gateway::module_host::start_sidecars(&state, &runtime).await;
    if !sidecars.is_empty() {
        tracing::info!(count = sidecars.len(), "Modul sidecar aktif");
    }
    let _sidecars = sidecars;

    let cors = cors_layer(&config);

    // The merged document only includes modules served by this build.
    let openapi = openapi_document();

    #[allow(unused_mut)]
    let mut public =
        edutren_core::domains::public_router().nest("/sso", edutren_identity::sso::public_router());
    // Module placement is only decided in `targets` (see above).
    #[cfg(feature = "embedded")]
    if config.modules_mode == ModulesMode::Embedded {
        public = public
            .merge(mod_website::public_router())
            .merge(mod_repository::public_router())
            .merge(mod_invoicing::public_router())
            .merge(mod_students::public_router())
            // QR dokumen bertanda tangan menunjuk `/verify/{id}` atau `/verify/token/{token}` (edutren-shared pdf_qr).
            .merge(mod_sign::public_router())
            // QR kartu identitas menunjuk `/verify/card/{token}`.
            .merge(mod_id_cards::public_router())
            .merge(mod_journal::public_router())
            .merge(mod_services::public_router());
    }
    if config.modules_mode == ModulesMode::Sidecar {
        public = public.fallback(edutren_module_gateway::module_host::public_fallback);
    }
    // Public routes read cross-tenant data with an intentional RLS bypass.
    let public = public.layer(from_fn(edutren_core::middleware::public_scope));

    #[allow(unused_mut)]
    // Home summary: one aggregate request replaces ~9 full list calls.
    let mut api = api_v1_router()
        .nest("/public", public)
        .merge(dashboard::router());

    #[cfg(feature = "embedded")]
    if config.modules_mode == ModulesMode::Embedded {
        api = embedded_module_routes(&state, api);
    }
    if config.modules_mode == ModulesMode::Sidecar {
        api = api.fallback(edutren_module_gateway::module_host::module_fallback);
    }

    // API documentation is only for development/demo; production does not mount it.
    let docs = (!config.is_production()).then_some(openapi);
    let app = assemble_app(state, api, cors, docs);

    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "Edutren HTTP server listening");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

/// Modules compiled into the core binary (`embedded` mode, the default).
#[cfg(feature = "embedded")]
fn embedded_module_routes(state: &AppState, api: Router<AppState>) -> Router<AppState> {
    api.nest(
        "/approvals",
        mod_approvals::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Approvals,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/sign",
        mod_sign::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Sign,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/letters",
        mod_letters::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Letters,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/employees",
        mod_employees::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Employees,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/employees",
        mod_employees::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Employees,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/students",
        mod_students::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Students,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/attendance",
        mod_attendance::router()
            .layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Attendance,
                        req,
                        next,
                    )
                },
            ))
            .layer(from_fn_with_state(state.clone(), idempotency_guard)),
    )
    .nest(
        "/invoicing",
        mod_invoicing::router()
            .layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Invoicing,
                        req,
                        next,
                    )
                },
            ))
            .layer(from_fn_with_state(state.clone(), idempotency_guard)),
    )
    .nest(
        "/portal/cbt",
        mod_cbt::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Cbt,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/discipline",
        mod_discipline::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Discipline,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/evote",
        mod_evote::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Evote,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/parent_shop",
        mod_services::parent_shop_portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::ParentShop,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/counseling",
        mod_counseling::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Counseling,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/academic",
        mod_academic::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Academic,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/higher_ed",
        mod_higher_ed::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Academic,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/boarding",
        mod_boarding::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Boarding,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/payroll",
        mod_payroll::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Payroll,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/courses",
        mod_courses::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Courses,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/invoicing",
        mod_invoicing::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Invoicing,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/attendance",
        mod_attendance::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Attendance,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/time_off",
        mod_time_off::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::TimeOff,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/expenses",
        mod_expenses::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Expenses,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/google_workspace",
        mod_google_workspace::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::GoogleWorkspace,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/appraisals",
        mod_appraisals::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Appraisals,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/letters",
        mod_letters::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Letters,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/id_cards",
        mod_id_cards::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::IdCards,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/wallet",
        mod_wallet::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Wallet,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/elearning",
        mod_elearning::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Elearning,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/industry",
        mod_industry::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Industry,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/portal/library",
        mod_library::portal_router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Portal,
                    ModuleCode::Library,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/id_cards",
        mod_id_cards::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::IdCards,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/wallet",
        mod_wallet::router()
            .layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Wallet,
                        req,
                        next,
                    )
                },
            ))
            .layer(from_fn_with_state(state.clone(), idempotency_guard)),
    )
    .nest(
        "/pos",
        mod_pos::router()
            .layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Pos,
                        req,
                        next,
                    )
                },
            ))
            .layer(from_fn_with_state(state.clone(), idempotency_guard)),
    )
    .nest(
        "/inventory",
        mod_inventory::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Inventory,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/expenses",
        mod_expenses::router()
            .layer(from_fn_with_state(
                state.clone(),
                |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                    module_guard(
                        State(s),
                        auth,
                        RouteAudience::Staff,
                        ModuleCode::Expenses,
                        req,
                        next,
                    )
                },
            ))
            .layer(from_fn_with_state(state.clone(), idempotency_guard)),
    )
    .nest(
        "/accounting",
        mod_accounting::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Accounting,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/assets",
        mod_assets::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Assets,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/time_off",
        mod_time_off::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::TimeOff,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/payroll",
        mod_payroll::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Payroll,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/recruitment",
        mod_recruitment::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Recruitment,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/appraisals",
        mod_appraisals::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Appraisals,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/academic",
        mod_academic::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Academic,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/teaching_modules",
        mod_teaching_modules::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::TeachingModules,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/elearning",
        mod_elearning::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Elearning,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/cbt",
        mod_cbt::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Cbt,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/counseling",
        mod_counseling::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Counseling,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/student_affairs",
        mod_student_affairs::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::StudentAffairs,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/discipline",
        mod_discipline::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Discipline,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/evote",
        mod_evote::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Evote,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/industry",
        mod_industry::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Industry,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/library",
        mod_library::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Library,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/boarding",
        mod_boarding::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Boarding,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/courses",
        mod_courses::router().layer(from_fn_with_state(
            state.clone(),
            |State(s): State<AppState>, auth: AuthContext, req: Request, next: Next| {
                module_guard(
                    State(s),
                    auth,
                    RouteAudience::Staff,
                    ModuleCode::Courses,
                    req,
                    next,
                )
            },
        )),
    )
    .nest(
        "/website",
        module_route(state, ModuleCode::Website, mod_website::router()),
    )
    .nest(
        "/blog",
        module_route(state, ModuleCode::Blog, mod_website::blog_router()),
    )
    .nest(
        "/pddikti",
        module_route(state, ModuleCode::PddiktiConnector, mod_pddikti::router()),
    )
    .nest(
        "/repository",
        module_route(state, ModuleCode::Repository, mod_repository::router()),
    )
    .nest(
        "/journal",
        module_route(state, ModuleCode::Journal, mod_journal::router()),
    )
    .nest(
        "/qa",
        module_route(state, ModuleCode::QualityAssurance, mod_qa::spmi_router()),
    )
    .nest(
        "/lppm",
        module_route(state, ModuleCode::LppmActivities, mod_qa::lppm_router()),
    )
    .nest(
        "/higher_ed",
        module_route(state, ModuleCode::Academic, mod_higher_ed::router()),
    )
    .nest(
        "/alumni",
        module_route(state, ModuleCode::Alumni, mod_services::alumni_router()),
    )
    .nest(
        "/installments",
        module_route(
            state,
            ModuleCode::Installments,
            mod_services::installments_router(),
        ),
    )
    .nest(
        "/ziswaf",
        module_route(state, ModuleCode::Ziswaf, mod_services::ziswaf_router()),
    )
    .nest(
        "/cooperative",
        module_route(
            state,
            ModuleCode::Cooperative,
            mod_services::cooperative_router(),
        ),
    )
    .nest(
        "/parent_shop",
        module_route(
            state,
            ModuleCode::ParentShop,
            mod_services::parent_shop_router(),
        ),
    )
    .nest(
        "/guest_house",
        module_route(
            state,
            ModuleCode::GuestHouse,
            mod_services::guest_house_router(),
        ),
    )
    .nest(
        "/kiosk",
        module_route(state, ModuleCode::Kiosk, mod_services::kiosk_router()),
    )
    .nest(
        "/transport",
        module_route(
            state,
            ModuleCode::Transport,
            mod_services::transport_router(),
        ),
    )
    .nest(
        "/front_office",
        module_route(
            state,
            ModuleCode::FrontOffice,
            mod_services::front_office_router(),
        ),
    )
    .nest(
        "/obe",
        module_route(state, ModuleCode::Obe, mod_services::obe_router()),
    )
    .nest(
        "/open_api",
        module_route(state, ModuleCode::OpenApi, mod_services::open_api_router()),
    )
    // Integrasi layanan luar tahap rencana (kode dasar, belum memanggil layanan luar).
    .nest(
        "/dapodik_emis",
        module_route(
            state,
            ModuleCode::DapodikEmis,
            mod_integrations::dapodik_emis_router(),
        ),
    )
    .nest(
        "/whatsapp",
        module_route(
            state,
            ModuleCode::Whatsapp,
            mod_integrations::whatsapp_router(),
        ),
    )
    .nest(
        "/ai_assistant",
        module_route(
            state,
            ModuleCode::AiAssistant,
            mod_integrations::ai_assistant_router(),
        ),
    )
    .nest(
        "/google_workspace",
        module_route(
            state,
            ModuleCode::GoogleWorkspace,
            mod_google_workspace::router(),
        ),
    )
}

async fn health_live() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::OK,
        Json(serde_json::json!({ "status": "live" })),
    )
}

/// OpenAPI document for `/api/docs/openapi.json`.
///
/// Intentionally `serde_json::Value`: the document is already JSON, and `utoipa` 6
/// cannot parse free-form schemas (`{}` from `serde_json::Value`,
/// e.g. `terminology`/`value`) back into `RefOr<Schema>`. Converting to the
/// `utoipa::openapi::OpenApi` type first made the server panic on start.
fn openapi_document() -> serde_json::Value {
    #[cfg(feature = "embedded")]
    {
        edutren_api::module_openapi::merged(&edutren_shared::ALL_MODULES)
    }
    #[cfg(not(feature = "embedded"))]
    {
        serde_json::to_value(<edutren_api::CoreApiDoc as utoipa::OpenApi>::openapi())
            .expect("OpenAPI inti harus dapat diserialisasi")
    }
}

async fn health_ready(State(state): State<AppState>) -> (StatusCode, Json<serde_json::Value>) {
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (
            StatusCode::OK,
            Json(serde_json::json!({ "status": "ready", "database": "ok" })),
        ),
        Err(err) => {
            tracing::error!(error = %err, "Readiness database check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({ "status": "unavailable", "database": "error" })),
            )
        }
    }
}

#[cfg(test)]
mod docs_tests {
    use super::openapi_document;

    /// Regression: the OpenAPI document must be served as JSON without
    /// converting to the `utoipa::openapi::OpenApi` type, which always panics in
    /// utoipa 6 because free-form `{}` schemas cannot be parsed back.
    #[test]
    fn dokumen_openapi_berisi_rute() {
        let doc = openapi_document();
        let paths = doc["paths"]
            .as_object()
            .expect("dokumen OpenAPI harus punya objek paths");
        assert!(!paths.is_empty(), "dokumen OpenAPI tanpa rute");
        assert!(doc["components"].is_object(), "komponen OpenAPI hilang");
        assert_eq!(doc["openapi"], "3.1.0");
    }
}
