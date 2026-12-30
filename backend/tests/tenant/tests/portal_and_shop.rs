//! What students, guardians, and the shop do every day: take an exam, ask for a letter, and sell
//! and buy goods whose stock and journals follow. Real database; skipped when `DATABASE_URL` is
//! unset.

mod common;

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
    middleware::from_fn_with_state,
};
use edutren_core::{
    config::AppConfig,
    db::create_pg_pool,
    middleware::{AuthContext, ClientPlatform, JwtClaims, tenant_scope},
    state::AppState,
    tenant::{self, TenantContext},
};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

struct World {
    app: Router,
    state: AppState,
    pool: PgPool,
    scope: Uuid,
    user: Uuid,
    teacher: String,
    office: String,
    shop: String,
    cashier: String,
    treasurer: String,
    counselor: String,
    /// Citra and Andi are siblings in class X A; Budi is in no class.
    citra: String,
    andi: String,
    budi: String,
    guardian: String,
    pupils: [Uuid; 3],
    class: Uuid,
}

fn token(sub: Uuid, institution: Uuid, role: &str) -> String {
    let claims = JwtClaims {
        sub,
        ctx_type: None,
        ctx_id: None,
        foundation_id: None,
        institution_id: Some(institution),
        role_code: Some(role.into()),
        is_superadmin: false,
        token_version: 0,
        permissions: None,
        exp: 4_000_000_000,
        iat: 0,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(std::env::var("JWT_ACCESS_SECRET").unwrap().as_bytes()),
    )
    .unwrap()
}

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn world() -> Option<World> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji portal dan toko dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 5).await.expect("koneksi database uji");
    common::migrate(&url).await;
    let mut config = AppConfig::from_env().expect("konfigurasi uji");
    config.module_identity_public_key = None;
    let state = AppState::new(pool.clone(), config);
    let app = Router::new()
        .nest("/accounting", mod_accounting::router())
        .nest("/cbt", mod_cbt::router())
        .nest("/counseling", mod_counseling::router())
        .nest("/letters", mod_letters::router())
        .nest("/pos", mod_pos::router())
        .nest("/portal/cbt", mod_cbt::portal_router())
        .nest("/portal/letters", mod_letters::portal_router())
        .layer(from_fn_with_state(state.clone(), tenant_scope))
        .with_state(state.clone());

    let scope = Uuid::now_v7();
    let tail = scope.simple().to_string()[20..].to_string();
    let [period, grade, class] = [(); 3].map(|()| Uuid::now_v7());
    // Staff, guardian, Citra, Andi, Budi.
    let persons = [(); 5].map(|()| Uuid::now_v7());
    let users = [(); 5].map(|()| Uuid::now_v7());
    let pupils = [(); 3].map(|()| Uuid::now_v7());
    let staff = |role: &str| token(users[0], scope, role);
    let world = World {
        teacher: staff("TEACHER"),
        office: staff("INSTITUTION_ADMIN"),
        shop: staff("STORE_MANAGER"),
        cashier: staff("CASHIER"),
        treasurer: staff("TREASURER"),
        counselor: staff("COUNSELOR"),
        guardian: token(users[1], scope, "GUARDIAN"),
        citra: token(users[2], scope, "STUDENT"),
        andi: token(users[3], scope, "STUDENT"),
        budi: token(users[4], scope, "STUDENT"),
        user: users[0],
        app,
        state,
        pool,
        scope,
        pupils,
        class,
    };
    let mut statements = vec![format!(
        "INSERT INTO core_institutions (id, governance_mode, category, code, name)
         VALUES ('{scope}', 'STANDALONE', 'FORMAL', 'H{tail}', 'Sekolah Uji Harian')"
    )];
    for (i, name) in ["Bu Rina", "Pak Wali", "Citra", "Andi", "Budi"]
        .iter()
        .enumerate()
    {
        let (person, user) = (persons[i], users[i]);
        statements.push(format!(
            "INSERT INTO core_persons (id, nik, full_name, birth_date)
             VALUES ('{person}', '{i}H{tail}', '{name}', '2000-01-01')"
        ));
        statements.push(format!(
            "INSERT INTO core_users (id, email, full_name, password_hash, person_id)
             VALUES ('{user}', 'h{i}-{tail}@uji.test', '{name}', 'x', '{person}')"
        ));
        if i >= 2 {
            statements.push(format!(
                "INSERT INTO m_students.mod_students
                     (id, scope_type, scope_id, nik, full_name, birth_date, person_id)
                 VALUES ('{}', 'INSTITUTION', '{scope}', '{i}H{tail}', '{name}', '2000-01-01',
                         '{person}')",
                pupils[i - 2]
            ));
        }
    }
    statements.push(format!(
        "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
         VALUES ('{0}', '{1}'), ('{0}', '{2}')",
        persons[1], persons[2], persons[3]
    ));
    statements.push(format!(
        "INSERT INTO m_academic.edu_academic_periods
             (id, scope_type, scope_id, name, starts_on, ends_on, is_active)
         VALUES ('{period}', 'INSTITUTION', '{scope}', 'Ganjil', '2098-07-01', '2098-12-20', TRUE)"
    ));
    statements.push(format!(
        "INSERT INTO m_academic.edu_grade_levels (id, scope_type, scope_id, name)
         VALUES ('{grade}', 'INSTITUTION', '{scope}', 'X')"
    ));
    statements.push(format!(
        "INSERT INTO m_academic.edu_study_groups
             (id, scope_type, scope_id, period_id, grade_level_id, name, group_type)
         VALUES ('{class}', 'INSTITUTION', '{scope}', '{period}', '{grade}', 'X A',
                 'PRIMARY_HOMEROOM')"
    ));
    for pupil in &pupils[..2] {
        statements.push(format!(
            "INSERT INTO m_academic.edu_study_group_memberships
                 (id, scope_type, scope_id, study_group_id, student_id)
             VALUES (gen_random_uuid(), 'INSTITUTION', '{scope}', '{class}', '{pupil}')"
        ));
    }
    for sql in statements {
        world.run(&sql).await;
    }
    Some(world)
}

impl World {
    async fn run(&self, sql: &str) {
        tenant::scope(bypass(), async {
            sqlx::query(sql)
                .execute(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"));
        })
        .await;
    }

    async fn scalar<T>(&self, sql: &str) -> T
    where
        T: Send + Unpin + sqlx::Type<sqlx::Postgres> + for<'r> sqlx::Decode<'r, sqlx::Postgres>,
    {
        tenant::scope(bypass(), async {
            sqlx::query_scalar(sql)
                .fetch_one(&self.pool)
                .await
                .unwrap_or_else(|error| panic!("{sql}: {error}"))
        })
        .await
    }

    async fn seed(&self, table: &str, columns: &str, values: &str) -> Uuid {
        let id = Uuid::now_v7();
        self.run(&format!(
            "INSERT INTO {table} (id, scope_type, scope_id, {columns})
             VALUES ('{id}', 'INSTITUTION', '{}', {values})",
            self.scope
        ))
        .await;
        id
    }

    async fn send(
        &self,
        token: &str,
        method: &str,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 1 << 20)
            .await
            .unwrap();
        let body = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
        (status, body)
    }

    async fn ok(&self, token: &str, method: &str, path: &str, body: Value) -> Value {
        let (status, reply) = self.send(token, method, path, body.clone()).await;
        assert_eq!(status, StatusCode::OK, "{method} {path} {body}: {reply}");
        reply["data"].clone()
    }

    async fn refused(&self, token: &str, method: &str, path: &str, body: Value) -> String {
        let (status, reply) = self.send(token, method, path, body.clone()).await;
        assert!(
            status.is_client_error(),
            "{method} {path} {body} harus ditolak: {status} {reply}"
        );
        reply["error"]["code"]
            .as_str()
            .or(reply["code"].as_str())
            .unwrap_or_else(|| panic!("tanpa kode: {reply}"))
            .to_string()
    }

