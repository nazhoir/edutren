//! Attendance, bills, library, student life, admissions, courses, and announcements.

use chrono::{Datelike, Days, Months, NaiveDate};
use edutren_shared::{
    AppError, SequenceNumberEngine,
    numbering::{PatternContext, next_number},
};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    campus::Campus,
    names,
    plan::Stage,
    synthetic_nik,
    writer::{Pupil, Seeder, Semester, at},
};
use crate::billing::{Trigger, issue, lock_item};

type Book = (&'static str, &'static str, &'static str, i32, &'static str);

const BOOKS: [Book; 8] = [
    (
        "Laskar Pelangi",
        "Andrea Hirata",
        "Bentang Pustaka",
        2005,
        "813",
    ),
    (
        "Bumi Manusia",
        "Pramoedya Ananta Toer",
        "Hasta Mitra",
        1980,
        "813",
    ),
    (
        "Negeri 5 Menara",
        "Ahmad Fuadi",
        "Gramedia Pustaka Utama",
        2009,
        "813",
    ),
    ("Siti Nurbaya", "Marah Rusli", "Balai Pustaka", 1922, "813"),
    (
        "Ronggeng Dukuh Paruk",
        "Ahmad Tohari",
        "Gramedia Pustaka Utama",
        1982,
        "813",
    ),
    (
        "Atlas Indonesia dan Dunia (contoh)",
        "Tim Penyusun",
        "Penerbit Contoh",
        2020,
        "912",
    ),
    (
        "Kamus Besar Bahasa Indonesia",
        "Badan Bahasa",
        "Balai Pustaka",
        2016,
        "413",
    ),
    (
        "Ensiklopedia Sains Pelajar (contoh)",
        "Tim Penyusun",
        "Penerbit Contoh",
        2021,
        "503",
    ),
];
const KITAB_BOOKS: [Book; 4] = [
    (
        "Riyadhus Shalihin",
        "Imam an-Nawawi",
        "Penerbit Contoh",
        2015,
        "297",
    ),
    (
        "Fathul Qarib",
        "Ibnu Qasim al-Ghazzi",
        "Penerbit Contoh",
        2012,
        "297",
    ),
    (
        "Bulughul Maram",
        "Ibnu Hajar al-Asqalani",
        "Penerbit Contoh",
        2014,
        "297",
    ),
    (
        "Kamus Arab-Indonesia (contoh)",
        "Tim Penyusun",
        "Penerbit Contoh",
        2018,
        "492",
    ),
];
const CAMPUS_BOOKS: [Book; 4] = [
    (
        "Metode Penelitian (contoh)",
        "Tim Dosen",
        "Penerbit Contoh",
        2019,
        "001",
    ),
    (
        "Pengantar Basis Data (contoh)",
        "Tim Dosen",
        "Penerbit Contoh",
        2020,
        "005",
    ),
    (
        "Manajemen Keuangan (contoh)",
        "Tim Dosen",
        "Penerbit Contoh",
        2018,
        "658",
    ),
    (
        "Penulisan Karya Ilmiah (contoh)",
        "Tim Dosen",
        "Penerbit Contoh",
        2021,
        "808",
    ),
];

fn first_of_month(day: NaiveDate) -> NaiveDate {
    day.with_day(1).unwrap_or(day)
}

/// Rp150.000 for the admission form.
const FORM_FEE_MINOR: i64 = 15_000_000;

