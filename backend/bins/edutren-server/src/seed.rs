//! Idempotent database seeder (`APP_MODE=seed` or `edutren-server seed`).
//! Fills realistic sample data for every institution category (Formal, Pesantren,
//! Diniyah PDF/SPM/MDT with the Hijri calendar, Higher Education, and Courses/LKP)
//! along with all 64 active modules, login accounts (dev password: `edutren123`),
//! numbering formats, multi-level approval policies, students, employees, academics,
//! shop/POS, and course programs.

use edutren_shared::ALL_MODULES;
use sqlx::PgPool;
use uuid::Uuid;

fn u(n: u128) -> Uuid {
    Uuid::from_u128(0x0194_0000_0000_7000_8000_0000_0000_0000 + n)
}

type InstitutionSeed<'a> = (
    Uuid,
    &'a str,
    &'a str,
    &'a str,
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    Option<Uuid>,
    &'a str,
    &'a str,
);

type AccountSeed<'a> = (
    u128,
    u128,
    &'a str,
    &'a str,
    &'a str,
    &'a str,
    &'a str,
    bool,
    &'a str,
    Option<Uuid>,
);

pub async fn run(pool: &PgPool) -> anyhow::Result<()> {
    tracing::info!("Seeding Edutren dummy data (idempotent)...");

    let fdn_id = u(1);
    let sma_id = u(11);
    let smp_id = u(12);
    let ponpes_id = u(13);
    let pdf_id = u(14);
    let spm_id = u(15);
    let madin_id = u(16);
    let stai_id = u(17);
    let lkp_id = u(18);

    // 1. Foundation
    sqlx::query(
        "INSERT INTO core_foundations (id, code, name, legal_deed_no, address)
         VALUES ($1, 'YPAH', 'Yayasan Pendidikan Al-Hikmah', 'AHU-0012345.AH.01.04.Tahun 2015',
                 'Jl. Pesantren No. 1, Cibiru, Bandung')
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(fdn_id)
    .execute(pool)
    .await?;

    // 2. 8 Institutions (Formal, Pesantren, Diniyah PDF/SPM/MDT + Hijriah, Higher Ed, LKP)
    let institutions: Vec<InstitutionSeed> = vec![
        (
            sma_id,
            "SMAAH",
            "SMA",
            "SMA Al-Hikmah",
            "FORMAL",
            Some("20212345"),
            None,
            None,
            None,
            None,
            None,
            "MASEHI",
            "MANAGED",
        ),
        (
            smp_id,
            "SMPAH",
            "SMP",
            "SMP Al-Hikmah",
            "FORMAL",
            Some("20212346"),
            None,
            None,
            None,
            None,
            None,
            "MASEHI",
            "MANAGED",
        ),
        (
            ponpes_id,
            "PPAH",
            "Pondok",
            "Pondok Pesantren Al-Hikmah",
            "PESANTREN",
            None,
            None,
            Some("510032730011"),
            None,
            None,
            None,
            "HIJRI",
            "MANAGED",
        ),
        (
            pdf_id,
            "PDFAH",
            "PDF",
            "Pendidikan Diniyah Formal Al-Hikmah",
            "DINIYAH",
            None,
            Some("510032730013"),
            None,
            None,
            Some("PDF"),
            Some(ponpes_id),
            "HIJRI",
            "MANAGED",
        ),
        (
            spm_id,
            "SPMAH",
            "SPM",
            "Satuan Pendidikan Mu'adalah Al-Hikmah",
            "DINIYAH",
            None,
            Some("510032730014"),
            None,
            None,
            Some("SPM"),
            Some(ponpes_id),
            "HIJRI",
            "MANAGED",
        ),
        (
            madin_id,
            "MDTAH",
            "MDT",
            "Madrasah Diniyah Takmiliyah Al-Hikmah",
            "DINIYAH",
            None,
            None,
            None,
            Some("510032730012"),
            Some("MDT"),
            None,
            "HIJRI",
            "MANAGED",
        ),
        (
            stai_id,
            "STAIAH",
            "STAI",
            "STAI Al-Hikmah",
            "HIGHER_ED",
            Some("213045"),
            None,
            None,
            None,
            None,
            None,
            "MASEHI",
            "MANAGED",
        ),
        (
            lkp_id,
            "LKPAH",
            "LKP",
            "LKP Al-Hikmah Komputer",
            "NON_FORMAL",
            Some("K9988776"),
            None,
            None,
            None,
            None,
            None,
            "MASEHI",
            "MANAGED",
        ),
    ];

    for (
        id,
        code,
        short_name,
        name,
        cat,
        npsn,
        nsm,
        nspp,
        nsmd,
        diniyah_type,
        parent_id,
        cal,
        gov,
    ) in &institutions
    {
        sqlx::query(
            "INSERT INTO core_institutions
                (id, foundation_id, governance_mode, category, code, short_name, name,
                 npsn, nsm, nspp, nsmd, diniyah_type, parent_institution_id, calendar)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id)
        .bind(fdn_id)
        .bind(gov)
        .bind(cat)
        .bind(code)
        .bind(short_name)
        .bind(name)
        .bind(npsn)
        .bind(nsm)
        .bind(nspp)
        .bind(nsmd)
        .bind(diniyah_type)
        .bind(parent_id)
        .bind(cal)
        .execute(pool)
        .await?;
    }

    // 3. Enable all 64 modules on every seeded institution + foundation
    for scope_id in [
        fdn_id, sma_id, smp_id, ponpes_id, pdf_id, spm_id, madin_id, stai_id, lkp_id,
    ] {
        let scope_type = if scope_id == fdn_id {
            "FOUNDATION"
        } else {
            "INSTITUTION"
        };
        for module in ALL_MODULES {
            sqlx::query(
                "INSERT INTO core_workspace_modules (id, scope_type, scope_id, module_code, is_enabled)
                 VALUES ($1, $2, $3, $4, TRUE)
                 ON CONFLICT (scope_type, scope_id, module_code) DO UPDATE SET is_enabled = TRUE",
            )
            .bind(Uuid::now_v7())
            .bind(scope_type)
            .bind(scope_id)
            .bind(module.as_str())
            .execute(pool)
            .await?;
        }
    }

    // 4. Persons (with NIY) & Users (dev password: `edutren123`)
    let pw_hash = edutren_identity::auth::hash_password("edutren123")
        .map_err(|e| anyhow::anyhow!("hash password failed: {e}"))?;

    let accounts: Vec<AccountSeed> = vec![
        (
            101,
            201,
            "3273010101850001",
            "YPAH-2026-00001",
            "H. Abdul Malik, M.M.",
            "foundation@alhikmah.sch.id",
            "L",
            true,
            "FOUNDATION_ADMIN",
            None,
        ),
        (
            102,
            202,
            "3273014102880002",
            "YPAH-2026-00002",
            "Siti Rahmawati, S.Pd.",
            "admin@alhikmah.sch.id",
            "P",
            true,
            "INSTITUTION_ADMIN",
            Some(sma_id),
        ),
        (
            103,
            203,
            "3273010505800003",
            "YPAH-2026-00003",
            "Drs. H. Ahmad Hidayat",
            "principal@alhikmah.sch.id",
            "L",
            false,
            "PRINCIPAL",
            Some(sma_id),
        ),
        (
            104,
            204,
            "3273011003900004",
            "YPAH-2026-00004",
            "Ahmad Fauzi, S.Pd.",
            "teacher@alhikmah.sch.id",
            "L",
            false,
            "TEACHER",
            Some(sma_id),
        ),
        (
            105,
            205,
            "3273015204920005",
            "YPAH-2026-00005",
            "Nur Hidayah, S.A.P.",
            "staff@alhikmah.sch.id",
            "P",
            false,
            "STAFF",
            Some(sma_id),
        ),
        (
            106,
            206,
            "3273014807910006",
            "YPAH-2026-00006",
            "Rina Kartika, S.E.",
            "finance@alhikmah.sch.id",
            "P",
            false,
            "FINANCE",
            Some(sma_id),
        ),
        (
            107,
            207,
            "3273016009950007",
            "YPAH-2026-00007",
            "Yuni Safitri",
            "cashier@alhikmah.sch.id",
            "P",
            false,
            "CASHIER",
            Some(sma_id),
        ),
        (
            108,
            208,
            "3273011508090008",
            "YPAH-2026-00008",
            "Rizky Ramadhan",
            "student@alhikmah.sch.id",
            "L",
            false,
            "STUDENT",
            Some(sma_id),
        ),
        (
            109,
            209,
            "3273012002780009",
            "YPAH-2026-00009",
            "Hendra Wijaya",
            "guardian@alhikmah.sch.id",
            "L",
            false,
            "GUARDIAN",
            Some(sma_id),
        ),
    ];

    for (pid, uid, nik, niy, name, email, gender, is_super, role, unit_opt) in &accounts {
        sqlx::query(
            "INSERT INTO core_persons
                (id, owner_foundation_id, owner_institution_id, nik, foundation_number,
                 full_name, birth_place, birth_date, gender)
             VALUES ($1, $2, $3, $4, $5, $6, 'Bandung', '1990-01-15', $7)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(u(*pid))
        .bind(fdn_id)
        .bind(unit_opt)
        .bind(nik)
        .bind(niy)
        .bind(name)
        .bind(gender)
        .execute(pool)
        .await?;

        sqlx::query(
            "INSERT INTO core_users
                (id, email, full_name, password_hash, person_id, nik, is_active, is_superadmin)
             VALUES ($1, $2, $3, $4, $5, $6, TRUE, $7)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(u(*uid))
        .bind(email)
        .bind(name)
        .bind(&pw_hash)
        .bind(u(*pid))
        .bind(nik)
        .bind(is_super)
        .execute(pool)
        .await?;

        let (scope_type, f_id, i_id) = match *role {
            "FOUNDATION_ADMIN" => ("FOUNDATION", Some(fdn_id), None),
            "STUDENT" => ("STUDENT", Some(fdn_id), *unit_opt),
            "GUARDIAN" => ("GUARDIAN", Some(fdn_id), *unit_opt),
            _ => ("INSTITUTION", Some(fdn_id), *unit_opt),
        };
        sqlx::query(
            "INSERT INTO core_context_memberships
                (id, user_id, scope_type, foundation_id, institution_id, role_code, is_active, is_primary, position_label)
             VALUES ($1, $2, $3, $4, $5, $6, TRUE, TRUE, $7)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(u(*uid + 100))
        .bind(u(*uid))
        .bind(scope_type)
        .bind(f_id)
        .bind(i_id)
        .bind(role)
        .bind(format!("{role} Al-Hikmah"))
        .execute(pool)
        .await?;
    }

    // Extra teacher assignment across Pondok, PDF, and SPM
    for (idx, inst_id) in [ponpes_id, pdf_id, spm_id, madin_id, stai_id, lkp_id]
        .iter()
        .enumerate()
    {
        sqlx::query(
            "INSERT INTO core_context_memberships
                (id, user_id, scope_type, foundation_id, institution_id, role_code, is_active, is_primary, position_label)
             VALUES ($1, $2, 'INSTITUTION', $3, $4, 'TEACHER', TRUE, FALSE, 'Pengajar Lintas Lembaga')
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(u(350 + idx as u128))
        .bind(u(204))
        .bind(fdn_id)
        .bind(inst_id)
        .execute(pool)
        .await?;
    }

    // 5. Number Formats
    sqlx::query(
        "INSERT INTO core_number_formats (id, scope_type, scope_id, subject, pattern, reset_period, padding, next_value, description)
         VALUES ($1, 'FOUNDATION', $2, 'FOUNDATION_PERSON', 'YPAH-{TAHUN_MASUK}-{SEQ:5}', 'YEARLY', 5, 10, 'Nomor Induk Yayasan (NIY)')
         ON CONFLICT (scope_id, subject, (COALESCE(kind, ''))) DO NOTHING",
    )
    .bind(u(401))
    .bind(fdn_id)
    .execute(pool)
    .await?;

    for (idx, (inst_id, code, _, _, cat, ..)) in institutions.iter().enumerate() {
        let stu_pat = match *cat {
            "HIGHER_ED" => "{YY}{KODE_PRODI}{SEQ:4}",
            "PESANTREN" | "DINIYAH" => "{TAHUN_HIJRIAH}.{SEQ:4}",
            "NON_FORMAL" => "LKP-{TAHUN}-{SEQ:4}",
            _ => "{TAHUN_MASUK}{SEQ:4}",
        };
        sqlx::query(
            "INSERT INTO core_number_formats (id, scope_type, scope_id, subject, pattern, reset_period, padding, next_value, description)
             VALUES ($1, 'INSTITUTION', $2, 'STUDENT', $3, 'YEARLY', 4, 10, $4)
             ON CONFLICT (scope_id, subject, (COALESCE(kind, ''))) DO NOTHING",
        )
        .bind(u(410 + idx as u128))
        .bind(inst_id)
        .bind(stu_pat)
        .bind(format!("Nomor induk peserta didik {code}"))
        .execute(pool)
        .await?;
    }

    // 6. Approval Policy (2 steps for the students/mod_students screen)
    sqlx::query(
        "INSERT INTO m_approvals.mod_approval_policies (id, scope_type, scope_id, feature_key, actions, approver_roles, is_active)
         VALUES ($1, 'INSTITUTION', $2, 'students/mod_students', ARRAY['create','edit','delete'], ARRAY['PRINCIPAL','FOUNDATION_ADMIN'], TRUE)
         ON CONFLICT (scope_id, feature_key) DO NOTHING",
    )
    .bind(u(501))
    .bind(sma_id)
    .execute(pool)
    .await?;

    // 7. Employees & Students across SMA
    // The person behind each staff account, so leave, attendance, and payslips work for them.
    for (eid, nik, name, birth_date, education, position) in [
        (
            601,
            "3273011003900004",
            "Ahmad Fauzi, S.Pd.",
            "1990-03-10",
            "S1 Pendidikan Matematika",
            "Guru Matematika",
        ),
        (
            602,
            "3273014102880002",
            "Siti Rahmawati, S.Pd.",
            "1988-02-01",
            "S1 Administrasi Pendidikan",
            "Admin Sekolah",
        ),
        (
            603,
            "3273010505800003",
            "Drs. H. Ahmad Hidayat",
            "1980-05-05",
            "S1 Pendidikan Agama Islam",
            "Kepala Sekolah",
        ),
        (
            604,
            "3273015204920005",
            "Nur Hidayah, S.A.P.",
            "1992-04-12",
            "S1 Administrasi Publik",
            "Staf Tata Usaha",
        ),
        (
            605,
            "3273014807910006",
            "Rina Kartika, S.E.",
            "1991-07-08",
            "S1 Akuntansi",
            "Bendahara",
        ),
        (
            606,
            "3273016009950007",
            "Yuni Safitri",
            "1995-09-20",
            "D3 Manajemen Ritel",
            "Kasir",
        ),
    ] {
        sqlx::query(
            "INSERT INTO m_employees.mod_employees (id, scope_type, scope_id, nik, full_name, birth_date, education, position, status)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5::date, $6, $7, 'ACTIVE')
             ON CONFLICT (scope_id, nik) DO NOTHING",
        )
        .bind(u(eid))
        .bind(sma_id)
        .bind(nik)
        .bind(name)
        .bind(birth_date)
        .bind(education)
        .bind(position)
        .execute(pool)
        .await?;
    }

    let sample_students = vec![
        (
            701,
            "3273011508090008",
            "Rizky Ramadhan",
            "2009-08-15",
            "X-1",
        ),
        (702, "3273015009090012", "Nadia Putri", "2009-09-10", "X-1"),
        (703, "3273011110090013", "Fajar Wijaya", "2009-10-11", "X-2"),
        (
            704,
            "3273014511090014",
            "Aisyah Azzahra",
            "2009-11-05",
            "X-2",
        ),
        (
            705,
            "3273012212080015",
            "Bagas Pratama",
            "2008-12-22",
            "XI-1",
        ),
    ];
    for (sid, nik, name, bdate, grade) in sample_students {
        sqlx::query(
            "INSERT INTO m_students.mod_students (id, scope_type, scope_id, nik, full_name, birth_date, grade, status)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5::date, $6, 'ACTIVE')
             ON CONFLICT (scope_id, nik) DO NOTHING",
        )
        .bind(u(sid))
        .bind(sma_id)
        .bind(nik)
        .bind(name)
        .bind(bdate)
        .bind(grade)
        .execute(pool)
        .await?;
    }

    // The guardian account is the father of the student account, with a bill to look at.
    sqlx::query(
        "INSERT INTO core_guardianships (guardian_person_id, student_person_id)
         VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(u(109))
    .bind(u(108))
    .execute(pool)
    .await?;
    let invoice = sqlx::query(
        "INSERT INTO m_invoicing.mod_invoices
            (id, scope_type, scope_id, invoice_number, student_id, total_minor, title)
         SELECT $1, 'INSTITUTION', $2, 'CONTOH-001', s.id, 25000000, 'SPP bulan ini'
         FROM m_students.mod_students s WHERE s.id = $3
         ON CONFLICT DO NOTHING",
    )
    .bind(u(751))
    .bind(sma_id)
    .bind(u(701))
    .execute(pool)
    .await?;
    if invoice.rows_affected() == 1 {
        sqlx::query(
            "INSERT INTO m_invoicing.mod_invoice_ledgers (id, invoice_id, label, amount_minor)
             VALUES ($1, $2, 'SPP', 25000000) ON CONFLICT DO NOTHING",
        )
        .bind(u(752))
        .bind(u(751))
        .execute(pool)
        .await?;
    }

    // 8. Academic Year, Period, Subjects, Rooms, and 10 Report Periods (SMA)
    let ay_id = u(801);
    let period_id = u(802);
    sqlx::query(
        "INSERT INTO m_academic.edu_academic_years (id, scope_type, scope_id, name, starts_on, ends_on, status)
         VALUES ($1, 'INSTITUTION', $2, '2026/2027', '2026-07-13', '2027-06-20', 'ACTIVE')
         ON CONFLICT (scope_id, name) DO NOTHING",
    )
    .bind(ay_id)
    .bind(sma_id)
    .execute(pool)
    .await?;

    sqlx::query(
        "INSERT INTO m_academic.edu_academic_periods (id, scope_type, scope_id, name, starts_on, ends_on, is_active, academic_year_id, semester)
         VALUES ($1, 'INSTITUTION', $2, '2026/2027 Ganjil', '2026-07-13', '2026-12-19', TRUE, $3, 'GANJIL')
         ON CONFLICT (scope_id, name) DO NOTHING",
    )
    .bind(period_id)
    .bind(sma_id)
    .bind(ay_id)
    .execute(pool)
    .await?;

    let report_types = vec![
        (
            "HARIAN",
            "Rapor Harian",
            "GANJIL",
            "2026-07-20",
            "2026-12-18",
            "ACTIVE",
        ),
        (
            "MINGGUAN",
            "Rapor Mingguan",
            "GANJIL",
            "2026-07-20",
            "2026-12-18",
            "ACTIVE",
        ),
        (
            "BULANAN",
            "Rapor Bulanan",
            "GANJIL",
            "2026-11-01",
            "2026-11-30",
            "COMPLETED",
        ),
        (
            "PTS",
            "Rapor PTS",
            "GANJIL",
            "2026-09-21",
            "2026-10-05",
            "COMPLETED",
        ),
        (
            "PAS",
            "Rapor PAS",
            "GANJIL",
            "2026-12-01",
            "2026-12-18",
            "ACTIVE",
        ),
        (
            "PAT",
            "Rapor PAT",
            "GENAP",
            "2027-06-01",
            "2027-06-18",
            "DRAFT",
        ),
        (
            "SEMESTER_GANJIL",
            "Rapor Semester Ganjil",
            "GANJIL",
            "2026-12-07",
            "2026-12-19",
            "ACTIVE",
        ),
        (
            "SEMESTER_GENAP",
            "Rapor Semester Genap",
            "GENAP",
            "2027-06-07",
            "2027-06-20",
            "DRAFT",
        ),
        (
            "KENAIKAN_KELAS",
            "Rapor Kenaikan Kelas",
            "GENAP",
            "2027-06-14",
            "2027-06-25",
            "DRAFT",
        ),
        (
            "PROJEK",
            "Rapor Projek/Kokurikuler",
            "GANJIL",
            "2026-11-16",
            "2026-12-12",
            "ACTIVE",
        ),
    ];
    for (idx, (rt, name, sem, s_on, e_on, st)) in report_types.iter().enumerate() {
        sqlx::query(
            "INSERT INTO m_academic.rpt_report_periods
                (id, scope_type, scope_id, name, report_type, period_id, semester, fill_starts_on, fill_ends_on, status)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, $6, $7::date, $8::date, $9)
             ON CONFLICT (scope_id, name) DO NOTHING",
        )
        .bind(u(820 + idx as u128))
        .bind(sma_id)
        .bind(name)
        .bind(rt)
        .bind(period_id)
        .bind(sem)
        .bind(s_on)
        .bind(e_on)
        .bind(st)
        .execute(pool)
        .await?;
    }

    // 9. Subjects & Rooms
    for (idx, (code, name, cat)) in [
        ("MTK", "Matematika", "UMUM"),
        ("BIND", "Bahasa Indonesia", "UMUM"),
        ("BING", "Bahasa Inggris", "UMUM"),
        ("FIS", "Fisika", "PILIHAN"),
    ]
    .iter()
    .enumerate()
    {
        sqlx::query(
            "INSERT INTO m_academic.edu_subjects (id, scope_type, scope_id, code, name, category, weekly_hours, kktp_default)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, 4, 75)
             ON CONFLICT (scope_id, code) DO NOTHING",
        )
        .bind(u(850 + idx as u128))
        .bind(sma_id)
        .bind(code)
        .bind(name)
        .bind(cat)
        .execute(pool)
        .await?;
    }

    // 10. POS Outlet & Products + Course Program (LKP)
    let outlet_id = u(901);
    sqlx::query(
        "INSERT INTO m_pos.pos_outlets (id, scope_type, scope_id, name, kind, location, status)
         VALUES ($1, 'INSTITUTION', $2, 'Koperasi Siswa SMA', 'KOPERASI', 'Gedung Utama Lt. 1', 'OPEN')
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(outlet_id)
    .bind(sma_id)
    .execute(pool)
    .await?;

    for (idx, (sku, name, cost, price, qty)) in [
        (
            "KOP-001",
            "Buku Tulis 58 Lembar",
            350_000_i64,
            500_000_i64,
            100_i32,
        ),
        (
            "KOP-002",
            "Pulpen Gel Hitam",
            200_000_i64,
            350_000_i64,
            120_i32,
        ),
        (
            "KOP-003",
            "Air Mineral 600ml",
            250_000_i64,
            400_000_i64,
            80_i32,
        ),
    ]
    .iter()
    .enumerate()
    {
        sqlx::query(
            "INSERT INTO m_pos.pos_products (id, scope_type, scope_id, outlet_id, sku, name, cost_minor, price_minor, stock_qty, track_stock)
             VALUES ($1, 'INSTITUTION', $2, $3, $4, $5, $6, $7, $8, TRUE)
             ON CONFLICT (scope_id, sku) DO NOTHING",
        )
        .bind(u(910 + idx as u128))
        .bind(sma_id)
        .bind(outlet_id)
        .bind(sku)
        .bind(name)
        .bind(cost)
        .bind(price)
        .bind(qty)
        .execute(pool)
        .await?;
    }

    sqlx::query(
        "INSERT INTO m_courses.crs_programs (id, scope_type, scope_id, code, name, duration_hours, fee_minor, description)
         VALUES ($1, 'INSTITUTION', $2, 'WEBDEV', 'Pemrograman Web Modern', 120, 1_500_000_00, 'Pelatihan HTML, CSS, JavaScript, dan backend modern.')
         ON CONFLICT (scope_id, code) DO NOTHING",
    )
    .bind(u(951))
    .bind(lkp_id)
    .execute(pool)
    .await?;

    // 11. Announcements & Notifications
    sqlx::query(
        "INSERT INTO core_announcements (id, scope_type, scope_id, title, body, audience, pinned, published_at)
         VALUES ($1, 'INSTITUTION', $2, 'Selamat datang di Edutren', 'Data awal berhasil diisi oleh seeder database.', 'SEMUA', TRUE, NOW())
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(u(981))
    .bind(sma_id)
    .execute(pool)
    .await?;

    sqlx::query(
        "INSERT INTO core_notifications (id, scope_type, scope_id, audience, role_code, kind, title, body, link)
         VALUES ($1, 'INSTITUTION', $2, 'admin', 'PRINCIPAL', 'INFO', 'Seeder database selesai', 'Seluruh data contoh awal telah siap digunakan.', '/reports')
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(u(982))
    .bind(sma_id)
    .execute(pool)
    .await?;

    tracing::info!(
        "Seeded 1 foundation, 8 institutions, 64 modules, 9 accounts (password: edutren123), students, employees, academic, report periods, POS, courses, announcements, and notifications."
    );
    Ok(())
}