    /// Debit minus credit of the account behind a mapping key.
    async fn balance(&self, key: &str) -> i64 {
        self.scalar(&format!(
            "SELECT COALESCE(SUM(l.debit_minor - l.credit_minor), 0)::bigint
             FROM m_accounting.mod_journal_lines l
             JOIN m_accounting.mod_journal_account_mappings m ON m.account_id = l.account_id
             WHERE m.scope_id = '{}' AND m.mapping_key = '{key}'",
            self.scope
        ))
        .await
    }

    async fn stock(&self, product: Uuid) -> i32 {
        self.scalar(&format!(
            "SELECT stock_qty FROM m_pos.pos_products WHERE id = '{product}'"
        ))
        .await
    }

    /// The decision that arrives from the approvals module.
    async fn approve_void(&self, sale: &Value) {
        let request = Uuid::now_v7();
        self.run(&format!(
            "INSERT INTO m_pos.mod_pos_void_requests (id, scope_type, scope_id, sale_id, reason)
             VALUES ('{request}', 'INSTITUTION', '{}', '{}', 'Salah input')",
            self.scope,
            sale["id"].as_str().unwrap()
        ))
        .await;
        let auth = AuthContext {
            user_id: self.user,
            ctx_type: None,
            ctx_id: None,
            foundation_id: None,
            institution_id: Some(self.scope),
            role_code: Some("INSTITUTION_ADMIN".into()),
            permissions: None,
            is_superadmin: false,
            token_version: 0,
            client_platform: ClientPlatform::Web,
            brand_app_id: None,
            client_ip: None,
            user_agent: None,
        };
        let own = TenantContext {
            institution_id: Some(self.scope),
            ..TenantContext::default()
        };
        let done = tenant::scope(
            own,
            mod_pos::apply_void_decision(&self.state, &auth, request, "APPROVED"),
        )
        .await
        .expect("pembatalan penjualan");
        assert!(done);
    }
}

/// One number for the stock: selling takes from it, a void puts it back, and the journals follow
/// purchase, payment, sale, cost, and correction.
#[tokio::test]
async fn the_shop_sells_its_own_stock_and_books_it() {
    let Some(w) = world().await else { return };
    let keys = w
        .ok(
            &w.treasurer,
            "POST",
            "/accounting/mappings/standard",
            json!({}),
        )
        .await;
    assert_eq!(keys.as_array().unwrap().len(), 10);
    let again = w
        .ok(
            &w.treasurer,
            "POST",
            "/accounting/mappings/standard",
            json!({}),
        )
        .await;
    assert_eq!(keys, again, "menekan dua kali tidak menambah akun");
    assert_eq!(
        w.refused(
            &w.cashier,
            "POST",
            "/accounting/mappings/standard",
            json!({})
        )
        .await,
        "PERMISSION_DENIED"
    );

    let outlet = w
        .seed("m_pos.pos_outlets", "name, kind", "'Koperasi', 'KOPERASI'")
        .await;
    let canteen = w
        .seed("m_pos.pos_outlets", "name, kind", "'Kantin', 'KANTIN'")
        .await;
    let product = async |outlet: Uuid, sku: &str, more: Value| -> Uuid {
        let mut body = json!({ "outlet_id": outlet, "sku": sku, "name": format!("Barang {sku}"),
                               "cost_minor": 1000, "price_minor": 1500 });
        for (key, value) in more.as_object().unwrap() {
            body[key] = value.clone();
        }
        let row = w.ok(&w.shop, "POST", "/pos/products", body).await;
        row["id"].as_str().unwrap().parse().unwrap()
    };
    let book = product(outlet, "BK", json!({})).await;
    let snack = product(
        outlet,
        "SN",
        json!({ "stock_qty": 4, "is_consignment": true }),
    )
    .await;
    let rice = product(canteen, "NS", json!({})).await;

    let mut nonce = 0;
    let mut cart = |lines: &[(Uuid, i64)]| {
        nonce += 1;
        let items: Vec<Value> = lines
            .iter()
            .map(|(id, quantity)| json!({ "product_id": id, "quantity": quantity }))
            .collect();
        json!({ "items": items, "payment_method": "CASH", "client_nonce": format!("n-{nonce}-{outlet}") })
    };

    // The drawer comes first.
    assert_eq!(
        w.refused(&w.cashier, "POST", "/pos", cart(&[(book, 1)]))
            .await,
        "POS_SHIFT_REQUIRED"
    );
    let shift = w
        .ok(
            &w.cashier,
            "POST",
            "/pos/shifts",
            json!({ "outlet_id": outlet }),
        )
        .await;

    // Not counted yet: sold without a limit, and no cost to book.
    w.ok(&w.cashier, "POST", "/pos", cart(&[(book, 2)])).await;
    assert_eq!(w.stock(book).await, 0);
    assert_eq!(w.balance("REVENUE").await, -3000);
    assert_eq!(w.balance("COGS").await, 0);

    // Receiving goods starts the count.
    let supplier = w
        .ok(
            &w.shop,
            "POST",
            "/pos/suppliers",
            json!({ "name": "CV Satu", "kind": "DISTRIBUTOR" }),
        )
        .await["id"]
        .clone();
    let bought = w
        .ok(
            &w.shop,
            "POST",
            "/pos/purchases",
            json!({ "outlet_id": outlet, "supplier_id": supplier, "ordered_on": "2026-01-10",
                    "items": [{ "product_id": book, "quantity": 10, "cost_minor": 1200 }] }),
        )
        .await;
    let one = format!("/pos/purchases/{}", bought["id"].as_str().unwrap());
    for status in ["ORDERED", "RECEIVED"] {
        w.ok(
            &w.shop,
            "POST",
            &format!("{one}/status"),
            json!({ "status": status }),
        )
        .await;
    }
    assert_eq!(w.stock(book).await, 10);
    assert_eq!(w.balance("INVENTORY").await, 12_000);
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -12_000);
    let cash = w.balance("CASH").await;
    let pay = async |status: &str| {
        w.ok(
            &w.shop,
            "POST",
            &format!("{one}/payment"),
            json!({ "payment_status": status }),
        )
        .await
    };
    pay("PAID").await;
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, 0);
    assert_eq!(w.balance("CASH").await, cash - 12_000);
    pay("UNPAID").await;
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -12_000);
    assert_eq!(w.balance("CASH").await, cash);
    pay("PAID").await;
    assert_eq!(
        w.balance("CASH").await,
        cash - 12_000,
        "lunas lagi dicatat lagi"
    );

    // A sale takes the stock and books its cost; goods on consignment become a debt.
    let sale = w
        .ok(&w.cashier, "POST", "/pos", cart(&[(book, 3), (snack, 1)]))
        .await;
    assert_eq!(sale["total_minor"], 6000);
    assert_eq!(sale["outlet_id"], json!(outlet));
    assert_eq!((w.stock(book).await, w.stock(snack).await), (7, 3));
    assert_eq!(w.balance("COGS").await, 4600);
    assert_eq!(w.balance("INVENTORY").await, 8400);
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -1000);

    for (lines, code) in [
        (vec![(book, 8)], "INSUFFICIENT_STOCK"),
        (vec![(book, 1), (rice, 1)], "POS_SALE_TWO_OUTLETS"),
        (vec![(rice, 1)], "POS_SHIFT_OTHER_OUTLET"),
        (vec![(Uuid::now_v7(), 1)], "POS_PRODUCT_NOT_FOUND"),
    ] {
        assert_eq!(
            w.refused(&w.cashier, "POST", "/pos", cart(&lines)).await,
            code
        );
    }
    assert_eq!(
        w.stock(book).await,
        7,
        "penjualan yang ditolak tidak mengubah stok"
    );
    let mut cheap = cart(&[(book, 1)]);
    cheap["items"][0]["price_minor"] = json!(1);
    let (status, _) = w.send(&w.cashier, "POST", "/pos", cheap).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "kasir tidak mengubah harga");

    // Two registers sell the last goods at the same moment.
    let (one_sale, two_sale) = (cart(&[(book, 4)]), cart(&[(book, 4)]));
    let (a, b) = tokio::join!(
        w.send(&w.cashier, "POST", "/pos", one_sale),
        w.send(&w.cashier, "POST", "/pos", two_sale)
    );
    assert_eq!(
        [a.0, b.0].iter().filter(|code| code.is_success()).count(),
        1,
        "{a:?} {b:?}"
    );
    assert_eq!(w.stock(book).await, 3);

    w.approve_void(&sale).await;
    assert_eq!((w.stock(book).await, w.stock(snack).await), (6, 4));
    let shift = format!("/pos/shifts/{}", shift["id"].as_str().unwrap());
    let counted = w.ok(&w.cashier, "GET", &shift, Value::Null).await;
    assert_eq!(
        (
            &counted["sales_total_minor"],
            &counted["expected_cash_minor"]
        ),
        (&json!(9000), &json!(9000)),
        "2 buku dan 4 buku; yang dibatalkan keluar lagi"
    );
    assert_eq!(w.balance("COGS").await, 4800, "tinggal penjualan 4 buku");
    assert_eq!(w.balance("INVENTORY").await, 7200);
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, 0);

    // Counting the shelf by hand.
    let count = format!("/pos/products/{book}/stock");
    let spoiled = json!({ "kind": "RUSAK", "quantity": 1, "note": "Basah" });
    assert_eq!(
        w.refused(&w.cashier, "POST", &count, spoiled.clone()).await,
        "PERMISSION_DENIED"
    );
    w.ok(&w.shop, "POST", &count, spoiled).await;
    assert_eq!(w.stock(book).await, 5);
    assert_eq!(w.balance("INVENTORY").await, 6000);
    assert_eq!(w.balance("EXPENSE").await, 1200);
    w.ok(
        &w.shop,
        "POST",
        &count,
        json!({ "kind": "OPNAME", "quantity": 6 }),
    )
    .await;
    assert_eq!(w.balance("EXPENSE").await, 0);
    let first = w
        .ok(
            &w.shop,
            "POST",
            &format!("/pos/products/{rice}/stock"),
            json!({ "kind": "OPNAME", "quantity": 20 }),
        )
        .await;
    assert_eq!(first["track_stock"], true);
    assert_eq!(
        w.balance("INVENTORY").await,
        7200,
        "hitungan pertama bukan untung"
    );
    let moves: i64 = w
        .scalar(&format!(
            "SELECT SUM(quantity)::bigint FROM m_pos.pos_stock_moves WHERE product_id = '{book}'"
        ))
        .await;
    assert_eq!(moves, 6, "mutasi menjelaskan seluruh stok");
    let history = format!("/pos/stock-moves?product_id={book}");
    let rows = w.ok(&w.shop, "GET", &history, Value::Null).await;
    let listed: i64 = rows
        .as_array()
        .expect("daftar mutasi")
        .iter()
        .map(|row| row["quantity"].as_i64().unwrap_or_default())
        .sum();
    assert_eq!(listed, 6, "pengelola toko membaca riwayat yang sama");
    assert_eq!(
        w.refused(&w.cashier, "GET", &history, Value::Null).await,
        "PERMISSION_DENIED"
    );
}

