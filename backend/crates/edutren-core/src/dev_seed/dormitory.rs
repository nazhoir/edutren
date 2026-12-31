//! Dormitories, tahfidz, kitab study, permits, health, and wallets of a sample pesantren.

use std::collections::{HashMap, HashSet};

use chrono::Days;
use edutren_shared::AppError;
use serde_json::{Value, json};
use uuid::Uuid;

use super::writer::{Pupil, Seeder, at};
use crate::registry::ScopeType;

const KITABS: [(&str, &str, &str, i32); 5] = [
    (
        "Safinatun Najah",
        "Salim bin Sumair al-Hadhrami",
        "Fikih",
        60,
    ),
    ("Al-Jurumiyyah", "Ibnu Ajurrum", "Nahwu", 48),
    (
        "Ta'limul Muta'allim",
        "Burhanuddin az-Zarnuji",
        "Akhlak",
        90,
    ),
    ("Fathul Qarib", "Ibnu Qasim al-Ghazzi", "Fikih", 220),
    ("Bulughul Maram", "Ibnu Hajar al-Asqalani", "Hadis", 380),
];

/// Short surahs of juz 30 with their number of verses.
const SURAHS: [(&str, i32); 8] = [
    ("An-Naba'", 40),
    ("An-Nazi'at", 46),
    ("'Abasa", 42),
    ("Al-Mutaffifin", 36),
    ("Al-A'la", 19),
    ("Al-Ghasyiyah", 26),
    ("Al-Fajr", 30),
    ("Al-Lail", 21),
];

