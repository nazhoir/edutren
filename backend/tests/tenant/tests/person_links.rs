//! T-222 tahap expand: tautan kernel `person_id` pada tabel modul yang dulu
//! membaca `mod_students`, dan tiga FK yang menjadi referensi lunak. Uji memakai
//! database sungguhan; dilewati bila `DATABASE_URL` tidak tersedia.

use postren_core::db::create_pg_pool;
use postren_core::tenant::{self, TenantContext};
use sqlx::PgPool;
use uuid::Uuid;

fn bypass() -> TenantContext {
    TenantContext {
        bypass: true,
        ..TenantContext::default()
    }
}

async fn setup() -> Option<PgPool> {
    let _ = dotenvy::from_filename("../../.env");
    let Ok(url) = std::env::var("DATABASE_URL") else {
        eprintln!("uji tautan orang dilewati: DATABASE_URL tidak di-set");
        return None;
    };
    let pool = create_pg_pool(&url, 10)
        .await
        .expect("koneksi database uji");
    sqlx::migrate!("../../migrations")
        .run(&pool)
        .await
        .expect("migrasi database uji");
    Some(pool)
}

/// NIK 16 digit unik per pemanggilan.
fn nik() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!("8{:015}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

#[tokio::test]
async fn penempatan_pkl_mengisi_person_id_dari_siswa() {
    let Some(pool) = setup().await else {
        return;
    };
    let scope = Uuid::now_v7();
    let (partner_id, student_id, person_id, placement_person) = tenant::scope(bypass(), async {
        sqlx::query(
            "INSERT INTO core_institutions (id, governance_mode, category, code, name)
             VALUES ($1, 'STANDALONE', 'FORMAL', $2, 'Lembaga Tautan')",
        )
        .bind(scope)
        .bind(format!("TAUT-{}", &scope.simple().to_string()[16..]))
        .execute(&pool)
        .await
        .unwrap();
        let partner_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO ind_partners_dudi (id, scope_type, scope_id, name)
             VALUES ($1, 'INSTITUTION', $2, 'Mitra Uji')",
        )
        .bind(partner_id)
        .bind(scope)
        .execute(&pool)
        .await
        .unwrap();
        let student_id = Uuid::now_v7();
        // Trigger kernel WP-5.1 mengisi `person_id` dan peran siswa.
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa PKL', '2009-04-05')",
        )
        .bind(student_id)
        .bind(scope)
        .bind(nik())
        .execute(&pool)
        .await
        .unwrap();
        let person_id: Uuid =
            sqlx::query_scalar("SELECT person_id FROM mod_students WHERE id = $1")
                .bind(student_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        // Penulisan gaya jalur generik `/rows`: hanya `student_id`.
        sqlx::query(
            "INSERT INTO ind_pkl_placements
                 (id, scope_type, scope_id, partner_id, student_id, starts_on, ends_on, mentor_name)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, '2026-07-01', '2026-12-31', 'Pembimbing')",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(partner_id)
        .bind(student_id)
        .execute(&pool)
        .await
        .unwrap();
        let placement_person: Option<Uuid> = sqlx::query_scalar(
            "SELECT person_id FROM ind_pkl_placements WHERE student_id = $1 AND starts_on = '2026-07-01'",
        )
        .bind(student_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        (partner_id, student_id, person_id, placement_person)
    })
    .await;
    assert_eq!(
        placement_person,
        Some(person_id),
        "trigger mengisi person_id dari siswa"
    );

    // Ganti siswa: tautan ikut berubah, bukan menyimpan orang lama.
    let other_person = tenant::scope(bypass(), async {
        let other_id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO mod_students (id, scope_type, scope_id, nik, full_name, birth_date)
             VALUES ($1, 'INSTITUTION', $2, $3, 'Siswa Lain', '2009-06-07')",
        )
        .bind(other_id)
        .bind(scope)
        .bind(nik())
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("UPDATE ind_pkl_placements SET student_id = $1 WHERE student_id = $2")
            .bind(other_id)
            .bind(student_id)
            .execute(&pool)
            .await
            .unwrap();
        let filled: Option<Uuid> =
            sqlx::query_scalar("SELECT person_id FROM ind_pkl_placements WHERE student_id = $1")
                .bind(other_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        let expected: Uuid = sqlx::query_scalar("SELECT person_id FROM mod_students WHERE id = $1")
            .bind(other_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(filled, Some(expected), "person_id mengikuti siswa baru");
        expected
    })
    .await;
    assert_ne!(other_person, person_id);
    let _ = partner_id;
}

#[tokio::test]
async fn referensi_lintas_modul_menjadi_lunak() {
    let Some(pool) = setup().await else {
        return;
    };
    // Tiga constraint hasil pemindaian FK sudah dilepas migrasi `000060`.
    let remaining: Vec<String> = sqlx::query_scalar(
        "SELECT conname FROM pg_constraint
         WHERE conname IN ('mod_letters_sign_document_id_fkey',
                           'mod_pos_sale_items_item_id_fkey',
                           'lppm_campus_activities_evidence_standard_id_fkey')",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(remaining.is_empty(), "FK lunak masih ada: {remaining:?}");

    // Baris dengan rujukan yang tidak ada tetap dapat ditulis (referensi lunak).
    let scope = Uuid::now_v7();
    let dangling = Uuid::now_v7();
    tenant::scope(
        bypass(),
        sqlx::query(
            "INSERT INTO lppm_campus_activities
                 (id, scope_type, scope_id, title, activity_date, evidence_standard_id)
             VALUES ($1, 'INSTITUTION', $2, 'Kegiatan Uji', '2026-05-06', $3)",
        )
        .bind(Uuid::now_v7())
        .bind(scope)
        .bind(dangling)
        .execute(&pool),
    )
    .await
    .expect("rujukan lunak tidak diperiksa FK");
}

/// T-222(a): setiap tabel yang menyimpan `student_id`/`<peran>_employee_id` dan
/// sudah punya `person_id` wajib memasang trigger pengisi tautan; tidak boleh
/// ada baris yang siswa/pegawainya sudah punya profil tetapi tautannya kosong.
#[tokio::test]
async fn tautan_person_terpasang_di_semua_tabel_siswa_dan_pegawai() {
    let Some(pool) = setup().await else {
        return;
    };
    let student_tables: Vec<String> = sqlx::query_scalar(
        "SELECT c.table_name
         FROM information_schema.columns c
         JOIN information_schema.columns p
           ON p.table_schema = c.table_schema AND p.table_name = c.table_name
          AND p.column_name = 'person_id'
         WHERE c.table_schema = ANY(current_schemas(false)) AND c.column_name = 'student_id'
           AND NOT EXISTS (
               SELECT 1 FROM pg_trigger tg
               JOIN pg_class cl ON cl.oid = tg.tgrelid
               JOIN pg_proc pr ON pr.oid = tg.tgfoid
               WHERE cl.relname = c.table_name
                 AND pr.proname = 'postren_fill_person_from_student')
         ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        student_tables.is_empty(),
        "tabel siswa tanpa trigger tautan: {student_tables:?}"
    );

    let employee_tables: Vec<String> = sqlx::query_scalar(
        "SELECT c.table_name
         FROM information_schema.columns c
         JOIN information_schema.columns p
           ON p.table_schema = c.table_schema AND p.table_name = c.table_name
          AND p.column_name = 'person_id'
         WHERE c.table_schema = ANY(current_schemas(false)) AND c.column_name LIKE '%employee_id'
           -- Tabel campuran (siswa + pegawai) mengikuti siswa; `mod_students`
           -- sendiri sudah memakai `person_id` sebagai identitas siswanya.
           AND c.table_name <> 'mod_students'
           AND NOT EXISTS (
               SELECT 1 FROM information_schema.columns s
               WHERE s.table_schema = c.table_schema AND s.table_name = c.table_name
                 AND s.column_name = 'student_id')
           AND NOT EXISTS (
               SELECT 1 FROM pg_trigger tg
               JOIN pg_class cl ON cl.oid = tg.tgrelid
               JOIN pg_proc pr ON pr.oid = tg.tgfoid
               WHERE cl.relname = c.table_name
                 AND pr.proname = 'postren_fill_person_from_employee')
         ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        employee_tables.is_empty(),
        "tabel pegawai tanpa trigger tautan: {employee_tables:?}"
    );

    let linked: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns
         WHERE table_schema = ANY(current_schemas(false)) AND column_name = 'person_id'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(linked >= 40, "kolom person_id baru {linked}");

    // Tidak ada tautan kosong untuk siswa yang profilnya sudah ada.
    let student_tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name FROM information_schema.columns
         WHERE table_schema = ANY(current_schemas(false)) AND column_name = 'person_id'
           AND table_name IN (SELECT table_name FROM information_schema.columns
                              WHERE table_schema = ANY(current_schemas(false)) AND column_name = 'student_id')
         ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for table in student_tables {
        let orphans: i64 = tenant::scope(
            bypass(),
            sqlx::query_scalar(&format!(
                "SELECT count(*) FROM {table} x
                 JOIN mod_students s ON s.id = x.student_id
                 WHERE s.person_id IS NOT NULL AND x.person_id IS NULL"
            ))
            .fetch_one(&pool),
        )
        .await
        .unwrap();
        assert_eq!(orphans, 0, "tautan person_id kosong di {table}");
    }
}