/// Goods on consignment are not owed until they are sold, so paying a purchase leaves them out.
#[tokio::test]
async fn paying_a_purchase_leaves_out_goods_on_consignment() {
    let Some(w) = world().await else { return };
    let standard = "/accounting/mappings/standard";
    w.ok(&w.treasurer, "POST", standard, json!({})).await;
    let outlet = w
        .seed("m_pos.pos_outlets", "name, kind", "'Koperasi', 'KOPERASI'")
        .await;
    let product = |sku: &str, consigned: bool| {
        json!({ "outlet_id": outlet, "sku": sku, "name": sku, "cost_minor": 1000,
                "price_minor": 1500, "is_consignment": consigned })
    };
    let mut ids = Vec::new();
    for (sku, consigned) in [("BUKU", false), ("KERIPIK", true)] {
        let row = w
            .ok(&w.shop, "POST", "/pos/products", product(sku, consigned))
            .await;
        ids.push(row["id"].as_str().unwrap().to_string());
    }
    let supplier = json!({ "name": "Bu Ani", "kind": "KONSINYASI" });
    let supplier = w.ok(&w.shop, "POST", "/pos/suppliers", supplier).await["id"].clone();
    let order = async |items: Value| {
        let body = json!({ "outlet_id": outlet, "supplier_id": supplier,
                           "ordered_on": "2026-01-10", "items": items });
        let row = w.ok(&w.shop, "POST", "/pos/purchases", body).await;
        let path = format!("/pos/purchases/{}", row["id"].as_str().unwrap());
        let ordered = json!({ "status": "ORDERED" });
        w.ok(&w.shop, "POST", &format!("{path}/status"), ordered)
            .await;
        path
    };
    let books = async || {
        let mut found = Vec::new();
        for account in ["INVENTORY", "ACCOUNTS_PAYABLE", "CASH"] {
            found.push(w.balance(account).await);
        }
        found
    };
    let paid = json!({ "payment_status": "PAID" });
    let received = json!({ "status": "RECEIVED" });

    let mixed = order(json!([
        { "product_id": ids[0], "quantity": 10, "cost_minor": 1200 },
        { "product_id": ids[1], "quantity": 5, "cost_minor": 800 },
    ]))
    .await;
    // Paid before the goods arrive: the debt is negative only by what the shop will own.
    w.ok(&w.shop, "POST", &format!("{mixed}/payment"), paid.clone())
        .await;
    assert_eq!(books().await, [0, 12_000, -12_000]);
    w.ok(&w.shop, "POST", &format!("{mixed}/status"), received)
        .await;
    assert_eq!(books().await, [12_000, 0, -12_000]);

    let consigned = order(json!([
        { "product_id": ids[1], "quantity": 5, "cost_minor": 800 },
    ]))
    .await;
    w.ok(&w.shop, "POST", &format!("{consigned}/payment"), paid)
        .await;
    assert_eq!(books().await, [12_000, 0, -12_000], "semua barang titipan");

    // The kind decides how the goods are booked, so it stays once they were ordered.
    let path = format!("/pos/products/{}", ids[1]);
    assert_eq!(
        w.refused(&w.shop, "PATCH", &path, product("KERIPIK", false))
            .await,
        "POS_CONSIGNMENT_FIXED"
    );
    let mut dearer = product("KERIPIK", true);
    dearer["price_minor"] = json!(2000);
    w.ok(&w.shop, "PATCH", &path, dearer).await;
}