impl Seeder<'_> {
    pub(super) async fn org_units(&mut self) -> Result<(), AppError> {
        let units = [
            ("SEK", "Sekretariat", "TU"),
            ("KEU", "Keuangan", "LAINNYA"),
            ("PDK", "Pendidikan", "LAINNYA"),
            ("SDM", "Sumber Daya Manusia", "LAINNYA"),
            ("SAR", "Sarana dan Prasarana", "LAINNYA"),
        ];
        let foundation = self.foundation_id;
        let root = self.id("unit:YYS");
        let head = json!({
            "id": root, "foundation_id": foundation, "parent_id": null, "code": "YYS",
            "name": "Pengurus Yayasan", "kind": "YAYASAN", "status": "ACTIVE", "sort_order": 1,
        });
        if self.add("core_org_units", vec![head]).await?.is_empty() {
            return Ok(());
        }
        let rows = units
            .iter()
            .enumerate()
            .map(|(index, (code, name, kind))| {
                json!({
                    "id": self.id(&format!("unit:{code}")), "foundation_id": foundation,
                    "parent_id": root, "code": code, "name": name, "kind": kind,
                    "status": "ACTIVE", "sort_order": index + 2,
                })
            })
            .collect();
        self.add("core_org_units", rows).await?;
        Ok(())
    }

    /// The last ten working days. A campus records its lecturers and staff only.
    pub(super) async fn attendance(
        &mut self,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let mut people: Vec<(Uuid, &str, u64)> = staff
            .iter()
            .flatten()
            .enumerate()
            .map(|(i, id)| (*id, "GTK", i as u64))
            .collect();
        if self.stage != Stage::Higher {
            people.extend(
                pupils
                    .iter()
                    .map(|one| (one.id, "STUDENT", 100 + one.index as u64)),
            );
        }
        let mut rows = Vec::new();
        for day in self.working_days(10) {
            for (id, kind, number) in &people {
                let slot = format!("attendance:{kind}:{number}:{day}");
                let worker = *kind == "GTK";
                let arrived = 395 + self.roll(&slot, 30) as i64;
                // Most are there; now and then someone is ill, has leave, or stays away.
                let (status, method, note) = match self.roll(&format!("{slot}:state"), 40) {
                    0 => ("CUTI_RESMI", "LEAVE", Some("Sakit, ada surat dokter")),
                    1 => ("CUTI_RESMI", "LEAVE", Some("Izin keperluan keluarga")),
                    2 if !worker => ("ALPA", "MANUAL", Some("Tanpa keterangan")),
                    3 => ("PRESENT", "MANUAL", Some("Datang terlambat")),
                    _ => (
                        "PRESENT",
                        if number % 3 == 0 { "MANUAL" } else { "QR" },
                        None,
                    ),
                };
                let there = status == "PRESENT";
                let late = if note == Some("Datang terlambat") {
                    45
                } else {
                    0
                };
                rows.push(json!({
                    "id": self.id(&slot),
                    "person_id": id,
                    "person_type": kind,
                    "attendance_date": day,
                    "method": method,
                    "status": status,
                    // The column is required; an absence is recorded at the start of the day.
                    "check_in": at(day, if there { arrived + late } else { 420 }),
                    "check_out": (there && worker).then(|| at(day, 930 + arrived % 20)),
                    "note": note,
                }));
            }
        }
        self.add("m_attendance.mod_attendance", rows).await?;
        Ok(())
    }

    /// Fees with real invoices: paid, partly paid, open, and overdue. Issued by the same code
    /// as the invoicing module, so numbers and titles match later bills.
    pub(super) async fn bills(&mut self, pupils: &[Pupil]) -> Result<(), AppError> {
        if pupils.is_empty() {
            return Ok(());
        }
        let monthly = self.stage != Stage::Higher;
        let (fee, amount) = self.stage.fee();
        let (extra, extra_amount) = self.stage.extra_fee();
        let month = first_of_month(self.today);
        let last_month = month - Months::new(1);
        let next = if monthly {
            month + Months::new(1)
        } else {
            let january = |year| NaiveDate::from_ymd_opt(year, 1, 1).unwrap_or(month);
            if self.today.month() >= 7 {
                january(self.today.year() + 1)
            } else {
                month.with_month(7).unwrap_or(month)
            }
        };
        // Only the sample people: real learners must never receive a sample bill.
        let audience = json!({
            "everyone": false, "institution_ids": [], "classes": [], "grade_level_ids": [],
            "entry_years": [], "genders": [], "excluded_student_ids": [],
            "student_ids": pupils.iter().map(|one| one.id).collect::<Vec<_>>(),
        });
        let item = |slot: &str,
                    name: &str,
                    amount: i64,
                    kind: &str,
                    next: Option<NaiveDate>,
                    due: i32| {
            json!({
                "id": self.id(&format!("billing:{slot}")), "name": name, "amount_minor": amount,
                "audience": audience, "schedule_kind": kind,
                "starts_on": next.is_some().then_some(last_month), "weekdays": [], "run_dates": [],
                "due_days": due, "status": "ACTIVE", "next_run_on": next, "created_by": self.actor,
            })
        };
        let rows = vec![
            item(
                "fee",
                fee,
                amount,
                if monthly { "MONTHLY" } else { "SEMESTER" },
                Some(next),
                10,
            ),
            item("extra", extra, extra_amount, "MANUAL", None, 45),
        ];
        let added = self.insert("m_invoicing.mod_billing_items", rows).await?;
        let account = self.id("payment-account:0");
        let accounts = [
            ("Bank Syariah Indonesia (BSI)", "7000000001", true),
            ("BRI", "000000000000002", true),
            ("BNI", "0000000003", false),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (bank, number, active))| {
            json!({
                "id": self.id(&format!("payment-account:{index}")), "bank_name": bank,
                "account_number": number, "account_holder": "Bendahara Contoh",
                "note": active.then_some("Data contoh: jangan dipakai untuk transfer sungguhan."),
                "is_active": active,
            })
        })
        .collect();
        self.insert("m_invoicing.mod_payment_accounts", accounts)
            .await?;
        let mut runs = Vec::new();
        if monthly {
            runs.push(("fee", last_month));
        }
        runs.extend([("fee", month), ("extra", month)]);
        for (slot, issued_on) in runs {
            let id = self.id(&format!("billing:{slot}"));
            if !added.contains(&id) {
                continue;
            }
            let item = lock_item(&mut self.tx, self.scope_type, self.scope_id, id).await?;
            let made = issue(
                &mut self.tx,
                &item,
                issued_on,
                issued_on,
                Trigger::User(self.actor),
            )
            .await?;
            self.summary.invoices += made.created;
            let old = issued_on < month;
            self.payments(id, account, issued_on, slot == "extra", old, pupils)
                .await?;
        }
        Ok(())
    }

    async fn payments(
        &mut self,
        item: Uuid,
        account: Uuid,
        issued_on: NaiveDate,
        extra: bool,
        old: bool,
        pupils: &[Pupil],
    ) -> Result<(), AppError> {
        let period = if extra {
            None
        } else {
            Some(issued_on.to_string())
        };
        let bills: Vec<(Uuid, Uuid, i64)> = sqlx::query_as(
            "SELECT id, student_id, total_minor FROM m_invoicing.mod_invoices
             WHERE billing_item_id = $1 AND scope_id = $2
               AND ($3::text IS NULL OR billing_period = $3)
             ORDER BY invoice_number",
        )
        .bind(item)
        .bind(self.scope_id)
        .bind(period)
        .fetch_all(&mut *self.tx)
        .await?;
        let mut rows = Vec::new();
        for (bill, student, total) in bills {
            let Some(pupil) = pupils.iter().find(|one| one.id == student) else {
                continue;
            };
            // Last month most have paid and a few are overdue; this month fewer have.
            let share = match (old, extra, pupil.index % 6) {
                (true, _, 5) => 0,
                (true, _, 2) if pupil.index > 18 => 50,
                (true, _, _) => 100,
                (false, false, 0 | 1 | 4) => 100,
                (false, false, 2) => 40,
                (false, true, 0) => 100,
                (false, true, 3) => 25,
                _ => 0,
            };
            // Whole thousands of rupiah.
            let amount = total * share / 100 / 100_000 * 100_000;
            if amount == 0 {
                continue;
            }
            let receipt = next_number(
                &mut self.tx,
                self.scope_id,
                self.foundation_id,
                "RECEIPT",
                &PatternContext::default(),
            )
            .await?;
            // No virtual account or QRIS: those need a payment provider.
            let channel = ["CASH", "TRANSFER"][pupil.index % 2];
            let paid_on = (issued_on + Days::new(2 + pupil.index as u64 % 9)).min(self.today);
            rows.push(json!({
                "id": self.id(&format!("payment:{bill}")), "invoice_id": bill,
                "amount_minor": amount, "channel": channel,
                "reference": (channel != "CASH").then(|| format!("CONTOH-{receipt}")),
                "account_id": (channel != "CASH").then_some(account),
                "idempotency_key": format!("dev-seed:{bill}"), "paid_by_user_id": self.actor,
                "paid_at": at(paid_on, 540 + pupil.index as i64 * 5), "receipt_number": receipt,
            }));
            sqlx::query(
                "UPDATE m_invoicing.mod_invoices SET paid_minor = $1, channel = $2,
                        status = CASE WHEN $1 >= total_minor THEN 'PAID' ELSE 'PARTIAL' END
                 WHERE id = $3 AND scope_id = $4",
            )
            .bind(amount)
            .bind(channel)
            .bind(bill)
            .bind(self.scope_id)
            .execute(&mut *self.tx)
            .await?;
        }
        self.add("m_invoicing.mod_invoice_payments", rows).await?;
        Ok(())
    }

    pub(super) async fn library(&mut self, pupils: &[Pupil]) -> Result<(), AppError> {
        let mut books = BOOKS.to_vec();
        match self.stage {
            Stage::Pesantren => books.extend(KITAB_BOOKS),
            Stage::Higher => books.extend(CAMPUS_BOOKS),
            _ => {}
        }
        let rows = books
            .iter()
            .enumerate()
            .map(|(index, (title, author, publisher, year, ddc))| {
                json!({
                    "id": self.id(&format!("book:{index}")), "title": title, "author": author,
                    "publisher": publisher, "published_year": year, "ddc": ddc,
                })
            })
            .collect();
        self.add("m_library.lib_catalog_books", rows).await?;
        // Two copies each. Loans: copy, borrower, days since, state.
        let loans: [(usize, usize, i64, &str); 10] = [
            (0, 0, 24, "RETURNED"),
            (2, 4, 21, "RETURNED"),
            (4, 9, 18, "RETURNED"),
            (0, 12, 3, "LOANED"),
            (3, 16, 5, "LOANED"),
            (6, 20, 2, "LOANED"),
            (9, 25, 1, "LOANED"),
            (5, 7, 16, "OVERDUE"),
            (8, 29, 12, "OVERDUE"),
            (12, 33, 20, "OVERDUE"),
        ];
        let out = |copy: usize| loans.iter().any(|one| one.0 == copy && one.3 != "RETURNED");
        let rows = (0..books.len() * 2)
            .map(|copy| {
                json!({
                    "id": self.id(&format!("copy:{copy}")),
                    "book_id": self.id(&format!("book:{}", copy / 2)),
                    "barcode": format!("BK-{:04}", copy + 1),
                    "status": if out(copy) { "LOANED" } else if copy == 15 { "DAMAGED" } else { "AVAILABLE" },
                })
            })
            .collect();
        let added = self.add("m_library.lib_book_copies", rows).await?;
        let today = self.today;
        let day = |ago: i64| today - chrono::Duration::days(ago);
        let rows = loans
            .iter()
            .filter(|one| added.contains(&self.id(&format!("copy:{}", one.0))))
            .filter_map(|(copy, reader, ago, status)| {
                let back = *status == "RETURNED";
                Some(json!({
                    "id": self.id(&format!("loan:{copy}:{reader}")),
                    "copy_id": self.id(&format!("copy:{copy}")),
                    "student_id": pupils.get(*reader)?.id,
                    "borrowed_on": day(*ago), "due_on": day(*ago - 7),
                    "returned_on": back.then(|| day(*ago - 6)), "status": status,
                }))
            })
            .collect();
        self.add("m_library.lib_circulations", rows).await?;
        Ok(())
    }

    pub(super) async fn discipline(&mut self, pupils: &[Pupil]) -> Result<(), AppError> {
        let notes: [(usize, i32, &str, &str, &str, &str, u64); 7] = [
            (
                3,
                5,
                "Terlambat",
                "Datang 20 menit setelah bel masuk",
                "Teguran lisan",
                "CLOSED",
                14,
            ),
            (
                3,
                5,
                "Terlambat",
                "Terlambat untuk kedua kalinya pekan ini",
                "Membersihkan halaman",
                "PROCESSED",
                9,
            ),
            (
                10,
                10,
                "Atribut tidak lengkap",
                "Tidak memakai seragam sesuai jadwal",
                "Teguran tertulis",
                "CLOSED",
                12,
            ),
            (
                16,
                15,
                "Meninggalkan kelas",
                "Keluar kelas tanpa izin guru",
                "Pemanggilan wali kelas",
                "PROCESSED",
                6,
            ),
            (
                21,
                5,
                "Tidak mengerjakan tugas",
                "Tiga tugas berturut-turut belum dikumpulkan",
                "Mengerjakan di perpustakaan",
                "OPEN",
                3,
            ),
            (
                27,
                25,
                "Merusak fasilitas",
                "Memecahkan kaca jendela saat bermain",
                "Mengganti kerusakan",
                "OPEN",
                2,
            ),
            (
                27,
                10,
                "Berkata tidak sopan",
                "Kepada teman saat jam istirahat",
                "Permintaan maaf",
                "CLOSED",
                20,
            ),
        ];
        let rows = notes
            .iter()
            .enumerate()
            .filter_map(|(index, (who, points, category, note, sanction, status, ago))| {
                Some(json!({
                    "id": self.id(&format!("discipline:{index}")), "student_id": pupils.get(*who)?.id,
                    "points": points, "category": category, "note": note, "sanction": sanction,
                    "status": status, "recorded_on": self.today - Days::new(*ago),
                }))
            })
            .collect();
        self.add("m_discipline.saf_discipline_points", rows).await?;
        let letters = [
            (27usize, "SP1", "Merusak fasilitas sekolah", 2u64),
            (16, "SP1", "Berulang kali meninggalkan kelas", 5),
        ];
        let rows = letters
            .iter()
            .filter_map(|(who, level, reason, ago)| {
                Some(json!({
                    "id": self.id(&format!("warning:{who}")), "student_id": pupils.get(*who)?.id,
                    "level": level, "reason": reason, "issued_on": self.today - Days::new(*ago),
                }))
            })
            .collect();
        self.add("m_discipline.saf_warning_letters", rows).await?;
        Ok(())
    }

    pub(super) async fn activities(
        &mut self,
        semester: &Semester,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let clubs: [(&str, &str); 6] = match self.stage {
            Stage::Primary => [
                ("Pramuka", "Jumat 14.00"),
                ("Futsal", "Rabu 15.00"),
                ("Menari", "Selasa 14.00"),
                ("Paduan Suara", "Kamis 14.00"),
                ("Pencak Silat", "Sabtu 08.00"),
                ("Mewarnai", "Senin 14.00"),
            ],
            Stage::Higher => [
                ("Mapala", "Sabtu 08.00"),
                ("Robotika", "Rabu 16.00"),
                ("Pers Mahasiswa", "Kamis 16.00"),
                ("Futsal", "Jumat 16.00"),
                ("Kewirausahaan", "Selasa 16.00"),
                ("Debat Bahasa Inggris", "Senin 16.00"),
            ],
            _ => [
                ("Pramuka", "Jumat 14.00"),
                ("Futsal", "Rabu 15.30"),
                ("Palang Merah Remaja", "Selasa 15.30"),
                ("Paduan Suara", "Kamis 15.30"),
                ("Karya Ilmiah Remaja", "Senin 15.30"),
                ("Basket", "Sabtu 08.00"),
            ],
        };
        let rows = clubs
            .iter()
            .enumerate()
            .map(|(index, (name, time))| {
                json!({
                    "id": self.id(&format!("club:{index}")), "name": name,
                    "coach_employee_id": staff.get(index).copied().flatten(), "schedule_note": time,
                })
            })
            .collect();
        self.add("m_student_affairs.saf_extracurriculars", rows)
            .await?;
        let rows = pupils
            .iter()
            .flat_map(|pupil| {
                let second = (pupil.index % 3 == 0).then_some((pupil.index + 2) % 6);
                [Some(pupil.index % 6), second]
                    .into_iter()
                    .flatten()
                    .map(move |club| (pupil, club))
            })
            .map(|(pupil, club)| {
                json!({
                    "id": self.id(&format!("club-member:{club}:{}", pupil.index)),
                    "extracurricular_id": self.id(&format!("club:{club}")),
                    "student_id": pupil.id, "period_id": semester.id,
                })
            })
            .collect();
        self.add("m_student_affairs.saf_extracurricular_members", rows)
            .await?;
        if self.near_end(semester) && self.stage != Stage::Higher {
            let rows = pupils
                .iter()
                .map(|pupil| {
                    let club = pupil.index % 6;
                    let slot = format!("club-mark:{}:{club}:{}", semester.id, pupil.index);
                    let (predicate, note) = [
                        ("SANGAT_BAIK", "Selalu hadir dan membantu teman"),
                        ("BAIK", "Rajin mengikuti latihan"),
                        ("BAIK", "Berkembang dengan baik"),
                        ("CUKUP", "Perlu lebih sering hadir"),
                    ][self.roll(&slot, 4) as usize];
                    json!({
                        "id": self.id(&slot), "student_id": pupil.id, "period_id": semester.id,
                        "extracurricular_id": self.id(&format!("club:{club}")),
                        "predicate": predicate, "note": note,
                    })
                })
                .collect();
            self.add("m_academic.rpt_extracurricular_grades", rows)
                .await?;
        }
        let (name, kind) = match self.stage {
            Stage::Higher => ("Badan Eksekutif Mahasiswa", "BEM"),
            Stage::Primary => return Ok(()),
            _ => ("Pengurus OSIS", "OSIS"),
        };
        let label = semester.name.split(' ').next().unwrap_or_default();
        let row = json!({
            "id": self.id(&format!("org:{label}")), "name": name, "org_type": kind,
            "period_label": label, "period_id": semester.id,
        });
        self.add("m_student_affairs.saf_student_orgs", vec![row])
            .await?;
        Ok(())
    }

    pub(super) async fn counseling(
        &mut self,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let programs = [
            (
                "Pengenalan diri dan lingkungan baru",
                "SEMESTERAN",
                "LAYANAN_DASAR",
                "PRIBADI",
                "Peserta didik mengenal kekuatan dirinya dan lingkungan belajarnya.",
                "ACTIVE",
                12,
            ),
            (
                "Manajemen waktu belajar",
                "SEMESTERAN",
                "LAYANAN_DASAR",
                "BELAJAR",
                "Peserta didik mampu menyusun jadwal belajar mandiri.",
                "ACTIVE",
                8,
            ),
            (
                "Pilihan studi dan karier",
                "TAHUNAN",
                "PEMINATAN",
                "KARIR",
                "Peserta didik mengenali pilihan studi lanjut dan pekerjaan.",
                "DRAFT",
                16,
            ),
        ];
        let rows = programs
            .iter()
            .enumerate()
            .map(
                |(index, (name, kind, component, field, objective, status, hours))| {
                    json!({
                        "id": self.id(&format!("bk-program:{index}")), "name": name, "kind": kind,
                        "component": component, "field": field, "objective": objective,
                        "target_group": "Semua tingkat", "planned_hours": hours, "status": status,
                    })
                },
            )
            .collect();
        self.add("m_counseling.bk_programs", rows).await?;
        let cases = [
            (
                4usize,
                "LOW",
                "Sulit membagi waktu antara belajar dan kegiatan",
                "CLOSED",
            ),
            (
                18,
                "MEDIUM",
                "Nilai menurun dalam satu bulan terakhir",
                "MONITORING",
            ),
            (
                32,
                "LOW",
                "Ingin berkonsultasi tentang pilihan studi lanjut",
                "OPEN",
            ),
        ];
        let rows = cases
            .iter()
            .filter_map(|(who, severity, summary, status)| {
                Some(json!({
                    "id": self.id(&format!("bk-case:{who}")), "student_id": pupils.get(*who)?.id,
                    "severity": severity, "summary": summary, "status": status,
                    "share_with_guardian": *severity == "MEDIUM", "counselor_user_id": self.actor,
                }))
            })
            .collect();
        self.add("m_counseling.bk_cases", rows).await?;

        let today = self.today;
        let day = |ago: i64| today - chrono::Duration::days(ago);
        let counselor = staff.get(1).copied().flatten();
        let pupil = |who: usize| pupils.iter().find(|one| one.index == who);
        // Who, days ago, state, field, topic, what was said, follow-up.
        let sessions = [
            (
                4usize,
                21i64,
                "DONE",
                "BELAJAR",
                "Menyusun jadwal belajar",
                "Jadwal belajar pekanan disepakati bersama.",
                Some("Ditinjau dua pekan lagi"),
            ),
            (
                4,
                7,
                "DONE",
                "BELAJAR",
                "Tinjauan jadwal belajar",
                "Jadwal berjalan baik, tugas selesai tepat waktu.",
                None,
            ),
            (
                18,
                10,
                "DONE",
                "BELAJAR",
                "Penyebab nilai menurun",
                "Sering tidur larut. Orang tua akan ikut memantau.",
                Some("Bertemu orang tua"),
            ),
            (
                32,
                -4,
                "SCHEDULED",
                "KARIR",
                "Pilihan studi lanjut",
                "Diminta membawa daftar pilihan yang diminati.",
                None,
            ),
        ];
        let rows = sessions
            .iter()
            .enumerate()
            .filter_map(|(index, (who, ago, status, field, topic, notes, next))| {
                Some(json!({
                    "id": self.id(&format!("bk-session:{index}")), "student_id": pupil(*who)?.id,
                    "case_id": self.id(&format!("bk-case:{who}")), "counselor_employee_id": counselor,
                    "trigger_source": "BOOKING", "scheduled_at": at(day(*ago), 600), "status": status,
                    "kind": "INDIVIDU", "field": field, "topic": topic, "notes": notes, "follow_up": next,
                    "share_with_guardian": *who == 18,
                }))
            })
            .collect();
        self.add("m_counseling.bk_sessions", rows).await?;
        let requests = [
            (
                9usize,
                "SISWA",
                "BELAJAR",
                "Ingin belajar cara membuat catatan yang baik",
                "OPEN",
            ),
            (
                23,
                "WALI",
                "SOSIAL",
                "Anak kurang percaya diri saat tampil di depan kelas",
                "OPEN",
            ),
            (
                32,
                "SISWA",
                "KARIR",
                "Ingin berkonsultasi tentang pilihan studi lanjut",
                "SCHEDULED",
            ),
        ];
        let rows = requests
            .iter()
            .enumerate()
            .filter_map(|(index, (who, by, topic, text, status))| {
                Some(json!({
                    "id": self.id(&format!("bk-request:{index}")), "student_id": pupil(*who)?.id,
                    "requested_by": by, "topic": topic, "description": text,
                    "preferred_on": day(-4 - index as i64), "status": status,
                }))
            })
            .collect();
        self.add("m_counseling.bk_requests", rows).await?;
        let rows = [
            (
                13usize,
                5i64,
                "Saat kerja kelompok",
                "Membagi tugas dengan adil dan membantu teman yang tertinggal",
            ),
            (
                28,
                11,
                "Saat jam istirahat",
                "Lebih banyak menyendiri di perpustakaan",
            ),
        ]
        .iter()
        .filter_map(|(who, ago, situation, behavior)| {
            Some(json!({
                "id": self.id(&format!("bk-note:{who}")), "student_id": pupil(*who)?.id,
                "observed_on": day(*ago), "situation": situation, "behavior": behavior,
                "observer_employee_id": counselor,
            }))
        })
        .collect();
        self.add("m_counseling.bk_anecdotal_notes", rows).await?;
        if let Some(pupil) = pupil(16) {
            let row = json!({
                "id": self.id("bk-contract:16"), "student_id": pupil.id, "agreed_on": day(5),
                "commitments": "Mengikuti semua jam pelajaran dan meminta izin guru sebelum keluar kelas.",
                "review_on": day(-25), "status": "ACTIVE",
            });
            self.add("m_counseling.bk_behavior_contracts", vec![row])
                .await?;
        }
        Ok(())
    }

    /// Next year's intake: a finished wave and an open one, with applicants in every state.
    pub(super) async fn admissions(
        &mut self,
        semester: &Semester,
        campus: Option<&Campus>,
    ) -> Result<(), AppError> {
        let today = self.today;
        let day = |ago: i64| today - chrono::Duration::days(ago);
        let waves = [
            (
                "Gelombang 1 - Prestasi",
                "PRESTASI",
                day(75),
                day(25),
                "CLOSED",
                20,
            ),
            (
                "Gelombang 2 - Reguler",
                "REGULER",
                day(18),
                day(-45),
                "OPEN",
                40,
            ),
        ];
        let rows = waves
            .iter()
            .enumerate()
            .map(|(index, (name, track, opens, closes, status, quota))| {
                json!({
                    "id": self.id(&format!("wave:{index}")), "name": name, "track": track,
                    "opens_on": opens, "closes_on": closes, "status": status, "quota": quota,
                    "form_fee_minor": if index == 0 { 0 } else { FORM_FEE_MINOR },
                    "academic_year_id": semester.next_year_id,
                })
            })
            .collect();
        let added = self.add("m_students.ppdb_waves", rows).await?;
        let age = match self.stage {
            Stage::Early => 4,
            Stage::Primary => 6,
            Stage::Junior | Stage::Pesantren => 12,
            Stage::Diniyah => 7,
            Stage::Senior | Stage::Vocational => 15,
            Stage::Course | Stage::Higher => 18,
        };
        let origin = match self.stage {
            Stage::Early | Stage::Diniyah => None,
            Stage::Primary => Some("TK Contoh"),
            Stage::Junior | Stage::Pesantren => Some("SD Negeri Contoh"),
            Stage::Senior | Stage::Vocational => Some("SMP Negeri Contoh"),
            Stage::Course | Stage::Higher => Some("SMA Negeri Contoh"),
        };
        let states = [
            "ACCEPTED",
            "ACCEPTED",
            "ACCEPTED",
            "REJECTED",
            "SUBMITTED",
            "SUBMITTED",
            "SUBMITTED",
            "VERIFIED",
            "VERIFIED",
            "TESTED",
            "TESTED",
            "REJECTED",
        ];
        let one_faith = self.stage.islamic(&self.sub_type);
        let mut rows = Vec::new();
        for (index, status) in states.into_iter().enumerate() {
            let wave = self.id(&format!("wave:{}", usize::from(index >= 4)));
            if !added.contains(&wave) {
                continue;
            }
            let year = self.today.year() - age;
            // Another part of the name list than the learners who are already here.
            let one = names::learner(self.mix + 57, 100 + index, year, one_faith, None);
            let number = SequenceNumberEngine::next_formatted(
                &mut self.tx,
                self.scope_id,
                "registration",
                "REG",
            )
            .await?;
            let tested = matches!(status, "TESTED" | "ACCEPTED" | "REJECTED");
            rows.push(json!({
                "id": self.id(&format!("applicant:{index}")),
                "wave_id": wave,
                "registration_number": number,
                "nik": synthetic_nik(self.scope_id, &format!("applicant-{index}")),
                "full_name": one.full_name,
                "birth_date": one.birth_date,
                "gender": one.gender,
                "origin_school": origin.map(|name| format!("{name} {}", index % 5 + 1)),
                "guardian_name": one.father,
                "guardian_phone": names::phone(self.mix * 1000 + 400 + index),
                "study_program_id": campus.map(|campus| campus.programs[index % 3].id),
                "test_score": tested.then(|| if status == "REJECTED" { 48 } else { 72 + index * 2 }),
                "status": status,
                // The first wave was free; in the second only looked-at applicants have paid.
                "fee_status": if index >= 4 && status != "SUBMITTED" { "PAID" } else { "UNPAID" },
                "fee_minor": (index >= 4 && status != "SUBMITTED").then_some(FORM_FEE_MINOR),
                "fee_channel": (index >= 4 && status != "SUBMITTED").then_some("CASH"),
                "fee_paid_on": (index >= 4 && status != "SUBMITTED").then_some(self.today),
            }));
        }
        self.add("m_students.ppdb_applications", rows).await?;
        Ok(())
    }

    /// Three programs with a finished, a running, and an open batch.
    pub(super) async fn courses(
        &mut self,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let programs: [(&str, &str, i32, i64, [&str; 3]); 3] = match self.sub_type.as_str() {
            "BIMBEL" => [
                (
                    "UTBK",
                    "Persiapan UTBK-SNBT",
                    60,
                    150_000_000,
                    ["Penalaran umum", "Literasi", "Penalaran matematika"],
                ),
                (
                    "SMP9",
                    "Pendampingan kelas IX",
                    48,
                    90_000_000,
                    ["Matematika", "IPA", "Bahasa Inggris"],
                ),
                (
                    "CALIS",
                    "Calistung",
                    24,
                    60_000_000,
                    ["Membaca", "Menulis", "Berhitung"],
                ),
            ],
            "PKBM" => [
                (
                    "PKT-C",
                    "Paket C setara SMA",
                    96,
                    0,
                    ["Modul dasar", "Modul lanjutan", "Ujian kesetaraan"],
                ),
                (
                    "PKT-B",
                    "Paket B setara SMP",
                    96,
                    0,
                    ["Modul dasar", "Modul lanjutan", "Ujian kesetaraan"],
                ),
                (
                    "JAHIT",
                    "Keterampilan menjahit",
                    40,
                    35_000_000,
                    ["Pola dasar", "Menjahit pakaian", "Penyelesaian"],
                ),
            ],
            _ => [
                (
                    "OFC",
                    "Operator Komputer Perkantoran",
                    60,
                    120_000_000,
                    ["Pengolah kata", "Lembar kerja", "Presentasi"],
                ),
                (
                    "DGR",
                    "Desain Grafis",
                    72,
                    180_000_000,
                    ["Dasar desain", "Ilustrasi vektor", "Tata letak"],
                ),
                (
                    "ENG",
                    "Bahasa Inggris Kerja",
                    48,
                    95_000_000,
                    ["Speaking", "Business writing", "Interview"],
                ),
            ],
        };
        let rows = programs
            .iter()
            .map(|(code, name, hours, fee, _)| {
                json!({
                    "id": self.id(&format!("program:{code}")), "code": code, "name": name,
                    "duration_hours": hours, "fee_minor": fee, "status": "ACTIVE",
                    "description": format!("Program contoh: {name}."),
                })
            })
            .collect();
        self.add("m_courses.crs_programs", rows).await?;
        let mut units = Vec::new();
        for (code, _, _, _, titles) in &programs {
            for (index, title) in titles.iter().enumerate() {
                units.push(json!({
                    "id": self.id(&format!("unit:{code}:{index}")),
                    "program_id": self.id(&format!("program:{code}")),
                    "code": format!("{code}-{}", index + 1), "title": title, "min_score": 70,
                }));
            }
        }
        self.add("m_courses.crs_competency_units", units).await?;

        let today = self.today;
        let day = |ago: i64| today - chrono::Duration::days(ago);
        // First session, last session, state, learners.
        let batches = [
            (day(110), day(26), "COMPLETED", 0..12usize),
            (day(35), day(-49), "RUNNING", 12..28),
            (day(-14), day(-98), "OPEN", 28..36),
        ];
        let (mut rows, mut sessions, mut present) = (Vec::new(), Vec::new(), Vec::new());
        let (mut enrolled, mut marks, mut certificates) = (Vec::new(), Vec::new(), Vec::new());
        for (index, (from, to, status, who)) in batches.iter().enumerate() {
            let (code, name, _, _, titles) = &programs[index];
            let batch = self.id(&format!("batch:{index}"));
            rows.push(json!({
                "id": batch, "program_id": self.id(&format!("program:{code}")),
                "name": format!("{name} - Angkatan {}", index + 1), "starts_on": from,
                "ends_on": to, "quota": 20, "status": status,
                "instructor_employee_id": staff.get(index).copied().flatten(),
            }));
            let learners: Vec<&Pupil> = pupils
                .iter()
                .filter(|one| who.contains(&one.index))
                .collect();
            for number in 0..12u64 {
                let held = *from + Days::new(number * 7);
                let session = self.id(&format!("session:{index}:{number}"));
                sessions.push(json!({
                    "id": session, "batch_id": batch, "session_no": number + 1, "held_on": held,
                    "topic": format!("{} - pertemuan {}", titles[number as usize / 4], number % 4 + 1),
                }));
                for pupil in learners.iter().filter(|_| held < self.today) {
                    let slot = format!("session-present:{index}:{number}:{}", pupil.index);
                    present.push(json!({
                        "id": self.id(&slot), "session_id": session, "student_id": pupil.id,
                        "status": match self.roll(&slot, 16) { 0 => "SICK", 1 => "PERMIT", 2 => "LATE", 3 => "ABSENT", _ => "PRESENT" },
                    }));
                }
            }
            let finished = *status == "COMPLETED";
            for pupil in learners {
                let enrolment = self.id(&format!("enrolment:{index}:{}", pupil.index));
                enrolled.push(json!({
                    "id": enrolment, "batch_id": batch, "student_id": pupil.id,
                    "enrolled_on": (*from - Days::new(10)).min(self.today),
                    "status": if finished { "COMPLETED" } else { "ACTIVE" },
                }));
                let done = if finished {
                    3
                } else if *status == "RUNNING" {
                    1
                } else {
                    0
                };
                let mut passed = finished;
                for unit in 0..done {
                    let slot = format!("unit-mark:{enrolment}:{unit}");
                    let score = 64 + self.roll(&slot, 34);
                    passed &= score >= 70;
                    marks.push(json!({
                        "id": self.id(&slot), "enrollment_id": enrolment,
                        "unit_id": self.id(&format!("unit:{code}:{unit}")), "score": score,
                        "result": if score >= 70 { "K" } else { "BK" },
                        "assessed_on": *from + Days::new(28 * (unit + 1) as u64 - 1),
                    }));
                }
                if passed {
                    certificates.push(json!({
                        "id": self.id(&format!("certificate:{enrolment}")), "enrollment_id": enrolment,
                        "certificate_number": format!("SERT/{code}/{}/{:03}", self.today.year(), certificates.len() + 1),
                        "issued_on": *to + Days::new(7), "status": "ISSUED",
                        "qr_token": self.id(&format!("certificate-qr:{enrolment}")).simple().to_string(),
                    }));
                }
            }
        }
        self.add("m_courses.crs_batches", rows).await?;
        self.add("m_courses.crs_sessions", sessions).await?;
        self.add("m_courses.crs_enrollments", enrolled).await?;
        self.add("m_courses.crs_session_attendance", present)
            .await?;
        self.add("m_courses.crs_assessments", marks).await?;
        self.add("m_courses.crs_certificates", certificates).await?;
        let rows: Vec<Value> = pupils
            .iter()
            .take(3)
            .enumerate()
            .map(|(index, pupil)| {
                json!({
                    "id": self.id(&format!("placement:{index}")), "student_id": pupil.id,
                    "company_name": (["PT Contoh Sejahtera", "CV Karya Contoh", "Toko Contoh Jaya"][index]),
                    "role_title": (["Staf administrasi", "Desainer junior", "Kasir"][index]),
                    "started_on": day(12), "status": "PLACED",
                })
            })
            .collect();
        if self.sub_type != "BIMBEL" && self.sub_type != "PKBM" {
            self.add("m_courses.crs_placements", rows).await?;
        }
        Ok(())
    }

    pub(super) async fn announcements(&mut self) -> Result<(), AppError> {
        let mut all = vec![(
            "announcement-welcome",
            "Selamat datang di Edutren",
            "Ruang kerja ini berisi data contoh. Semua orang, nomor telepon, dan nilai di dalamnya karangan. Silakan ubah, tambah, atau hapus sesukanya.",
            "SEMUA",
            0u64,
        )];
        if self.scope_type == crate::registry::ScopeType::Foundation {
            all.push(("announcement-board", "Rapat koordinasi lembaga", "Rapat koordinasi pimpinan lembaga dilaksanakan Senin pekan depan pukul 09.00 di ruang rapat yayasan.", "GURU", 3));
        } else if self.stage == Stage::Higher {
            all.push(("announcement-krs", "Pengisian KRS", "Mahasiswa diminta menyelesaikan pengisian KRS dan berkonsultasi dengan dosen pembimbing akademik.", "SISWA", 4));
            all.push((
                "announcement-lecturer",
                "Batas pengisian nilai",
                "Dosen diminta mengisi nilai akhir paling lambat satu pekan setelah ujian.",
                "GURU",
                6,
            ));
        } else {
            all.push(("announcement-fee", "Jadwal pembayaran", "Pembayaran bulan ini dapat dilakukan di tata usaha atau lewat transfer sebelum tanggal jatuh tempo.", "WALI", 5));
            all.push((
                "announcement-meeting",
                "Rapat guru",
                "Rapat evaluasi pembelajaran dilaksanakan Jumat pukul 13.00 di ruang guru.",
                "GURU",
                3,
            ));
            all.push(("announcement-tidy", "Kerja bakti", "Seluruh peserta didik mengikuti kerja bakti hari Sabtu pagi. Bawa alat kebersihan dari rumah.", "SISWA", 2));
        }
        let rows = all
            .into_iter()
            .map(|(slot, title, body, audience, ago)| {
                json!({
                    "id": self.id(slot), "title": title, "body": body, "audience": audience,
                    "pinned": ago == 0,
                    "published_at": at(self.today - Days::new(ago.max(1)), 480),
                    "created_by": self.actor,
                })
            })
            .collect();
        self.add("core_announcements", rows).await?;
        Ok(())
    }
}
