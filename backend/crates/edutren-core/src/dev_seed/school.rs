//! School year, classes, timetable, and marks of schools, pesantren, and courses.

use std::collections::HashMap;

use chrono::{Datelike, Days, NaiveDate};
use edutren_shared::AppError;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    Term,
    plan::{self, BLOCKS, SPECIALIZATIONS, School, Stage},
    scoped_uuid,
    writer::{Pupil, Seeder, Semester, holidays},
};
use crate::registry::ScopeType;

impl Seeder<'_> {
    /// The running school year and semester. An institution under a foundation uses the
    /// foundation's (K-61), unless it already has its own from before.
    pub(super) async fn school_year(&mut self) -> Result<Option<Semester>, AppError> {
        let own = (self.scope_type, self.scope_id);
        let has_own: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_academic.edu_academic_periods
              WHERE scope_type = $1 AND scope_id = $2)",
        )
        .bind(own.0.as_str())
        .bind(own.1)
        .fetch_one(&mut *self.tx)
        .await?;
        let basics = match self.foundation_id {
            Some(foundation) if !has_own => (ScopeType::Foundation, foundation),
            _ => own,
        };
        let id = |slot: String| scoped_uuid(basics.1, &slot);
        let term = Term::on(self.today);
        let next = Term::on(term.year_end + Days::new(1));
        let before = term.previous();
        let year = |term: &Term, status: &str| {
            json!({
                "id": id(format!("ay-{}", term.year_name)),
                "name": term.year_name,
                "starts_on": term.year_start,
                "ends_on": term.year_end,
                "status": status,
            })
        };
        let mut years = vec![year(&term, "ACTIVE"), year(&next, "PLANNED")];
        // A campus also shows the results of the semester before this one.
        let campus = self.stage == Stage::Higher && own.0 == ScopeType::Institution;
        if campus && before.year_name != term.year_name {
            years.push(year(&before, "ARCHIVED"));
        }
        let added = self
            .insert_in(basics, "m_academic.edu_academic_years", years)
            .await?
            .len();
        self.summary.other_records += added;

        let year_ids: HashMap<String, Uuid> = sqlx::query_as(
            "SELECT name::text, id FROM m_academic.edu_academic_years
             WHERE scope_type = $1 AND scope_id = $2",
        )
        .bind(basics.0.as_str())
        .bind(basics.1)
        .fetch_all(&mut *self.tx)
        .await?
        .into_iter()
        .collect();
        let period = |term: &Term, is_active: bool| {
            json!({
                "id": id(format!("period-{}", term.period_name)),
                "name": term.period_name,
                "starts_on": term.starts_on,
                "ends_on": term.ends_on,
                "is_active": is_active,
                "academic_year_id": year_ids.get(&term.year_name),
                "semester": term.semester,
            })
        };
        let mut periods = vec![period(&term, true)];
        if campus {
            periods.push(period(&before, false));
        }
        self.summary.academic_periods += self
            .insert_in(basics, "m_academic.edu_academic_periods", periods)
            .await?
            .len();

        let current: Option<(Uuid, String, NaiveDate, NaiveDate)> = sqlx::query_as(
            "SELECT id, name::text, starts_on, ends_on FROM m_academic.edu_academic_periods
             WHERE scope_type = $1 AND scope_id = $2 AND (name = $3 OR is_active)
             ORDER BY (name = $3) DESC LIMIT 1",
        )
        .bind(basics.0.as_str())
        .bind(basics.1)
        .bind(&term.period_name)
        .fetch_optional(&mut *self.tx)
        .await?;
        let events = calendar(term.first_year(), campus)
            .into_iter()
            .map(|(title, kind, from, to, audience)| {
                json!({
                    "id": id(format!("event-{title}-{from}")),
                    "title": title, "kind": kind, "starts_on": from, "ends_on": to,
                    "audience": audience, "is_effective_day": kind != "LIBUR",
                })
            })
            .collect();
        let added = self
            .insert_in(basics, "m_academic.edu_calendar_events", events)
            .await?
            .len();
        self.summary.other_records += added;
        Ok(current.map(|(id, name, starts_on, ends_on)| Semester {
            id,
            name,
            starts_on,
            ends_on,
            basics,
            next_year_id: year_ids.get(&next.year_name).copied(),
        }))
    }

    pub(super) async fn classes(
        &mut self,
        semester: &Semester,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let school = School::plan(self.stage, &self.sub_type);
        let basics = semester.basics;
        let level_id = |name: &str| {
            // "X" had this slot before other grades were added.
            let slot = if name == "X" {
                "grade-level".into()
            } else {
                format!("grade-level:{name}")
            };
            scoped_uuid(basics.1, &slot)
        };
        let ours: Vec<Uuid> = plan::known_levels().into_iter().map(level_id).collect();
        let theirs: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_academic.edu_grade_levels
              WHERE scope_type = $1 AND scope_id = $2 AND id <> ALL($3))",
        )
        .bind(basics.0.as_str())
        .bind(basics.1)
        .bind(&ours)
        .fetch_one(&mut *self.tx)
        .await?;
        if theirs {
            // The grades were set up by hand; the classes are left to their owner.
            return Ok(());
        }
        let rows = school
            .levels
            .iter()
            .map(|level| {
                json!({ "id": level_id(level.name), "name": level.name, "sequence": level.sequence })
            })
            .collect();
        let added = self
            .insert_in(basics, "m_academic.edu_grade_levels", rows)
            .await?
            .len();
        self.summary.other_records += added;
        let program_id = |code: &str| scoped_uuid(basics.1, &format!("specialization:{code}"));
        if self.stage == Stage::Vocational {
            let rows = SPECIALIZATIONS
                .iter()
                .map(|(code, name)| json!({ "id": program_id(code), "code": code, "name": name }))
                .collect();
            let added = self
                .insert_in(basics, "m_academic.edu_specializations", rows)
                .await?
                .len();
            self.summary.other_records += added;
        }

        let class_ids: Vec<Uuid> = school
            .classes
            .iter()
            .map(|class| self.id(&format!("class:{}:{}", semester.name, class.name)))
            .collect();
        let teacher = |index: usize| staff.get(index).copied().flatten();
        let rows = school
            .classes
            .iter()
            .enumerate()
            .map(|(index, class)| {
                json!({
                    "id": class_ids[index],
                    "period_id": semester.id,
                    "grade_level_id": level_id(school.levels[class.level].name),
                    "name": class.name,
                    "group_type": "PRIMARY_HOMEROOM",
                    "specialization_id": class.specialization.map(|i| program_id(SPECIALIZATIONS[i].0)),
                    "homeroom_employee_id": teacher(school.homeroom[index]),
                    "quota": if self.stage == Stage::Early { 15 } else { 32 },
                })
            })
            .collect();
        self.summary.classes += self
            .insert("m_academic.edu_study_groups", rows)
            .await?
            .len();
        let rows = pupils
            .iter()
            .map(|pupil| {
                let class = class_ids[school.class_of(pupil.index)];
                json!({
                    "id": self.id(&format!("member:{class}:stu-{}", pupil.index + 1)),
                    "study_group_id": class,
                    "student_id": pupil.id,
                    "primary_period_id": semester.id,
                    "joined_on": semester.starts_on,
                })
            })
            .collect();
        self.add("m_academic.edu_study_group_memberships", rows)
            .await?;
        self.rooms(&school).await?;
        self.lessons(&school, semester, &class_ids, staff).await?;
        if self.stage != Stage::Early {
            self.marks(&school, semester, &class_ids, pupils).await?;
            let levels: Vec<Uuid> = school.levels.iter().map(|one| level_id(one.name)).collect();
            self.objectives(&school, &levels, staff).await?;
            if self.near_end(semester) {
                self.cocurricular(semester, pupils).await?;
            }
        }
        Ok(())
    }

    async fn rooms(&mut self, school: &School) -> Result<(), AppError> {
        let mut rooms: Vec<(String, String, &str, i32)> = school
            .classes
            .iter()
            .map(|class| {
                (
                    format!("R-{}", class.name),
                    format!("Ruang {}", class.name),
                    "KELAS",
                    32,
                )
            })
            .collect();
        rooms.push(("AULA".into(), "Aula serbaguna".into(), "AULA", 200));
        rooms.push(("MSJ".into(), "Masjid".into(), "MASJID", 300));
        if self.stage != Stage::Early {
            rooms.push(("LAB-KOM".into(), "Laboratorium komputer".into(), "LAB", 30));
            rooms.push(("PERPUS".into(), "Perpustakaan".into(), "PERPUSTAKAAN", 40));
            rooms.push(("LAP".into(), "Lapangan olahraga".into(), "LAPANGAN", 100));
        }
        let rows = rooms
            .into_iter()
            .map(|(code, name, kind, capacity)| {
                json!({
                    "id": self.id(&format!("room:{code}")), "code": code, "name": name,
                    "kind": kind, "capacity": capacity, "building": "Gedung utama", "status": "ACTIVE",
                })
            })
            .collect();
        self.add("m_academic.edu_rooms", rows).await?;
        Ok(())
    }

    async fn lessons(
        &mut self,
        school: &School,
        semester: &Semester,
        class_ids: &[Uuid],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let has_slots: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM m_academic.edu_time_slots
              WHERE scope_type = $1 AND scope_id = $2)",
        )
        .bind(self.scope_type.as_str())
        .bind(self.scope_id)
        .fetch_one(&mut *self.tx)
        .await?;
        if !has_slots {
            let mut slots = Vec::new();
            for (index, (from, to)) in BLOCKS.into_iter().enumerate() {
                let half = (from + to) / 2;
                slots.push((format!("Jam ke-{}", index * 2 + 1), from, half, "PELAJARAN"));
                slots.push((format!("Jam ke-{}", index * 2 + 2), half, to, "PELAJARAN"));
            }
            slots.push(("Istirahat".into(), BLOCKS[1].1, BLOCKS[2].0, "ISTIRAHAT"));
            slots.sort_by_key(|slot| slot.1);
            let rows = slots
                .into_iter()
                .enumerate()
                .map(|(index, (label, from, to, kind))| {
                    json!({
                        "id": self.id(&format!("slot:{index}")), "sequence": index + 1,
                        "label": label, "day_group": "REGULER", "starts_minute": from,
                        "ends_minute": to, "kind": kind,
                    })
                })
                .collect();
            self.add("m_academic.edu_time_slots", rows).await?;
        }

        let rows = school
            .subjects
            .iter()
            .map(|subject| {
                let national = subject.national;
                json!({
                    "id": self.id(&format!("subject:{}", subject.code)),
                    "code": subject.code,
                    "name": subject.name,
                    "category": subject.category,
                    "weekly_hours": national.map_or(
                        subject.blocks.iter().max().copied().unwrap_or(0) as i32 * 2,
                        |row| row.weekly_hours,
                    ),
                    "framework_type": national.map_or("CUSTOM", |row| row.framework.as_str()),
                    "stage": national.map(|row| &row.stage),
                    "cluster": national.map(|row| &row.cluster),
                    "subject_group": national.map(|row| &row.group),
                    "phases": national.map(|row| row.phases.join(",")),
                    "grade_hours": national.map_or_else(|| json!({}), |row| json!(row.grade_hours)),
                    "catalog_key": national.map(|row| &row.key),
                    "shown_in": "ALL",
                    "status": "ACTIVE",
                })
            })
            .collect();
        self.add("m_academic.edu_subjects", rows).await?;
        let codes: Vec<&str> = school
            .subjects
            .iter()
            .map(|row| row.code.as_str())
            .collect();
        let subject_ids: HashMap<String, Uuid> = sqlx::query_as(
            "SELECT code::text, id FROM m_academic.edu_subjects
             WHERE scope_type = $1 AND scope_id = $2 AND code = ANY($3)",
        )
        .bind(self.scope_type.as_str())
        .bind(self.scope_id)
        .bind(&codes)
        .fetch_all(&mut *self.tx)
        .await?
        .into_iter()
        .collect();

        let scope_id = self.scope_id;
        let assignment = |class: usize, subject: usize| {
            scoped_uuid(
                scope_id,
                &format!("teaching:{}:{subject}", class_ids[class]),
            )
        };
        let mut teaching = Vec::new();
        for (class, class_id) in class_ids.iter().enumerate() {
            for (index, subject) in school.subjects.iter().enumerate() {
                let who = staff.get(school.taught_by[class][index]).copied().flatten();
                let (Some(who), true) = (who, subject.blocks[class] > 0) else {
                    continue;
                };
                teaching.push(json!({
                    "id": assignment(class, index),
                    "period_id": semester.id,
                    "employee_id": who,
                    "subject_id": subject_ids.get(&subject.code),
                    "study_group_id": class_id,
                    "weekly_hours": subject.blocks[class] * 2,
                    "status": "ACTIVE",
                }));
            }
        }
        self.add("m_academic.edu_teaching_assignments", teaching)
            .await?;
        let rows: Vec<Value> = school
            .lessons()
            .into_iter()
            .filter_map(|one| {
                let subject = &school.subjects[one.subject];
                let who = staff.get(one.teacher).copied().flatten()?;
                let (from, to) = BLOCKS[one.block];
                let class = class_ids[one.class];
                Some(json!({
                    "id": self.id(&format!("lesson:{class}:{}:{}", one.day, one.block)),
                    "period_id": semester.id,
                    "study_group_id": class,
                    "subject": subject.name.chars().take(80).collect::<String>(),
                    "subject_id": subject_ids.get(&subject.code),
                    "employee_id": who,
                    "assignment_id": assignment(one.class, one.subject),
                    "day_of_week": one.day + 1,
                    "starts_minute": from,
                    "ends_minute": to,
                    "room": format!("Ruang {}", school.classes[one.class].name),
                }))
            })
            .collect();
        self.summary.lessons += self.insert("m_academic.edu_schedules", rows).await?.len();
        Ok(())
    }

    /// Learning objectives of the national subjects, two for each grade that has the subject.
    async fn objectives(
        &mut self,
        school: &School,
        levels: &[Uuid],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let mut rows = Vec::new();
        for (index, subject) in school.subjects.iter().enumerate() {
            if subject.national.is_none() {
                continue;
            }
            for (level, level_id) in levels.iter().enumerate() {
                let class = school
                    .classes
                    .iter()
                    .enumerate()
                    .position(|(i, class)| class.level == level && subject.blocks[i] > 0);
                let (Some(class), Some(phase)) = (class, phase(school.levels[level].name)) else {
                    continue;
                };
                for (place, text) in objectives_of(&subject.name).into_iter().enumerate() {
                    rows.push(json!({
                        "id": self.id(&format!("objective:{}:{level_id}:{place}", subject.code)),
                        "subject": subject.name.chars().take(80).collect::<String>(),
                        "grade_level_id": level_id, "phase": phase,
                        "code": format!("TP-{}", place + 1), "description": text,
                        "sequence": place + 1,
                        "created_by_employee_id": staff
                            .get(school.taught_by[class][index]).copied().flatten(),
                    }));
                }
            }
        }
        self.add("m_academic.grd_learning_objectives", rows).await?;
        Ok(())
    }

    /// Two profile dimensions of one theme, for schools with the national curriculum.
    async fn cocurricular(
        &mut self,
        semester: &Semester,
        pupils: &[Pupil],
    ) -> Result<(), AppError> {
        if !matches!(
            self.stage,
            Stage::Primary | Stage::Junior | Stage::Senior | Stage::Vocational
        ) {
            return Ok(());
        }
        let mut rows = Vec::new();
        for pupil in pupils {
            for (dimension, note) in [
                ("KOLABORASI", "Bekerja sama dalam mengolah sampah kelas"),
                ("KREATIVITAS", "Membuat karya dari bahan bekas"),
            ] {
                let slot = format!("cocurricular:{}:{dimension}:{}", semester.id, pupil.index);
                rows.push(json!({
                    "id": self.id(&slot), "student_id": pupil.id, "period_id": semester.id,
                    "theme": "Gaya hidup berkelanjutan", "dimension": dimension,
                    "level": (["MB", "BSH", "BSH", "BSH", "SB", "SB"][self.roll(&slot, 6) as usize]),
                    "note": note,
                }));
            }
        }
        self.add("m_academic.rpt_cocurricular", rows).await?;
        Ok(())
    }

    /// Finished assessments with a mark for everyone; the exam once the semester nears its end.
    async fn marks(
        &mut self,
        school: &School,
        semester: &Semester,
        class_ids: &[Uuid],
        pupils: &[Pupil],
    ) -> Result<(), AppError> {
        let near_end = self.near_end(semester);
        let odd = semester.starts_on.month() >= 7;
        let exam = if odd {
            ("Sumatif Akhir Semester", "SAS")
        } else {
            ("Sumatif Akhir Tahun", "SAT")
        };
        let mut tests = vec![
            ("Tugas 1", "FORMATIF", 0, 35),
            ("Sumatif Bab 1", "SUMATIF_LM", 60, 24),
        ];
        if near_end {
            tests.push((exam.0, exam.1, 40, 5));
        }
        let mut components = Vec::new();
        let mut scores = Vec::new();
        for (class, class_id) in class_ids.iter().enumerate() {
            for subject in school.subjects.iter().filter(|row| row.blocks[class] > 0) {
                for (name, kind, weight, ago) in &tests {
                    let slot = format!("test:{class_id}:{}:{name}", subject.code);
                    let id = self.id(&slot);
                    components.push(json!({
                        "id": id,
                        "study_group_id": class_id,
                        "subject": subject.name.chars().take(80).collect::<String>(),
                        "name": name,
                        "kind": kind,
                        "weight_pct": weight,
                        "weight_basis": "KIND",
                        "kktp": 75,
                        "remedial_policy": "HIGHEST",
                        "assessed_on": self.ago(semester, *ago),
                    }));
                    for pupil in pupils
                        .iter()
                        .filter(|one| school.class_of(one.index) == class)
                    {
                        // Each pupil has a level of their own, so report cards differ.
                        let level = 72 + self.roll(&format!("level:{}", pupil.index), 18);
                        let score = (level + self.roll(&format!("{slot}:{}", pupil.index), 15))
                            .saturating_sub(4)
                            .min(100);
                        scores.push((
                            id,
                            json!({
                                "id": self.id(&format!("score:{id}:{}", pupil.index)),
                                "component_id": id,
                                "student_id": pupil.id,
                                "score": score,
                                "status": "FINAL",
                            }),
                        ));
                    }
                }
            }
        }
        let added = self.add("m_academic.grd_components", components).await?;
        let rows = scores
            .into_iter()
            .filter(|(id, _)| added.contains(id))
            .map(|row| row.1)
            .collect();
        self.add("m_academic.grd_scores", rows).await?;
        Ok(())
    }
}