/// Sold goods on consignment are owed to their owner until a payout; a void takes the debt back,
/// also after it was paid. The payable account says the same as the list.
#[tokio::test]
async fn consignors_are_paid_for_what_was_sold() {
    let Some(w) = world().await else { return };
    let standard = "/accounting/mappings/standard";
    w.ok(&w.treasurer, "POST", standard, json!({})).await;
    let id = |row: &Value| row["id"].as_str().unwrap().to_string();
    let outlet = w
        .seed("m_pos.pos_outlets", "name, kind", "'Koperasi', 'KOPERASI'")
        .await;
    let mut suppliers = Vec::new();
    for name in ["Bu Ani", "Pak Budi"] {
        let body = json!({ "name": name, "kind": "KONSINYASI" });
        suppliers.push(id(&w.ok(&w.shop, "POST", "/pos/suppliers", body).await));
    }
    let product = |sku: &str, more: Value| {
        let mut body = json!({ "outlet_id": outlet, "sku": sku, "name": sku, "cost_minor": 800,
                               "price_minor": 1000, "is_consignment": true });
        for (key, value) in more.as_object().unwrap() {
            body[key] = value.clone();
        }
        body
    };
    let add = async |sku: &str, more: Value| {
        id(&w
            .ok(&w.shop, "POST", "/pos/products", product(sku, more))
            .await)
    };
    let chips = add("KERIPIK", json!({ "consignor_id": suppliers[0] })).await;
    let cakes = add("KUE", json!({})).await;
    let own = json!({ "is_consignment": false, "consignor_id": suppliers[0] });
    assert_eq!(
        w.refused(&w.shop, "POST", "/pos/products", product("BUKU", own))
            .await,
        "POS_CONSIGNOR_NOT_NEEDED"
    );
    let stranger = json!({ "consignor_id": Uuid::now_v7() });
    let (status, _) = w
        .send(&w.shop, "POST", "/pos/products", product("X", stranger))
        .await;
    assert!(status.is_client_error());

    w.ok(
        &w.cashier,
        "POST",
        "/pos/shifts",
        json!({ "outlet_id": outlet }),
    )
    .await;
    let sell = async |product: &str, quantity: i64| {
        let body = json!({ "items": [{ "product_id": product, "quantity": quantity }],
                           "payment_method": "CASH", "client_nonce": Uuid::now_v7().to_string() });
        w.ok(&w.cashier, "POST", "/pos", body).await
    };
    let dues = async || w.ok(&w.shop, "GET", "/pos/consignment", Value::Null).await;
    let owed = async || -> Vec<(Value, i64)> {
        let rows = dues().await;
        let rows = rows.as_array().unwrap().iter();
        rows.map(|due| {
            (
                due["supplier_name"].clone(),
                due["total_minor"].as_i64().unwrap(),
            )
        })
        .collect()
    };
    let first = sell(&chips, 2).await;
    sell(&chips, 3).await;
    sell(&cakes, 1).await;
    assert_eq!(
        owed().await,
        [(Value::Null, 800), (json!("Bu Ani"), 4000)],
        "kue belum punya penitip"
    );
    assert_eq!(dues().await[1]["items"][0]["quantity"], 5);
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -4800);

    // What the shop owed before it kept track is entered by hand, and can be taken out again.
    let entries = "/pos/consignment/entries";
    let older = |product: &str, quantity: i64| {
        json!({ "supplier_id": suppliers[0], "product_id": product,
                "quantity": quantity, "cost_minor": 700 })
    };
    let plain = add("PENSIL", json!({ "is_consignment": false })).await;
    for (who, body, code) in [
        (&w.cashier, older(&chips, 4), "PERMISSION_DENIED"),
        (&w.shop, older(&chips, 0), "POS_QUANTITY_INVALID"),
        (&w.shop, older(&plain, 4), "POS_PRODUCT_NOT_CONSIGNED"),
    ] {
        assert_eq!(w.refused(who, "POST", entries, body).await, code);
    }
    let entry = w.ok(&w.shop, "POST", entries, older(&chips, 4)).await;
    let lines = dues().await[1]["items"].clone();
    assert_eq!(lines.as_array().unwrap().len(), 2);
    assert!(lines[0]["entry_id"].is_null());
    assert_eq!(lines[1]["entry_id"], entry["id"]);
    assert_eq!(lines[1]["amount_minor"], 2800);
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -7600);
    let entry = format!("{entries}/{}", id(&entry));
    w.ok(&w.shop, "DELETE", &entry, Value::Null).await;
    assert_eq!(owed().await[1], (json!("Bu Ani"), 4000));
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -4800);
    let sold: Uuid = tenant::scope(
        bypass(),
        sqlx::query_scalar(
            "SELECT id FROM m_pos.pos_consignment_dues WHERE product_id = $1::uuid LIMIT 1",
        )
        .bind(&chips)
        .fetch_one(&w.state.pool),
    )
    .await
    .unwrap();
    let sold = format!("{entries}/{sold}");
    assert_eq!(
        w.refused(&w.shop, "DELETE", &sold, Value::Null).await,
        "POS_CONSIGNMENT_FROM_SALE"
    );

    // The receipt: goods, outlet, and cashier, open to the cashier.
    let receipt = format!("/pos/{}", id(&first));
    let receipt = w.ok(&w.cashier, "GET", &receipt, Value::Null).await;
    assert_eq!(receipt["outlet_name"], "Koperasi");
    assert_eq!(receipt["cashier_name"], "Bu Rina");
    assert_eq!(receipt["items"][0]["item_name"], "KERIPIK");
    assert_eq!(receipt["items"][0]["price_minor"], 1000);
    let elsewhere = format!("/pos/{}", Uuid::now_v7());
    assert_eq!(
        w.refused(&w.cashier, "GET", &elsewhere, Value::Null).await,
        "SALE_NOT_FOUND"
    );

    // Filling in the consignor later hands over what was sold before.
    let path = format!("/pos/products/{cakes}");
    let given = json!({ "consignor_id": suppliers[1] });
    w.ok(&w.shop, "PATCH", &path, product("KUE", given)).await;
    assert_eq!(
        owed().await,
        [(json!("Bu Ani"), 4000), (json!("Pak Budi"), 800)]
    );
    // Left out of a change, the consignor stays.
    let kept = w
        .ok(&w.shop, "PATCH", &path, product("KUE", json!({})))
        .await;
    assert_eq!(kept["consignor_id"], json!(suppliers[1]));

    let payouts = "/pos/consignment-payouts";
    let pay = |expected: i64| json!({ "supplier_id": suppliers[0], "expected_minor": expected });
    for (who, body, code) in [
        (&w.cashier, pay(4000), "PERMISSION_DENIED"),
        (&w.treasurer, pay(4000), "PERMISSION_DENIED"),
        (&w.shop, pay(3000), "POS_CONSIGNMENT_CHANGED"),
    ] {
        assert_eq!(w.refused(who, "POST", payouts, body).await, code);
    }
    let cash = w.balance("CASH").await;
    // Pressed twice at the same moment: paid once.
    let (a, b) = tokio::join!(
        w.send(&w.shop, "POST", payouts, pay(4000)),
        w.send(&w.shop, "POST", payouts, pay(4000))
    );
    assert_eq!(
        [a.0, b.0].iter().filter(|code| code.is_success()).count(),
        1,
        "{a:?} {b:?}"
    );
    let paid = if a.0.is_success() { a.1 } else { b.1 }["data"].clone();
    assert!(paid["payout_number"].as_str().unwrap().starts_with("BT/"));
    assert_eq!(paid["items"][0]["quantity"], 5);
    assert_eq!(owed().await, [(json!("Pak Budi"), 800)]);
    assert_eq!(w.balance("CASH").await, cash - 4000);
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -800);
    assert_eq!(
        w.refused(&w.shop, "POST", payouts, pay(0)).await,
        "POS_CONSIGNMENT_NOTHING_DUE"
    );

    // Voided after it was paid: the next payout is lower.
    w.approve_void(&first).await;
    assert_eq!(owed().await[0], (json!("Bu Ani"), -1600));
    assert_eq!(
        w.refused(&w.shop, "POST", payouts, pay(-1600)).await,
        "POS_CONSIGNMENT_NOTHING_DUE"
    );
    sell(&chips, 4).await;
    let second = w.ok(&w.shop, "POST", payouts, pay(1600)).await;
    assert_eq!(second["items"][0]["quantity"], 2);

    // A payout that did not happen is owed again, and can be paid anew.
    let one = format!("{payouts}/{}", id(&second));
    let cancel = format!("{one}/cancel");
    let undone = w.ok(&w.shop, "POST", &cancel, json!({})).await;
    assert_eq!(undone["status"], "CANCELLED");
    assert_eq!(
        w.refused(&w.shop, "POST", &cancel, json!({})).await,
        "STATUS_FINAL"
    );
    assert_eq!(
        owed().await,
        [(json!("Bu Ani"), 1600), (json!("Pak Budi"), 800)]
    );
    assert_eq!(w.balance("ACCOUNTS_PAYABLE").await, -2400);
    w.ok(&w.shop, "POST", payouts, pay(1600)).await;
    let listed = format!("{payouts}?supplier_id={}", suppliers[0]);
    let listed = w.ok(&w.treasurer, "GET", &listed, Value::Null).await;
    assert_eq!(listed.as_array().unwrap().len(), 3);
    let kept = w.ok(&w.treasurer, "GET", &one, Value::Null).await;
    assert_eq!(
        kept["items"][0]["quantity"], 2,
        "rincian yang batal tetap ada"
    );

    // Someone else's goods under the same product would leave open whom to pay.
    let order = async |product: &str, supplier: &str| {
        let body = json!({ "outlet_id": outlet, "supplier_id": supplier,
                           "items": [{ "product_id": product, "quantity": 5 }] });
        let row = w.ok(&w.shop, "POST", "/pos/purchases", body).await;
        format!("/pos/purchases/{}/status", id(&row))
    };
    let received = json!({ "status": "RECEIVED" });
    let other = order(&chips, &suppliers[1]).await;
    assert_eq!(
        w.refused(&w.shop, "POST", &other, received.clone()).await,
        "POS_OTHER_CONSIGNOR"
    );
    let bread = add("ROTI", json!({})).await;
    let sale = sell(&bread, 1).await;
    let delivered = order(&bread, &suppliers[1]).await;
    w.ok(&w.shop, "POST", &delivered, received).await;
    assert_eq!(
        owed().await,
        [(json!("Pak Budi"), 1600)],
        "yang mengantar barang menjadi penitipnya"
    );

    // Whoever sold it asks for the void; nothing moves before an approver agrees.
    let ask = format!("/pos/{}/void", id(&sale));
    let why = json!({ "reason": "Salah barang" });
    w.ok(&w.cashier, "POST", &ask, why.clone()).await;
    assert_eq!(w.refused(&w.shop, "POST", &ask, why).await, "VOID_PENDING");
    assert_eq!(owed().await, [(json!("Pak Budi"), 1600)]);

    let gone = format!("/pos/suppliers/{}", suppliers[1]);
    assert_eq!(
        w.refused(&w.shop, "DELETE", &gone, Value::Null).await,
        "ROW_IN_USE"
    );
}

