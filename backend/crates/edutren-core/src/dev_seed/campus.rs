//! Study programs, courses, class offerings, study plans, and grades of a sample campus.

use std::collections::{BTreeMap, HashMap};

use chrono::Datelike;
use edutren_shared::AppError;
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    Term,
    plan::{BLOCKS, LEARNERS, Lesson, timetable},
    writer::{Pupil, Seeder, Semester},
};

#[derive(Debug, Clone)]
pub(super) struct Program {
    pub id: Uuid,
    pub code: &'static str,
    courses: &'static [&'static str; 16],
}

#[derive(Debug, Clone)]
pub(super) struct Campus {
    pub programs: Vec<Program>,
}

impl Campus {
    /// Twelve students per program.
    pub(super) fn program(index: usize) -> usize {
        index * PROGRAMS / LEARNERS
    }

    /// 0 for first-year students, 1 for second-year ones; half of each program.
    pub(super) fn cohort(index: usize) -> i32 {
        i32::from(index % 12 >= 6)
    }
}

const PROGRAMS: usize = 3;
/// Four courses of the program and a general one each semester.
const PER_SEMESTER: usize = 5;
const CREDITS: [i32; PER_SEMESTER] = [3, 4, 3, 3, 2];

const GENERAL: [&str; 4] = [
    "Pendidikan Agama",
    "Pancasila",
    "Bahasa Indonesia",
    "Kewirausahaan",
];

/// Four courses a semester for four semesters. The first two of a semester need the ones at the
/// same place in the semester before.
const INFORMATICS: [&str; 16] = [
    "Dasar Pemrograman",
    "Kalkulus I",
    "Pengantar Teknologi Informasi",
    "Logika Informatika",
    "Struktur Data",
    "Kalkulus II",
    "Sistem Digital",
    "Statistika",
    "Algoritma Lanjut",
    "Aljabar Linear",
    "Basis Data",
    "Organisasi Komputer",
    "Pemrograman Web",
    "Metode Numerik",
    "Jaringan Komputer",
    "Sistem Operasi",
];
const INFORMATION_SYSTEMS: [&str; 16] = [
    "Algoritma dan Pemrograman",
    "Konsep Sistem Informasi",
    "Matematika Diskrit",
    "Pengantar Bisnis",
    "Pemrograman Berorientasi Objek",
    "Analisis Proses Bisnis",
    "Statistika Bisnis",
    "Perilaku Organisasi",
    "Pemrograman Web Dasar",
    "Analisis dan Perancangan Sistem",
    "Sistem Basis Data",
    "Akuntansi Dasar",
    "Pemrograman Web Lanjut",
    "Manajemen Proyek TI",
    "Desain Antarmuka",
    "Tata Kelola TI",
];
const MANAGEMENT: [&str; 16] = [
    "Pengantar Manajemen",
    "Matematika Ekonomi",
    "Pengantar Akuntansi",
    "Ekonomi Mikro",
    "Manajemen Pemasaran",
    "Statistika Ekonomi",
    "Akuntansi Biaya",
    "Ekonomi Makro",
    "Riset Pemasaran",
    "Metode Kuantitatif",
    "Manajemen Keuangan",
    "Manajemen SDM",
    "Strategi Pemasaran",
    "Metodologi Penelitian",
    "Penganggaran",
    "Komunikasi Bisnis",
];
const ACCOUNTING: [&str; 16] = [
    "Pengantar Akuntansi",
    "Matematika Keuangan",
    "Pengantar Bisnis",
    "Aplikasi Perkantoran",
    "Akuntansi Keuangan Menengah",
    "Statistika Terapan",
    "Perpajakan",
    "Sistem Informasi Akuntansi",
    "Akuntansi Keuangan Lanjut",
    "Analisis Laporan Keuangan",
    "Akuntansi Biaya",
    "Komputer Akuntansi",
    "Praktik Audit",
    "Manajemen Keuangan",
    "Praktik Perpajakan",
    "Etika Profesi",
];
const FIQH: [&str; 16] = [
    "Ushul Fikih I",
    "Nahwu I",
    "Ulumul Qur'an",
    "Tarikh Tasyri",
    "Ushul Fikih II",
    "Nahwu II",
    "Ulumul Hadis",
    "Fikih Ibadah",
    "Qawaid Fiqhiyyah",
    "Balaghah",
    "Tafsir Ahkam",
    "Fikih Muamalah",
    "Maqashid Syariah",
    "Qiraatul Kutub",
    "Hadis Ahkam",
    "Fikih Munakahat",
];