/// Phase of a grade written in Roman numerals.
fn phase(grade: &str) -> Option<&'static str> {
    Some(match grade {
        "I" | "II" => "A",
        "III" | "IV" => "B",
        "V" | "VI" => "C",
        "VII" | "VIII" | "IX" => "D",
        "X" => "E",
        "XI" | "XII" => "F",
        _ => return None,
    })
}

fn objectives_of(subject: &str) -> [String; 2] {
    let known = [
        (
            "Bahasa Indonesia",
            [
                "Menemukan gagasan utama dan informasi penting dari teks yang dibaca",
                "Menulis teks dengan susunan yang runtut dan ejaan yang benar",
            ],
        ),
        (
            "Matematika",
            [
                "Menyelesaikan masalah sehari-hari dengan operasi hitung yang tepat",
                "Membaca dan menyajikan data dalam tabel dan diagram",
            ],
        ),
        (
            "Bahasa Inggris",
            [
                "Memperkenalkan diri dan bertanya jawab dengan kalimat sederhana",
                "Memahami isi teks pendek dan menjawab pertanyaan tentangnya",
            ],
        ),
        (
            "Pendidikan Jasmani",
            [
                "Mempraktikkan gerak dasar permainan bola dengan benar",
                "Menerapkan pola hidup sehat dan aman saat berolahraga",
            ],
        ),
        (
            "Pancasila",
            [
                "Menjelaskan makna sila Pancasila dalam kehidupan sehari-hari",
                "Menunjukkan sikap menghargai perbedaan di sekolah",
            ],
        ),
        (
            "Informatika",
            [
                "Menggunakan perangkat dan aplikasi secara aman dan bertanggung jawab",
                "Menyusun langkah penyelesaian masalah secara runtut",
            ],
        ),
    ];
    match known.iter().find(|one| subject.contains(one.0)) {
        Some((_, texts)) => texts.map(str::to_owned),
        None => [
            format!("Menjelaskan konsep dasar {subject} dengan bahasa sendiri"),
            format!("Menerapkan {subject} pada contoh di lingkungan sekitar"),
        ],
    }
}