/// Questions and answers stay with teachers (K-82); the office still sees which exams run.
#[tokio::test]
async fn exam_questions_and_answers_are_for_teachers() {
    let Some(w) = world().await else { return };
    let staff = token(w.user, w.scope, "STAFF");
    let any = Uuid::now_v7();
    w.ok(&staff, "GET", "/cbt/exams", Value::Null).await;
    w.ok(&w.teacher, "GET", "/cbt/attempts", Value::Null).await;
    for path in [
        "/cbt/attempts".to_string(),
        format!("/cbt/sessions/{any}/attempts"),
        format!("/cbt/banks/{any}/questions"),
    ] {
        assert_eq!(
            w.refused(&staff, "GET", &path, Value::Null).await,
            "PERMISSION_DENIED",
            "{path}"
        );
    }
}

/// Opening, selling, counting, handing over, and the check by someone else.
#[tokio::test]
async fn a_cashier_shift_ends_with_a_count_someone_else_agrees_with() {
    let Some(w) = world().await else { return };
    let standard = "/accounting/mappings/standard";
    w.ok(&w.treasurer, "POST", standard, json!({})).await;
    let colleague = Uuid::now_v7();
    w.run(&format!(
        "INSERT INTO core_users (id, email, full_name, password_hash)
         VALUES ('{colleague}', 'k-{colleague}@uji.test', 'Bu Sari', 'x')"
    ))
    .await;
    let as_colleague = |role: &str| token(colleague, w.scope, role);
    let (other_cashier, manager, treasurer) = (
        as_colleague("CASHIER"),
        as_colleague("STORE_MANAGER"),
        as_colleague("TREASURER"),
    );
    let outlet = w
        .seed("m_pos.pos_outlets", "name, kind", "'Kantin', 'KANTIN'")
        .await;
    let shut = w
        .seed(
            "m_pos.pos_outlets",
            "name, kind, status",
            "'Koperasi', 'KOPERASI', 'CLOSED'",
        )
        .await;
    let rice = w
        .seed(
            "m_pos.pos_products",
            "outlet_id, sku, name, price_minor",
            &format!("'{outlet}', 'NS', 'Nasi', 1500"),
        )
        .await;
    let sell = |method: &str| {
        json!({ "items": [{ "product_id": rice, "quantity": 2 }], "payment_method": method,
                "client_nonce": Uuid::now_v7().to_string() })
    };
    let at = |outlet: Uuid| json!({ "outlet_id": outlet, "opening_cash_minor": 10_000 });
    let current = "/pos/shifts/current";

    assert_eq!(
        w.ok(&w.cashier, "GET", current, Value::Null).await,
        Value::Null
    );
    assert_eq!(
        w.refused(&w.cashier, "POST", "/pos/shifts", at(shut)).await,
        "POS_OUTLET_CLOSED"
    );
    // Pressed twice at the same moment: one drawer.
    let (a, b) = tokio::join!(
        w.send(&w.cashier, "POST", "/pos/shifts", at(outlet)),
        w.send(&w.cashier, "POST", "/pos/shifts", at(outlet))
    );
    assert_eq!(
        [a.0, b.0].iter().filter(|code| code.is_success()).count(),
        1,
        "{a:?} {b:?}"
    );
    assert_eq!(
        w.refused(&w.cashier, "POST", "/pos/shifts", at(outlet))
            .await,
        "POS_SHIFT_ALREADY_OPEN"
    );
    let shift = w.ok(&w.cashier, "GET", current, Value::Null).await["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        w.ok(&other_cashier, "GET", current, Value::Null).await,
        Value::Null,
        "shift kasir lain bukan milik saya"
    );

    // Only cash lands in the drawer.
    let handed = |method: &str, cash: i64| {
        let mut body = sell(method);
        body["cash_received_minor"] = json!(cash);
        body
    };
    assert_eq!(
        w.refused(&w.cashier, "POST", "/pos", handed("CASH", 2_900))
            .await,
        "POS_CASH_SHORT"
    );
    let cash_sale = w
        .ok(&w.cashier, "POST", "/pos", handed("CASH", 5_000))
        .await;
    assert_eq!(cash_sale["cash_received_minor"], 5_000);
    let qris_sale = w
        .ok(&w.cashier, "POST", "/pos", handed("QRIS", 5_000))
        .await;
    assert!(qris_sale["cash_received_minor"].is_null());
    let open = w.ok(&w.cashier, "GET", current, Value::Null).await;
    assert_eq!(
        (&open["sales_total_minor"], &open["expected_cash_minor"]),
        (&json!(6000), &json!(13_000))
    );
    let listed = format!("/pos?shift_id={shift}");
    let sales = w.ok(&w.shop, "GET", &listed, Value::Null).await;
    assert_eq!(sales.as_array().unwrap().len(), 2);

    let one = format!("/pos/shifts/{shift}");
    let (close, hand_over, verify) = (
        format!("{one}/close"),
        format!("{one}/deposit"),
        format!("{one}/verify"),
    );
    let short = json!({ "closing_cash_minor": 12_500, "note": "Salah kembalian" });
    for (who, path, body, code) in [
        (&other_cashier, &close, short.clone(), "POS_SHIFT_NOT_YOURS"),
        (
            &w.cashier,
            &close,
            json!({ "closing_cash_minor": 12_500 }),
            "POS_SHIFT_NOTE_REQUIRED",
        ),
        (
            &w.cashier,
            &close,
            json!({ "closing_cash_minor": 13_000, "deposited_minor": 13_001 }),
            "POS_DEPOSIT_INVALID",
        ),
        (&manager, &verify, json!({}), "STATUS_FINAL"),
        (
            &w.cashier,
            &hand_over,
            json!({ "deposited_minor": 1000 }),
            "STATUS_FINAL",
        ),
    ] {
        assert_eq!(w.refused(who, "POST", path, body).await, code, "{path}");
    }
    let closed = w.ok(&w.cashier, "POST", &close, short.clone()).await;
    assert_eq!(
        (&closed["status"], &closed["difference_minor"]),
        (&json!("CLOSED"), &json!(-500))
    );
    assert_eq!(
        w.refused(&w.cashier, "POST", &close, short).await,
        "STATUS_FINAL"
    );
    assert_eq!(
        w.refused(&w.cashier, "POST", "/pos", sell("CASH")).await,
        "POS_SHIFT_REQUIRED"
    );

    // Counted once: a later cancellation leaves the count alone, but its cash is no longer there.
    w.approve_void(&cash_sale).await;
    w.approve_void(&qris_sale).await;
    let after = w.ok(&w.cashier, "GET", &one, Value::Null).await;
    let seen = |row: &Value| {
        [
            "sales_total_minor",
            "expected_cash_minor",
            "difference_minor",
            "voided_total_minor",
            "voided_cash_minor",
        ]
        .map(|column| row[column].as_i64().unwrap())
    };
    assert_eq!(seen(&after), [6000, 13_000, -500, 6000, 3000]);
    assert_eq!(open["voided_total_minor"], 0);
    let too_much = json!({ "deposited_minor": 9_501 });
    assert_eq!(
        w.refused(&w.cashier, "POST", &hand_over, too_much).await,
        "POS_DEPOSIT_INVALID"
    );

    let handed = json!({ "deposited_minor": 9_500 });
    let deposited = w.ok(&w.cashier, "POST", &hand_over, handed).await;
    assert_eq!(deposited["status"], "DEPOSITED");
    assert_eq!(w.balance("EXPENSE").await, 0, "belum diperiksa");
    assert_eq!(
        w.refused(&w.cashier, "POST", &verify, json!({})).await,
        "PERMISSION_DENIED"
    );
    assert_eq!(
        w.refused(&w.shop, "POST", &verify, json!({})).await,
        "POS_SHIFT_SELF_VERIFY"
    );
    let outlets = w.ok(&treasurer, "GET", "/pos/outlets", Value::Null).await;
    assert_eq!(
        outlets.as_array().unwrap().len(),
        2,
        "bendahara melihat nama outlet"
    );
    let cash = w.balance("CASH").await;
    let checked = w.ok(&treasurer, "POST", &verify, json!({})).await;
    assert_eq!(checked["status"], "VERIFIED");
    assert_eq!(w.balance("EXPENSE").await, 500);
    assert_eq!(w.balance("CASH").await, cash - 500);
    assert_eq!(
        w.refused(&treasurer, "POST", &verify, json!({})).await,
        "STATUS_FINAL"
    );

    // A new shift can start, and the manager may close it for a cashier who went home.
    let next = w.ok(&w.cashier, "POST", "/pos/shifts", at(outlet)).await;
    let done = w
        .ok(
            &manager,
            "POST",
            &format!("/pos/shifts/{}/close", next["id"].as_str().unwrap()),
            json!({ "closing_cash_minor": 10_000, "deposited_minor": 10_000 }),
        )
        .await;
    assert_eq!(
        (&done["status"], &done["difference_minor"]),
        (&json!("DEPOSITED"), &json!(0))
    );
}