impl Seeder<'_> {
    pub(super) async fn boarding(
        &mut self,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let start = self.today - Days::new(120);
        let dorm = |girl: bool, second: bool| match (girl, second) {
            (false, false) => "Asrama Abu Bakar",
            (false, true) => "Asrama Umar",
            (true, false) => "Asrama Khadijah",
            (true, true) => "Asrama Aisyah",
        };
        let rows = [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .map(|(girl, second)| {
                let name = dorm(girl, second);
                json!({
                    "id": self.id(&format!("dorm:{name}")), "name": name,
                    "gender": if girl { "PUTRI" } else { "PUTRA" }, "capacity": 24,
                })
            })
            .collect();
        self.add("m_boarding.edu_dormitories", rows).await?;
        let rows = pupils
            .iter()
            .enumerate()
            .map(|(place, pupil)| {
                json!({
                    "id": self.id(&format!("bed:{}", pupil.index)),
                    "dormitory_id": self.id(&format!("dorm:{}", dorm(pupil.girl, place % 4 > 1))),
                    "student_id": pupil.id,
                    "room": format!("Kamar {}", place / 8 + 1),
                    "starts_on": start,
                    "status": "ACTIVE",
                })
            })
            .collect();
        self.add("m_boarding.edu_dorm_placements", rows).await?;
        let notes = [
            "Bersih dan rapi",
            "Lemari perlu dirapikan",
            "Kamar mandi bersih",
            "Jemuran belum diangkat",
        ];
        let mut rows = Vec::new();
        for (index, (girl, second)) in [(false, false), (false, true), (true, false), (true, true)]
            .into_iter()
            .enumerate()
        {
            let name = dorm(girl, second);
            for week in 0..3u64 {
                let slot = format!("inspection:{name}:{week}");
                rows.push(json!({
                    "id": self.id(&slot), "dormitory_id": self.id(&format!("dorm:{name}")),
                    "inspected_on": self.today - Days::new(3 + week * 7),
                    "score": 74 + self.roll(&slot, 23), "inspector_name": "Pengurus asrama (contoh)",
                    "note": notes[(index + week as usize) % notes.len()],
                }));
            }
        }
        self.add("m_boarding.pst_room_inspections", rows).await?;
        let rows = pupils
            .iter()
            .filter(|one| one.index % 5 == 2)
            .enumerate()
            .map(|(place, pupil)| {
                let slot = format!("tahfidz-exam:{}", pupil.index);
                let mark = |part: &str| 70 + self.roll(&format!("{slot}:{part}"), 26);
                // The last two are still to be examined.
                let done = place < 5;
                let marks = [mark("fluency"), mark("tajwid"), mark("fashahah")];
                let total = marks.iter().sum::<u64>() as f64 / 3.0;
                let total = (total * 100.0).round() / 100.0;
                json!({
                    "id": self.id(&slot), "student_id": pupil.id, "juz": 30,
                    "examined_on": if done { self.today - Days::new(4 + place as u64) } else { self.today + Days::new(7) },
                    "fluency_score": done.then_some(marks[0]),
                    "tajwid_score": done.then_some(marks[1]),
                    "fashahah_score": done.then_some(marks[2]),
                    "total_score": done.then_some(total),
                    "result": if !done { "PENDING" } else if total >= 75.0 { "PASSED" } else { "RETRY" },
                    "examiner_employee_id": staff.get(place % 4).copied().flatten(),
                })
            })
            .collect();
        self.add("m_boarding.pst_tahfidz_exams", rows).await?;
        self.study_circles(pupils, staff).await?;
        self.daily_care(pupils).await
    }

    async fn study_circles(
        &mut self,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let start = self.today - Days::new(120);
        let circles = [
            ("Halaqah Al-Fatih", false, "Ba'da Subuh"),
            ("Halaqah Ibnu Katsir", false, "Ba'da Ashar"),
            ("Halaqah Ar-Rahman", true, "Ba'da Subuh"),
            ("Halaqah An-Nur", true, "Ba'da Ashar"),
        ];
        let rows = circles
            .iter()
            .enumerate()
            .map(|(index, (name, _, time))| {
                json!({
                    "id": self.id(&format!("halaqah:{index}")), "name": name,
                    "teacher_employee_id": staff.get(index).copied().flatten(),
                    "schedule_label": time, "status": "ACTIVE",
                })
            })
            .collect();
        self.add("m_boarding.pst_halaqahs", rows).await?;
        let rows = KITABS
            .iter()
            .enumerate()
            .map(|(index, (title, author, fan, pages))| {
                json!({
                    "id": self.id(&format!("kitab:{index}")), "title": title, "author": author,
                    "fan": fan, "total_pages": pages,
                    "level_label": if index < 3 { "Wustha" } else { "Ulya" },
                })
            })
            .collect();
        self.add("m_boarding.pst_kitabs", rows).await?;

        let (mut members, mut logs, mut reading) = (Vec::new(), Vec::new(), Vec::new());
        for (place, pupil) in pupils.iter().enumerate() {
            let circle = usize::from(pupil.girl) * 2 + place % 2;
            let circle_id = self.id(&format!("halaqah:{circle}"));
            members.push(json!({
                "id": self.id(&format!("halaqah-member:{}", pupil.index)),
                "halaqah_id": circle_id, "student_id": pupil.id, "joined_on": start,
            }));
            for step in 0..3 {
                let slot = format!("tahfidz:{}:{step}", pupil.index);
                let (surah, verses) = SURAHS[(pupil.index + step) % SURAHS.len()];
                let from = 1 + step as i32 * 5;
                logs.push(json!({
                    "id": self.id(&slot),
                    "student_id": pupil.id,
                    "surah": surah,
                    "ayah_from": from,
                    "ayah_to": (from + 4).min(verses),
                    "grade": (["A", "A", "B", "B", "C"][self.roll(&slot, 5) as usize]),
                    "note": (self.roll(&slot, 5) == 4).then_some("Perbaiki panjang pendek bacaan"),
                    "recorded_on": self.today - Days::new(1 + step as u64 * 4),
                    "kind": if step == 1 { "MURAJAAH" } else { "ZIYADAH" },
                    "juz": 30,
                    "halaqah_id": circle_id,
                }));
            }
            let kitab = pupil.index % KITABS.len();
            let pages = KITABS[kitab].3;
            let done = pupil.index % 6 == 0;
            let slot = format!("kitab-progress:{}", pupil.index);
            reading.push(json!({
                "id": self.id(&slot),
                "kitab_id": self.id(&format!("kitab:{kitab}")),
                "student_id": pupil.id,
                "current_page": if done { pages } else { 5 + self.roll(&slot, pages as u64 - 10) as i32 },
                "status": if done { "COMPLETED" } else { "LEARNING" },
                "recorded_on": self.today - Days::new(pupil.index as u64 % 9),
            }));
        }
        self.add("m_boarding.pst_halaqah_members", members).await?;
        self.add("m_boarding.edu_tahfidz_logs", logs).await?;
        self.add("m_boarding.pst_kitab_progress", reading).await?;
        Ok(())
    }

    /// Prayers of yesterday, permits, clinic visits, and visits from parents.
    async fn daily_care(&mut self, pupils: &[Pupil]) -> Result<(), AppError> {
        let today = self.today;
        let day = |ago: i64| today - chrono::Duration::days(ago);
        let mut prayers = Vec::new();
        for pupil in pupils {
            for prayer in ["SUBUH", "DZUHUR", "ASHAR", "MAGHRIB", "ISYA"] {
                let slot = format!("prayer:{}:{}:{prayer}", pupil.index, day(1));
                prayers.push(json!({
                    "id": self.id(&slot), "student_id": pupil.id, "prayer_date": day(1),
                    "prayer": prayer,
                    "status": match self.roll(&slot, 24) { 0 => "LATE", 1 => "SICK", 2 => "PERMIT", _ => "PRESENT" },
                }));
            }
        }
        self.add("m_boarding.pst_prayer_attendance", prayers)
            .await?;

        // Pupil, purpose, kind, status, days ago it starts, hours it lasts.
        let permits: [(usize, &str, &str, &str, i64, i64); 7] = [
            (
                2,
                "Membeli perlengkapan belajar",
                "KELUAR",
                "RETURNED",
                9,
                3,
            ),
            (5, "Acara pernikahan kakak", "PULANG", "RETURNED", 16, 48),
            (8, "Kontrol gigi ke puskesmas", "BEROBAT", "APPROVED", 0, 4),
            (
                13,
                "Menjenguk orang tua sakit",
                "PULANG",
                "APPROVED",
                -1,
                48,
            ),
            (19, "Mengurus kartu identitas", "KELUAR", "REQUESTED", -2, 5),
            (
                24,
                "Kunjungan keluarga dari luar kota",
                "KELUAR",
                "REQUESTED",
                -3,
                6,
            ),
            (30, "Jalan-jalan ke pusat kota", "KELUAR", "REJECTED", 6, 4),
        ];
        let rows: Vec<Value> = permits
            .iter()
            .filter_map(|(index, purpose, kind, status, ago, hours)| {
                let pupil = pupils.get(*index)?;
                let end = 480 + hours * 60;
                let slot = format!("permit:{index}");
                Some(json!({
                    "id": self.id(&slot), "student_id": pupil.id, "purpose": purpose, "kind": kind,
                    "status": status, "starts_at": at(day(*ago), 480),
                    "ends_at": at(day(*ago - end / 1440), end % 1440),
                    "qr_token": self.id(&format!("{slot}:qr")).simple().to_string(),
                }))
            })
            .collect();
        self.add("m_boarding.edu_leave_permits", rows).await?;

        let visits: [(usize, &str, &str, bool, i64); 6] = [
            (
                1,
                "Demam dan pusing",
                "Istirahat dan obat penurun panas",
                false,
                2,
            ),
            (6, "Batuk pilek", "Obat batuk dan vitamin", false, 5),
            (11, "Sakit perut", "Oralit dan istirahat di UKS", false, 8),
            (
                17,
                "Terkilir saat olahraga",
                "Kompres dingin, dirujuk ke puskesmas",
                true,
                11,
            ),
            (
                22,
                "Gatal pada kulit",
                "Salep kulit dan edukasi kebersihan",
                false,
                15,
            ),
            (28, "Sakit gigi", "Dirujuk ke dokter gigi", true, 20),
        ];
        let rows = visits
            .iter()
            .filter_map(|(index, complaint, treatment, referred, ago)| {
                Some(json!({
                    "id": self.id(&format!("clinic:{index}")),
                    "student_id": pupils.get(*index)?.id, "complaint": complaint,
                    "treatment": treatment, "referred": referred,
                    "visited_at": at(day(*ago), 540 + *index as i64 * 7),
                }))
            })
            .collect();
        self.add("m_boarding.edu_health_visits", rows).await?;

        let rows = [
            (3usize, "DONE", 7i64),
            (9, "DONE", 7),
            (15, "BOOKED", -3),
            (21, "BOOKED", -3),
            (27, "CANCELLED", 0),
        ]
        .into_iter()
        .filter_map(|(index, status, ago)| {
            Some(json!({
                "id": self.id(&format!("visit:{index}")),
                "student_id": pupils.get(index)?.id,
                "visitor_name": format!("Orang tua {}", pupils.get(index)?.full_name),
                "visit_date": day(ago), "slot_label": "Ahad 08.00-11.00", "status": status,
            }))
        })
        .collect();
        self.add("m_boarding.pst_visits", rows).await?;
        Ok(())
    }

    /// Spending wallets with a history that adds up to their balance, and a few savings goals.
    pub(super) async fn wallets(&mut self, pupils: &[Pupil]) -> Result<(), AppError> {
        const THOUSAND: i64 = 100_000;
        let mut wallets = Vec::new();
        let mut moves = Vec::new();
        let mut savings = Vec::new();
        for pupil in pupils {
            let wallet = self.id(&format!("wallet:{}", pupil.index));
            let topup =
                (10 + self.roll(&format!("topup:{}", pupil.index), 9) as i64) * 10 * THOUSAND;
            let snack = (5 + self.roll(&format!("snack:{}", pupil.index), 16) as i64) * THOUSAND;
            let shop = (10 + self.roll(&format!("shop:{}", pupil.index), 21) as i64) * THOUSAND;
            let saved = if pupil.index % 5 == 0 {
                25 * THOUSAND
            } else {
                0
            };
            wallets.push(json!({
                "id": wallet,
                "person_id": pupil.person_id,
                "person_type": "STUDENT",
                "balance_minor": topup - snack - shop - saved,
                "daily_limit_minor": 50 * THOUSAND,
                "status": if pupil.index == 17 { "FROZEN" } else { "ACTIVE" },
            }));
            let steps = [
                ("TOPUP", topup, "Setoran tunai di tata usaha", 12u64),
                ("DEBIT", shop, "Belanja koperasi", 6),
                ("DEBIT", snack, "Jajan kantin", 2),
                ("DEBIT", saved, "Setoran tabungan", 1),
            ];
            for (step, (kind, amount, reference, ago)) in steps.into_iter().enumerate() {
                if amount > 0 {
                    moves.push((
                        wallet,
                        json!({
                            "id": self.id(&format!("wallet-move:{}:{step}", pupil.index)),
                            "wallet_id": wallet, "tx_type": kind, "amount_minor": amount,
                            "reference": reference, "actor_user_id": self.actor,
                            "institution_id": self.institution_id,
                            "created_at": at(self.today - Days::new(ago), 600 + pupil.index as i64),
                        }),
                    ));
                }
            }
            if saved > 0 {
                savings.push((wallet, json!({
                    "id": self.id(&format!("saving:{}", pupil.index)), "wallet_id": wallet,
                    "name": if pupil.index % 2 == 0 { "Tabungan kitab" } else { "Tabungan ziarah" },
                    "target_minor": 300 * THOUSAND, "saved_minor": saved,
                })));
            }
        }
        // Institutions of a foundation share its wallets, as `AuthContext::shared_scope` does.
        let owner = self
            .foundation_id
            .map_or((self.scope_type, self.scope_id), |id| {
                (ScopeType::Foundation, id)
            });
        let added = self
            .insert_in(owner, "m_wallet.mod_wallets", wallets)
            .await?;
        self.summary.other_records += added.len();
        let new = |rows: Vec<(Uuid, Value)>| {
            rows.into_iter()
                .filter(|(id, _)| added.contains(id))
                .map(|row| row.1)
                .collect()
        };
        let (moves, savings) = (new(moves), new(savings));
        self.add("m_wallet.mod_wallet_transactions", moves).await?;
        self.add("m_wallet.mod_savings", savings).await?;
        self.mandates(pupils, &added).await
    }

    /// Most parents let the wallet pay school bills up to a monthly limit; the other wallets show
    /// what the cashier sees without one.
    async fn mandates(
        &mut self,
        pupils: &[Pupil],
        wallets: &HashSet<Uuid>,
    ) -> Result<(), AppError> {
        let persons: Vec<Uuid> = pupils.iter().map(|pupil| pupil.person_id).collect();
        let guardians: HashMap<Uuid, Uuid> = sqlx::query_as::<_, (Uuid, Uuid)>(
            "SELECT DISTINCT ON (student_person_id) student_person_id, guardian_person_id
             FROM core_guardianships WHERE student_person_id = ANY($1)
             ORDER BY student_person_id, is_primary DESC, guardian_person_id",
        )
        .bind(&persons)
        .fetch_all(&mut *self.tx)
        .await?
        .into_iter()
        .collect();
        let rows = pupils
            .iter()
            .filter(|pupil| pupil.index % 4 != 3)
            .filter_map(|pupil| {
                let wallet = self.id(&format!("wallet:{}", pupil.index));
                let guardian = guardians.get(&pupil.person_id)?;
                wallets.contains(&wallet).then(|| {
                    json!({
                        "id": self.id(&format!("mandate:{}", pupil.index)),
                        "wallet_id": wallet,
                        "guardian_person_id": guardian,
                        "period_limit_minor": 50_000_000,
                    })
                })
            })
            .collect();
        self.add("m_wallet.mod_wallet_mandates", rows).await?;
        Ok(())
    }
}