type Event = (
    &'static str,
    &'static str,
    NaiveDate,
    NaiveDate,
    &'static str,
);

/// School calendar of the year that began in `year`.
fn calendar(year: i32, campus: bool) -> Vec<Event> {
    let on = |year, month, day| NaiveDate::from_ymd_opt(year, month, day).unwrap_or_default();
    let next = year + 1;
    let mut all: Vec<Event> = holidays(year)
        .into_iter()
        .map(|(title, from, to)| (title, "LIBUR", from, to, "SEMUA"))
        .collect();
    all.extend(if campus {
        vec![
            (
                "Pengisian KRS semester ganjil",
                "KEGIATAN",
                on(year, 8, 3),
                on(year, 8, 14),
                "SISWA",
            ),
            (
                "Pengenalan kehidupan kampus",
                "MPLS",
                on(year, 8, 18),
                on(year, 8, 21),
                "SISWA",
            ),
            (
                "Ujian tengah semester ganjil",
                "UJIAN",
                on(year, 10, 12),
                on(year, 10, 23),
                "SEMUA",
            ),
            (
                "Ujian akhir semester ganjil",
                "UJIAN",
                on(year, 12, 7),
                on(year, 12, 18),
                "SEMUA",
            ),
            (
                "Pengisian KRS semester genap",
                "KEGIATAN",
                on(next, 1, 18),
                on(next, 1, 29),
                "SISWA",
            ),
            (
                "Ujian tengah semester genap",
                "UJIAN",
                on(next, 4, 5),
                on(next, 4, 16),
                "SEMUA",
            ),
            (
                "Ujian akhir semester genap",
                "UJIAN",
                on(next, 6, 7),
                on(next, 6, 18),
                "SEMUA",
            ),
        ]
    } else {
        vec![
            (
                "Masa pengenalan lingkungan sekolah",
                "MPLS",
                on(year, 7, 13),
                on(year, 7, 15),
                "SISWA",
            ),
            (
                "Rapat orang tua dan wali",
                "RAPAT",
                on(year, 8, 8),
                on(year, 8, 8),
                "WALI",
            ),
            (
                "Asesmen tengah semester ganjil",
                "UJIAN",
                on(year, 9, 21),
                on(year, 9, 26),
                "SEMUA",
            ),
            (
                "Pekan olahraga dan seni",
                "KEGIATAN",
                on(year, 10, 26),
                on(year, 10, 30),
                "SEMUA",
            ),
            (
                "Asesmen akhir semester ganjil",
                "UJIAN",
                on(year, 12, 1),
                on(year, 12, 11),
                "SEMUA",
            ),
            (
                "Pembagian rapor semester ganjil",
                "RAPOR",
                on(year, 12, 18),
                on(year, 12, 18),
                "WALI",
            ),
            (
                "Rapat evaluasi guru",
                "RAPAT",
                on(next, 1, 9),
                on(next, 1, 9),
                "GURU",
            ),
            (
                "Asesmen tengah semester genap",
                "UJIAN",
                on(next, 3, 8),
                on(next, 3, 13),
                "SEMUA",
            ),
            (
                "Asesmen akhir tahun",
                "UJIAN",
                on(next, 6, 2),
                on(next, 6, 11),
                "SEMUA",
            ),
            (
                "Pembagian rapor semester genap",
                "RAPOR",
                on(next, 6, 18),
                on(next, 6, 18),
                "WALI",
            ),
        ]
    });
    all
}