#[tokio::test]
async fn the_store_manager_keeps_the_catalogue_without_an_admin() {
    let Some(w) = world().await else { return };
    let id = |row: &Value| row["id"].as_str().unwrap().to_string();
    let outlet = w
        .ok(
            &w.shop,
            "POST",
            "/pos/outlets",
            json!({ "name": "Kantin", "kind": "KANTIN" }),
        )
        .await;
    let closed = w
        .ok(
            &w.shop,
            "PATCH",
            &format!("/pos/outlets/{}", id(&outlet)),
            json!({ "name": "Kantin Timur", "kind": "KANTIN", "status": "CLOSED" }),
        )
        .await;
    assert_eq!(
        (&closed["name"], &closed["status"]),
        (&json!("Kantin Timur"), &json!("CLOSED"))
    );

    let drinks = w
        .ok(
            &w.shop,
            "POST",
            "/pos/categories",
            json!({ "name": "Minuman" }),
        )
        .await;
    let body = json!({ "outlet_id": outlet["id"], "category_id": drinks["id"], "sku": "teh",
                       "name": "Teh", "price_minor": 3000, "cost_minor": 2000, "stock_qty": 7 });
    let tea = w.ok(&w.shop, "POST", "/pos/products", body.clone()).await;
    assert_eq!(
        (&tea["sku"], &tea["track_stock"], &tea["unit"]),
        (&json!("TEH"), &json!(true), &json!("PCS"))
    );
    assert_eq!(
        w.refused(&w.shop, "POST", "/pos/products", body).await,
        "DUPLICATE_VALUE"
    );

    // A new price leaves the stock and everything left out as it was.
    let one = format!("/pos/products/{}", id(&tea));
    let change = json!({ "outlet_id": outlet["id"], "category_id": drinks["id"], "sku": "TEH",
                         "name": "Teh manis", "price_minor": 3500, "stock_qty": 99 });
    let dearer = w.ok(&w.shop, "PATCH", &one, change.clone()).await;
    assert_eq!(
        (
            &dearer["price_minor"],
            &dearer["cost_minor"],
            &dearer["stock_qty"]
        ),
        (&json!(3500), &json!(2000), &json!(7))
    );
    let mut wrong = change.clone();
    wrong["price_minor"] = json!(-1);
    assert_eq!(
        w.refused(&w.shop, "PATCH", &one, wrong).await,
        "POS_COST_INVALID"
    );

    w.ok(
        &w.shop,
        "PATCH",
        &format!("/pos/outlets/{}", id(&outlet)),
        json!({ "name": "Kantin Timur", "kind": "KANTIN", "status": "OPEN" }),
    )
    .await;

    // A cashier reads the catalogue and opens a shift, nothing more.
    w.ok(&w.cashier, "GET", &one, Value::Null).await;
    w.ok(
        &w.cashier,
        "POST",
        "/pos/shifts",
        json!({ "outlet_id": outlet["id"], "opening_cash_minor": 50000 }),
    )
    .await;
    for (method, path, body) in [
        ("PATCH", one.clone(), change.clone()),
        ("POST", "/pos/categories".into(), json!({ "name": "Lain" })),
        (
            "DELETE",
            format!("/pos/categories/{}", id(&drinks)),
            Value::Null,
        ),
    ] {
        assert_eq!(
            w.refused(&w.cashier, method, &path, body).await,
            "PERMISSION_DENIED",
            "{method} {path}"
        );
    }

    // Another school's outlet and product stay out of reach.
    let Some(other) = world().await else { return };
    assert_eq!(
        other.refused(&other.shop, "PATCH", &one, change).await,
        "ROW_NOT_FOUND"
    );
    assert_eq!(
        other
            .refused(
                &other.cashier,
                "POST",
                "/pos/shifts",
                json!({ "outlet_id": outlet["id"] })
            )
            .await,
        "REFERENCE_NOT_FOUND"
    );

    // Removing a category keeps its products.
    w.ok(
        &w.shop,
        "DELETE",
        &format!("/pos/categories/{}", id(&drinks)),
        Value::Null,
    )
    .await;
    let kept = w.ok(&w.shop, "GET", &one, Value::Null).await;
    assert_eq!(kept["category_id"], Value::Null);
}