type ProgramRow = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static [&'static str; 16],
);

/// Faculties (code, name), and programs as faculty code, code, name, level, courses.
fn structure(sub_type: &str) -> (Vec<(&'static str, &'static str)>, [ProgramRow; PROGRAMS]) {
    match sub_type {
        "POLITEKNIK" => (
            vec![
                ("JTI", "Jurusan Teknologi Informasi"),
                ("JAK", "Jurusan Akuntansi"),
            ],
            [
                (
                    "JTI",
                    "TRPL",
                    "Teknologi Rekayasa Perangkat Lunak",
                    "D4",
                    &INFORMATICS,
                ),
                (
                    "JTI",
                    "MI",
                    "Manajemen Informatika",
                    "D3",
                    &INFORMATION_SYSTEMS,
                ),
                ("JAK", "AK", "Akuntansi", "D3", &ACCOUNTING),
            ],
        ),
        "AKADEMI" => (
            vec![("AKD", "Bidang Akademik")],
            [
                (
                    "AKD",
                    "MI",
                    "Manajemen Informatika",
                    "D3",
                    &INFORMATION_SYSTEMS,
                ),
                ("AKD", "AK", "Akuntansi", "D3", &ACCOUNTING),
                ("AKD", "MP", "Manajemen Pemasaran", "D3", &MANAGEMENT),
            ],
        ),
        "MAHAD_ALY" => (
            vec![("SYR", "Syariah"), ("USH", "Ushuluddin")],
            [
                ("SYR", "FUF", "Fikih dan Ushul Fikih", "MAHAD_ALY", &FIQH),
                ("SYR", "FKK", "Fikih Kontemporer", "MAHAD_ALY", &FIQH),
                ("USH", "THD", "Tafsir dan Hadis", "MAHAD_ALY", &FIQH),
            ],
        ),
        _ => (
            vec![
                ("FTI", "Fakultas Teknologi Informasi"),
                ("FEB", "Fakultas Ekonomi dan Bisnis"),
            ],
            [
                ("FTI", "TI", "Teknik Informatika", "S1", &INFORMATICS),
                ("FTI", "SI", "Sistem Informasi", "S1", &INFORMATION_SYSTEMS),
                ("FEB", "MN", "Manajemen", "S1", &MANAGEMENT),
            ],
        ),
    }
}

/// Letter and points of a mark on the scale of the marks screen.
fn letter(score: u64) -> (&'static str, f64) {
    match score {
        85.. => ("A", 4.0),
        75.. => ("B", 3.0),
        65.. => ("C", 2.0),
        50.. => ("D", 1.0),
        _ => ("E", 0.0),
    }
}

fn rounded(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn course_name(program: &Program, semester: usize, place: usize) -> &'static str {
    if place == PER_SEMESTER - 1 {
        GENERAL[semester - 1]
    } else {
        program.courses[(semester - 1) * 4 + place]
    }
}

impl Seeder<'_> {
    fn course(&self, program: &Program, semester: usize, place: usize) -> Uuid {
        self.id(&format!("course:{}:{semester}:{place}", program.code))
    }

    pub(super) async fn programs(&mut self, staff: &[Option<Uuid>]) -> Result<Campus, AppError> {
        let (faculties, programs) = structure(&self.sub_type);
        let lecturer = |index: usize| staff.get(index).copied().flatten();
        let rows = faculties
            .iter()
            .enumerate()
            .map(|(index, (code, name))| {
                json!({
                    "id": self.id(&format!("faculty:{code}")), "code": code, "name": name,
                    "dean_employee_id": lecturer(index),
                })
            })
            .collect();
        self.add("m_academic.pt_faculties", rows).await?;
        let rows = programs
            .iter()
            .enumerate()
            .map(|(index, (faculty, code, name, level, _))| {
                json!({
                    "id": self.id(&format!("program:{code}")),
                    "faculty_id": self.id(&format!("faculty:{faculty}")),
                    "code": code, "name": name, "level": level,
                    "accreditation": (["Unggul", "Baik Sekali", "Baik"][index]),
                    "head_employee_id": lecturer(index + 2),
                })
            })
            .collect();
        self.add("m_academic.pt_study_programs", rows).await?;
        let campus = Campus {
            programs: programs
                .iter()
                .map(|&(_, code, _, _, courses)| Program {
                    id: self.id(&format!("program:{code}")),
                    code,
                    courses,
                })
                .collect(),
        };
        // A semester at a time: a course refers to the one it needs from the semester before.
        for semester in 1..=4 {
            let mut rows = Vec::new();
            for program in &campus.programs {
                for (place, credits) in CREDITS.into_iter().enumerate() {
                    rows.push(json!({
                        "id": self.course(program, semester, place),
                        "study_program_id": program.id,
                        "code": format!("{}{semester}{:02}", program.code, place + 1),
                        "name": course_name(program, semester, place),
                        "credits": credits,
                        "semester_no": semester,
                        "prerequisite_course_id": (semester > 1 && place < 2)
                            .then(|| self.course(program, semester - 1, place)),
                        "is_active": true,
                    }));
                }
            }
            self.add("m_academic.pt_courses", rows).await?;
        }
        let rooms = (0..PROGRAMS * 2)
            .map(|index| (format!("{}", 101 + index), "KELAS", 30))
            .chain([
                ("LAB-1".to_owned(), "LAB", 30),
                ("AULA".to_owned(), "AULA", 300),
            ]);
        let rows = rooms
            .map(|(code, kind, capacity)| {
                let name = match kind {
                    "LAB" => "Laboratorium komputer".to_owned(),
                    "AULA" => "Aula kampus".to_owned(),
                    _ => format!("Ruang {code}"),
                };
                json!({
                    "id": self.id(&format!("room:{code}")), "code": code, "name": name,
                    "kind": kind, "capacity": capacity, "building": "Gedung kuliah", "status": "ACTIVE",
                })
            })
            .collect();
        self.add("m_academic.edu_rooms", rows).await?;
        Ok(campus)
    }

    /// One class per course for both cohorts, on hours that suit students and lecturers.
    async fn offerings(
        &mut self,
        campus: &Campus,
        period_id: Uuid,
        semesters: &[usize],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let mut wanted = Vec::new();
        for program in 0..campus.programs.len() {
            // Semester 0 is the one before a cohort arrived.
            for (cohort, _) in semesters.iter().enumerate().filter(|(_, one)| **one > 0) {
                for (place, credits) in CREDITS.into_iter().enumerate() {
                    let group = program * 2 + cohort;
                    // A four-credit course meets twice a week.
                    for _ in 0..if credits < 4 { 1 } else { 2 } {
                        wanted.push((group, place, (group * 3 + place) % 10));
                    }
                }
            }
        }
        let mut classes: BTreeMap<(usize, usize), Vec<Lesson>> = BTreeMap::new();
        for one in timetable(wanted) {
            classes
                .entry((one.class, one.subject))
                .or_default()
                .push(one);
        }
        let rows: Vec<Value> = classes
            .into_iter()
            .map(|((class, place), mut lessons)| {
                lessons.sort_by_key(|one| (one.day, one.block));
                let program = &campus.programs[class / 2];
                let semester = semesters[class % 2];
                let mut meetings = lessons.iter().map(|one| {
                    let (from, to) = BLOCKS[one.block];
                    json!({"day_of_week": one.day + 1, "starts_minute": from, "ends_minute": to})
                });
                let first = meetings.next().unwrap_or_default();
                json!({
                    "id": self.offering(period_id, program, semester, place),
                    "period_id": period_id,
                    "course_id": self.course(program, semester, place),
                    "class_code": "A",
                    "lecturer_employee_id": staff.get(lessons[0].teacher).copied().flatten(),
                    "room": format!("Ruang {}", 101 + class),
                    "capacity": 30,
                    "day_of_week": first["day_of_week"],
                    "starts_minute": first["starts_minute"],
                    "ends_minute": first["ends_minute"],
                    "more_meetings": meetings.collect::<Vec<_>>(),
                })
            })
            .collect();
        self.summary.lessons += self
            .insert("m_academic.pt_class_offerings", rows)
            .await?
            .len();
        Ok(())
    }

    fn offering(&self, period: Uuid, program: &Program, semester: usize, place: usize) -> Uuid {
        self.id(&format!(
            "offering:{period}:{}:{semester}:{place}",
            program.code
        ))
    }

    /// Plans of this semester in every state, and last semester's grades for those who were
    /// there. What second-year students passed earlier is recorded as prior courses.
    pub(super) async fn study(
        &mut self,
        campus: &Campus,
        semester: &Semester,
        pupils: &[Pupil],
        staff: &[Option<Uuid>],
    ) -> Result<(), AppError> {
        let odd = semester.starts_on.month() >= 7;
        let now = if odd { [1, 3] } else { [2, 4] };
        let before_name = Term::on(semester.starts_on).previous().period_name;
        let before: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM m_academic.edu_academic_periods
             WHERE scope_type = $1 AND scope_id = $2 AND name = $3",
        )
        .bind(semester.basics.0.as_str())
        .bind(semester.basics.1)
        .bind(&before_name)
        .fetch_optional(&mut *self.tx)
        .await?;
        self.offerings(campus, semester.id, &now, staff).await?;
        // In an odd semester only second-year students have a semester behind them.
        let past: Vec<usize> = now.iter().map(|one| one - 1).collect();
        if let Some(before) = before {
            self.offerings(campus, before, &past, staff).await?;
        }

        let mut plans = Vec::new();
        let mut items = Vec::new();
        let mut grades = Vec::new();
        let mut results = Vec::new();
        let mut earlier = Vec::new();
        for pupil in pupils {
            let program = &campus.programs[Campus::program(pupil.index)];
            let cohort = Campus::cohort(pupil.index) as usize;
            let mut plan = |period: Uuid, number: usize, status: &str| {
                let krs = self.id(&format!("krs:{period}:{}", pupil.index));
                plans.push(json!({
                    "id": krs,
                    "student_id": pupil.id,
                    "study_program_id": program.id,
                    "period_id": period,
                    "semester": number,
                    "total_sks": CREDITS.iter().sum::<i32>(),
                    "status": status,
                }));
                (0..PER_SEMESTER)
                    .map(|place| {
                        let id = self.id(&format!("krs-item:{krs}:{place}"));
                        items.push(json!({
                            "id": id,
                            "krs_id": krs,
                            "student_id": pupil.id,
                            "offering_id": self.offering(period, program, number, place),
                            "status": status,
                        }));
                        id
                    })
                    .collect::<Vec<_>>()
            };
            let status = match pupil.index % 6 {
                4 => "SUBMITTED",
                5 => "DRAFT",
                _ => "APPROVED",
            };
            plan(semester.id, now[cohort], status);
            let mark = |number: usize, place: usize| {
                let level = 66 + self.roll(&format!("ability:{}", pupil.index), 22);
                level + self.roll(&format!("mark:{}:{number}:{place}", pupil.index), 12)
            };
            let (mut points, mut credits) = (0.0, 0);
            for number in 1..past[cohort] {
                for (place, sks) in CREDITS.into_iter().enumerate() {
                    let (grade, point) = letter(mark(number, place));
                    points += point * f64::from(sks);
                    credits += sks;
                    earlier.push(json!({
                        "id": self.id(&format!("prior:{}:{number}:{place}", pupil.index)),
                        "student_id": pupil.id,
                        "course_id": self.course(program, number, place),
                        "letter_grade": grade,
                        "grade_point": point,
                        "origin": if pupil.index % 12 == 11 { "TRANSFER" } else { "EARLIER" },
                        "note": (pupil.index % 12 == 11).then_some("Pindahan dari kampus lain"),
                    }));
                }
            }
            let (Some(before), true) = (before, past[cohort] > 0) else {
                continue;
            };
            let taken = plan(before, past[cohort], "APPROVED");
            let mut term_points = 0.0;
            for (place, item) in taken.into_iter().enumerate() {
                let score = mark(past[cohort], place);
                let (grade, point) = letter(score);
                term_points += point * f64::from(CREDITS[place]);
                grades.push(json!({
                    "id": self.id(&format!("grade:{item}")),
                    "krs_item_id": item,
                    "student_id": pupil.id,
                    "course_id": self.course(program, past[cohort], place),
                    "numeric_score": score,
                    "letter_grade": grade,
                    "grade_point": point,
                    "status": "FINAL",
                }));
            }
            let term_credits: i32 = CREDITS.iter().sum();
            credits += term_credits;
            results.push(json!({
                "id": self.id(&format!("result:{before}:{}", pupil.index)),
                "student_id": pupil.id,
                "period_id": before,
                "semester_no": past[cohort],
                "ips": rounded(term_points / f64::from(term_credits)),
                "ipk": rounded((points + term_points) / f64::from(credits)),
                "credits_taken": term_credits,
                "credits_total": credits,
                "status": "ACTIVE",
            }));
        }
        self.add("m_academic.pt_prior_courses", earlier).await?;
        let added = self.add("m_academic.pt_krs_entries", plans).await?;
        // Classes of a plan that was already there are the student's own choice.
        let keep: HashMap<String, ()> = added.iter().map(|id| (id.to_string(), ())).collect();
        let items = items
            .into_iter()
            .filter(|row| {
                row["krs_id"]
                    .as_str()
                    .is_some_and(|id| keep.contains_key(id))
            })
            .collect();
        let added = self.add("m_academic.pt_krs_items", items).await?;
        let grades = grades
            .into_iter()
            .filter(|row| {
                row["krs_item_id"]
                    .as_str()
                    .and_then(|id| id.parse().ok())
                    .is_some_and(|id: Uuid| added.contains(&id))
            })
            .collect();
        self.add("m_academic.pt_grades", grades).await?;
        self.add("m_academic.pt_student_semesters", results).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn students_are_split_evenly_over_programs_and_years() {
        for program in 0..PROGRAMS {
            for cohort in 0..2 {
                let size = (0..LEARNERS)
                    .filter(|&one| Campus::program(one) == program && Campus::cohort(one) == cohort)
                    .count();
                assert_eq!(size, 6);
            }
        }
        assert_eq!(letter(85), ("A", 4.0));
        assert_eq!(letter(74), ("C", 2.0));
    }

    #[test]
    fn every_kind_of_campus_has_programs_in_its_own_faculties() {
        for kind in ["UNIVERSITAS", "POLITEKNIK", "AKADEMI", "MAHAD_ALY", ""] {
            let (faculties, programs) = structure(kind);
            assert!(
                programs
                    .iter()
                    .all(|row| faculties.iter().any(|one| one.0 == row.0))
            );
        }
    }
}