#[tokio::test]
async fn students_and_guardians_ask_for_letters() {
    let Some(w) = world().await else { return };
    let template = async |name: &str, more: &str| {
        w.seed(
            "m_letters.ltr_templates",
            "name, category, classification_code, body, signer_role, requestable, status",
            &format!("'{name}', 'KETERANGAN', '421', 'Isi rahasia', 'Kepala', {more}"),
        )
        .await
    };
    let active = template("Surat keterangan aktif", "TRUE, 'ACTIVE'").await;
    let internal = template("Surat tugas", "FALSE, 'ACTIVE'").await;
    let old = template("Surat lama", "TRUE, 'INACTIVE'").await;

    let (_, offered) = w
        .send(&w.citra, "GET", "/portal/letters/templates", Value::Null)
        .await;
    assert_eq!(offered["data"].as_array().unwrap().len(), 1, "{offered}");
    assert!(!offered.to_string().contains("rahasia"));
    let children = w
        .ok(&w.guardian, "GET", "/portal/letters/students", Value::Null)
        .await;
    let names: Vec<&str> = children
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|child| child["label"].as_str())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(names[0].contains("Andi") && names[1].contains("Citra"));

    let path = "/portal/letters/requests";
    let ask = |template: Uuid| json!({ "template_id": template, "purpose": " Beasiswa " });
    let mine = w
        .ok(&w.citra, "POST", path, {
            // Someone else's id in the body changes nothing for a student.
            let mut body = ask(active);
            body["student_id"] = json!(w.pupils[2]);
            body
        })
        .await;
    assert_eq!(mine["student_id"], json!(w.pupils[0]));
    assert_eq!(mine["requester_kind"], "SISWA");
    assert_eq!(mine["requester_name"], "Citra");
    assert_eq!(mine["purpose"], "Beasiswa");
    assert_eq!(mine["status"], "SUBMITTED");

    for id in [internal, old, Uuid::now_v7()] {
        assert_eq!(
            w.refused(&w.citra, "POST", path, ask(id)).await,
            "LETTER_NOT_REQUESTABLE"
        );
    }
    assert_eq!(
        w.refused(&w.guardian, "POST", path, ask(active)).await,
        "STUDENT_REQUIRED",
        "dua anak: harus memilih"
    );
    let for_child = |child: Uuid| {
        let mut body = ask(active);
        body["student_id"] = json!(child);
        body
    };
    assert_eq!(
        w.refused(&w.guardian, "POST", path, for_child(w.pupils[2]))
            .await,
        "STUDENT_REQUIRED",
        "anak orang lain"
    );
    let theirs = w
        .ok(&w.guardian, "POST", path, for_child(w.pupils[1]))
        .await;
    assert_eq!(theirs["requester_kind"], "WALI");
    let mut late = ask(active);
    late["needed_by"] = json!("2020-01-01");
    assert_eq!(
        w.refused(&w.citra, "POST", path, late).await,
        "DATE_IN_PAST"
    );
    assert_eq!(
        w.refused(
            &w.citra,
            "POST",
            path,
            json!({ "template_id": active, "purpose": " " })
        )
        .await,
        "VALUE_REQUIRED"
    );
    assert_eq!(
        w.refused(&w.teacher, "POST", path, ask(active)).await,
        "PERMISSION_DENIED"
    );

    // Each account sees its own requests; Budi asked for nothing.
    for (who, count) in [(&w.citra, 1), (&w.guardian, 2), (&w.budi, 0)] {
        let rows = w.ok(who, "GET", path, Value::Null).await;
        assert_eq!(rows.as_array().unwrap().len(), count, "{rows}");
    }

    let answer = format!("/letters/requests/{}/status", mine["id"].as_str().unwrap());
    let to = |status: &str, reply: &str| json!({ "status": status, "reply": reply });
    assert_eq!(
        w.refused(&w.citra, "POST", &answer, to("DONE", "")).await,
        "PERMISSION_DENIED"
    );
    assert_eq!(
        w.refused(&w.office, "POST", &answer, to("REJECTED", " "))
            .await,
        "REPLY_REQUIRED"
    );
    assert_eq!(
        w.refused(&w.office, "POST", &answer, to("SELESAI", ""))
            .await,
        "VALUE_UNKNOWN"
    );
    w.ok(&w.office, "POST", &answer, to("PROCESSING", "")).await;
    w.ok(&w.office, "POST", &answer, to("DONE", "Ambil di ruang TU."))
        .await;
    assert_eq!(
        w.refused(&w.office, "POST", &answer, to("REJECTED", "Terlambat"))
            .await,
        "STATUS_FINAL"
    );
    let seen = w.ok(&w.citra, "GET", path, Value::Null).await;
    assert_eq!(seen[0]["reply"], "Ambil di ruang TU.");
    let told: Vec<String> = tenant::scope(bypass(), async {
        sqlx::query_scalar(
            "SELECT body FROM core_notifications WHERE scope_id = $1 ORDER BY created_at",
        )
        .bind(w.scope)
        .fetch_all(&w.pool)
        .await
        .unwrap()
    })
    .await;
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[1].contains("selesai. Ambil di ruang TU."), "{told:?}");
}

#[tokio::test]
async fn a_student_takes_an_exam_from_start_to_grade() {
    let Some(w) = world().await else { return };
    let bank = w
        .seed("m_cbt.cbt_question_banks", "name, subject", "'Bank', 'IPA'")
        .await;
    let question = async |kind: &str, options: &str, key: &str| {
        w.seed(
            "m_cbt.cbt_questions",
            "bank_id, question_type, prompt, options, answer_key",
            &format!("'{bank}', '{kind}', 'Soal {kind}', '{options}', '{key}'"),
        )
        .await
    };
    let choice = question("SINGLE_CHOICE", r#"["Satu","Dua"]"#, r#"{"correct":"B"}"#).await;
    let essay = question("ESSAY", "[]", "{}").await;
    let session = async |title: &str, from: &str, to: &str, status: &str| {
        let exam = w
            .seed(
                "m_cbt.cbt_exams",
                "bank_id, title, starts_at, ends_at, duration_minutes, token",
                &format!(
                    "'{bank}', '{title}', NOW() + interval '{from}', NOW() + interval '{to}', 60, 'AB12'"
                ),
            )
            .await;
        w.seed(
            "m_cbt.cbt_exam_sessions",
            "exam_id, study_group_id, status",
            &format!("'{exam}', '{}', '{status}'", w.class),
        )
        .await
    };
    let now = session("Sekarang", "-10 minutes", "2 hours", "OPEN").await;
    let later = session("Nanti", "1 day", "2 days", "OPEN").await;
    session("Lewat", "-2 days", "-1 day", "OPEN").await;

    let states = async |who: &str| -> Vec<(String, String)> {
        w.ok(who, "GET", "/portal/cbt/exams", Value::Null)
            .await
            .as_array()
            .unwrap()
            .iter()
            .map(|exam| {
                (
                    exam["title"].as_str().unwrap().to_string(),
                    exam["state"].as_str().unwrap().to_string(),
                )
            })
            .collect()
    };
    let named = |title: &str, state: &str| (title.to_string(), state.to_string());
    assert_eq!(
        states(&w.citra).await,
        [
            named("Nanti", "UPCOMING"),
            named("Sekarang", "READY"),
            named("Lewat", "MISSED")
        ]
    );
    assert!(states(&w.budi).await.is_empty(), "bukan anggota rombel");

    let start = |id: Uuid| format!("/portal/cbt/sessions/{id}/attempts");
    let with = |token: &str| json!({ "token": token });
    assert_eq!(
        w.refused(&w.citra, "POST", &start(now), with("SALAH"))
            .await,
        "CBT_TOKEN_INVALID"
    );
    assert_eq!(
        w.refused(&w.citra, "POST", &start(later), with("AB12"))
            .await,
        "CBT_OUTSIDE_SCHEDULE"
    );
    let room = format!("/portal/cbt/sessions/{now}/room");
    assert_eq!(
        w.refused(&w.citra, "GET", &room, Value::Null).await,
        "CBT_ATTEMPT_NOT_FOUND"
    );
    w.ok(&w.citra, "POST", &start(now), with(" ab12 ")).await;
    let entered = w.ok(&w.citra, "GET", &room, Value::Null).await;
    let attempt = entered["attempt_id"].as_str().unwrap().to_string();
    assert_eq!(entered["answers"], json!({}));

    let questions = w
        .ok(
            &w.citra,
            "GET",
            &format!("/portal/cbt/sessions/{now}/questions"),
            Value::Null,
        )
        .await;
    assert_eq!(questions.as_array().unwrap().len(), 2);
    assert!(!questions.to_string().contains("correct"));

    // The picture of a question opens for this student only while the exam runs.
    let picture = w
        .seed(
            "core_private_files",
            "purpose, file_name, mime_type, size_bytes, sha256, storage_key",
            &format!("'ACADEMIC_ATTACHMENT', 'peta.png', 'image/png', 1, 'x', '{essay}'"),
        )
        .await;
    w.run(&format!(
        "UPDATE m_cbt.cbt_questions SET media_key = 'file:{picture}' WHERE id = '{essay}'"
    ))
    .await;
    let media = |id: Uuid| format!("/portal/cbt/sessions/{now}/questions/{id}/media");
    let link = w.ok(&w.citra, "POST", &media(essay), json!({})).await;
    assert_eq!(link["mime_type"], "image/png");
    assert_eq!(
        w.refused(&w.citra, "POST", &media(choice), json!({})).await,
        "FILE_NOT_FOUND"
    );
    assert_eq!(
        w.refused(&w.andi, "POST", &media(essay), json!({})).await,
        "CBT_ATTEMPT_NOT_FOUND"
    );

    let answers = format!("/portal/cbt/attempts/{attempt}/answers");
    let save =
        |id: Uuid, answer: Value| json!({ "answers": [{ "question_id": id, "answer": answer }] });
    w.ok(&w.citra, "PUT", &answers, save(choice, json!("A")))
        .await;
    w.ok(&w.citra, "PUT", &answers, save(choice, json!("B")))
        .await;
    w.ok(&w.citra, "PUT", &answers, save(essay, json!("Karena air.")))
        .await;
    let resumed = w.ok(&w.citra, "GET", &room, Value::Null).await;
    assert_eq!(resumed["answers"][choice.to_string()], "B");
    assert_eq!(
        w.refused(&w.andi, "PUT", &answers, save(choice, json!("A")))
            .await,
        "CBT_ATTEMPT_NOT_FOUND",
        "ujian teman"
    );
    assert_eq!(
        w.refused(&w.citra, "PUT", &answers, save(Uuid::now_v7(), json!("A")))
            .await,
        "CBT_QUESTION_UNKNOWN"
    );
    assert_eq!(
        w.refused(
            &w.citra,
            "PUT",
            &answers,
            save(essay, json!("x".repeat(50_000)))
        )
        .await,
        "CBT_ANSWER_TOO_LONG"
    );

    // A teacher cannot mark a paper that is still being written.
    let grade = format!("/cbt/attempts/{attempt}/grade");
    let points = |score: Value| json!({ "scores": [{ "question_id": essay, "score": score }] });
    assert_eq!(
        w.refused(&w.teacher, "POST", &grade, points(json!(80)))
            .await,
        "CBT_ATTEMPT_NOT_SUBMITTED"
    );
    w.ok(
        &w.citra,
        "POST",
        &format!("/portal/cbt/attempts/{attempt}/anti-cheat"),
        json!({ "event_type": "PINDAH_TAB", "detail": "Soal 1" }),
    )
    .await;
    let handed = w
        .ok(
            &w.citra,
            "POST",
            &format!("/portal/cbt/attempts/{attempt}/submit"),
            json!({ "answers": [] }),
        )
        .await;
    assert_eq!(
        handed["status"], "SUBMITTED",
        "esai menunggu guru: {handed}"
    );
    assert_eq!(
        w.refused(&w.citra, "PUT", &answers, save(choice, json!("A")))
            .await,
        "CBT_ATTEMPT_NOT_OPEN"
    );
    let sheet = format!("/cbt/attempts/{attempt}/answers");
    assert_eq!(
        w.refused(&w.citra, "GET", &sheet, Value::Null).await,
        "PERMISSION_DENIED",
        "kunci jawaban hanya untuk guru"
    );
    let events = format!("/cbt/anti-cheat-events?attempt_id={attempt}");
    let noted = w.ok(&w.teacher, "GET", &events, Value::Null).await;
    assert_eq!(noted[0]["event_type"], "PINDAH_TAB", "{noted}");
    assert_eq!(
        w.refused(&w.citra, "GET", &events, Value::Null).await,
        "PERMISSION_DENIED"
    );
    let paper = w.ok(&w.teacher, "GET", &sheet, Value::Null).await;
    assert_eq!(paper["items"].as_array().unwrap().len(), 2);
    for bad in [json!(101), json!(-1)] {
        assert_eq!(
            w.refused(&w.teacher, "POST", &grade, points(bad)).await,
            "CBT_POINTS_INVALID"
        );
    }
    let marked = w.ok(&w.teacher, "POST", &grade, points(json!(80))).await;
    assert_eq!(marked["status"], "GRADED");
    assert_eq!(marked["score"], 90.0);
    let changed = w.ok(&w.teacher, "POST", &grade, points(json!(60))).await;
    assert_eq!(changed["score"], 80.0, "poin boleh diperbaiki");

    // Andi's laptop dies: what was saved counts once his minutes are over.
    w.ok(&w.andi, "POST", &start(now), with("AB12")).await;
    let room = w.ok(&w.andi, "GET", &room, Value::Null).await;
    let attempt = room["attempt_id"].as_str().unwrap().to_string();
    let answers = format!("/portal/cbt/attempts/{attempt}/answers");
    w.ok(&w.andi, "PUT", &answers, save(choice, json!("B")))
        .await;
    w.run(&format!(
        "UPDATE m_cbt.cbt_student_attempts SET started_at = NOW() - interval '61 minutes'
         WHERE id = '{attempt}'"
    ))
    .await;
    // A refused save lets go of the attempt at once; grading passes over a locked one.
    for _ in 0..20 {
        assert_eq!(
            w.refused(&w.andi, "PUT", &answers, save(choice, json!("A")))
                .await,
            "CBT_TIME_UP"
        );
        w.run(&format!(
            "SELECT 1 FROM m_cbt.cbt_student_attempts WHERE id = '{attempt}' FOR UPDATE NOWAIT"
        ))
        .await;
    }
    assert_eq!(
        states(&w.andi).await[1],
        named("Sekarang", "GRADED"),
        "esai kosong tidak perlu dinilai"
    );
    let score: f64 = w
        .scalar(&format!(
            "SELECT score::float8 FROM m_cbt.cbt_student_attempts WHERE id = '{attempt}'"
        ))
        .await;
    assert_eq!(score, 50.0);
}

/// Closing the session hands in every paper that is still open.
#[tokio::test]
async fn closing_a_session_collects_the_papers() {
    let Some(w) = world().await else { return };
    let bank = w
        .seed("m_cbt.cbt_question_banks", "name, subject", "'Bank', 'IPA'")
        .await;
    w.seed(
        "m_cbt.cbt_questions",
        "bank_id, question_type, prompt, options, answer_key",
        &format!(r#"'{bank}', 'SHORT_ANSWER', 'Ibu kota?', '[]', '{{"correct":"Jakarta"}}'"#),
    )
    .await;
    let exam = w
        .seed(
            "m_cbt.cbt_exams",
            "bank_id, title, starts_at, ends_at, duration_minutes, token",
            &format!("'{bank}', 'Kuis', NOW(), NOW() + interval '1 hour', 60, 'AB12'"),
        )
        .await;
    let session = w
        .seed(
            "m_cbt.cbt_exam_sessions",
            "exam_id, study_group_id, status",
            &format!("'{exam}', '{}', 'OPEN'", w.class),
        )
        .await;
    w.ok(
        &w.citra,
        "POST",
        &format!("/portal/cbt/sessions/{session}/attempts"),
        json!({ "token": "AB12" }),
    )
    .await;
    w.ok(
        &w.teacher,
        "POST",
        &format!("/cbt/sessions/{session}/status"),
        json!({ "status": "CLOSED" }),
    )
    .await;
    let left: String = w
        .scalar(&format!(
            "SELECT status FROM m_cbt.cbt_student_attempts WHERE session_id = '{session}'"
        ))
        .await;
    assert_eq!(left, "GRADED");
}

#[tokio::test]
async fn an_unknown_choice_in_a_counseling_program_names_the_field() {
    let Some(w) = world().await else { return };
    let (status, reply) = w
        .send(
            &w.counselor,
            "POST",
            "/counseling/programs",
            json!({ "name": "Karier", "kind": "TAHUNAN", "component": "TIDAK_ADA",
                    "field": "KARIR", "objective": "Siswa mengenal pilihan karier" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{reply}");
    assert!(reply.to_string().contains("component"), "{reply}");
}
