//! Staff, learners, and their parents.

use std::collections::{HashMap, HashSet};

use chrono::Datelike;
use edutren_shared::{
    AppError,
    numbering::{PatternContext, next_number},
};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    Term,
    campus::Campus,
    names,
    plan::{self, LEARNERS, Post, School, Stage},
    synthetic_nik,
    writer::{Pupil, Seeder, part},
};
use crate::registry::ScopeType;

impl Seeder<'_> {
    pub(super) fn posts(&self) -> Vec<Post> {
        match (self.scope_type, self.stage) {
            (ScopeType::Foundation, _) => plan::foundation_posts(),
            (_, Stage::Higher) => plan::campus_posts(&self.sub_type),
            _ => School::plan(self.stage, &self.sub_type).posts,
        }
    }

    /// Adds people and returns the id each one has: a person with the same NIK is not doubled.
    async fn persons(&mut self, rows: Vec<Value>) -> Result<HashMap<String, Uuid>, AppError> {
        let niks: Vec<String> = rows
            .iter()
            .filter_map(|row| row["nik"].as_str().map(str::to_string))
            .collect();
        let (foundation, institution) = (self.foundation_id, self.institution_id);
        let rows = rows
            .into_iter()
            .map(|mut row| {
                row["owner_foundation_id"] = json!(foundation);
                row["owner_institution_id"] = json!(institution);
                row
            })
            .collect();
        self.summary.persons += self.insert("core_persons", rows).await?.len();
        let found: Vec<(String, Uuid)> = sqlx::query_as(
            "SELECT nik::text, id FROM core_persons
             WHERE nik = ANY($1) AND deleted_at IS NULL
               AND (($2::uuid IS NOT NULL AND owner_foundation_id = $2)
                    OR ($2::uuid IS NULL AND owner_foundation_id IS NULL
                        AND owner_institution_id = $3))",
        )
        .bind(&niks)
        .bind(foundation)
        .bind(institution)
        .fetch_all(&mut *self.tx)
        .await?;
        Ok(found.into_iter().collect())
    }

    async fn missing(&mut self, table: &str, ids: &[Uuid]) -> Result<HashSet<Uuid>, AppError> {
        let there: Vec<Uuid> = sqlx::query_scalar(&format!(
            "SELECT id FROM {table} WHERE id = ANY($1) AND scope_type = $2 AND scope_id = $3"
        ))
        .bind(ids)
        .bind(self.scope_type.as_str())
        .bind(self.scope_id)
        .fetch_all(&mut *self.tx)
        .await?;
        Ok(ids
            .iter()
            .copied()
            .filter(|id| !there.contains(id))
            .collect())
    }

    /// The next free number of the format in menu Nomor induk, so later people continue it.
    async fn number(
        &mut self,
        subject: &str,
        taken_sql: &'static str,
        prodi_code: Option<&str>,
    ) -> Result<String, AppError> {
        let context = PatternContext {
            prodi_code,
            ..PatternContext::default()
        };
        loop {
            let number = next_number(
                &mut self.tx,
                self.scope_id,
                self.foundation_id,
                subject,
                &context,
            )
            .await?;
            let taken: bool = sqlx::query_scalar(taken_sql)
                .bind(self.scope_id)
                .bind(&number)
                .fetch_one(&mut *self.tx)
                .await?;
            if !taken {
                return Ok(number);
            }
        }
    }

    /// The staff, in the order of `posts`. `None` where that person is not on the staff list.
    pub(super) async fn staff(&mut self, posts: &[Post]) -> Result<Vec<Option<Uuid>>, AppError> {
        let year = self.today.year();
        let people: Vec<(String, names::Worker)> = posts
            .iter()
            .enumerate()
            .map(|(index, post)| {
                let nik = synthetic_nik(self.scope_id, &format!("emp-{}", index + 1));
                (
                    nik,
                    names::worker(self.mix, index, year, post.degree, post.gender()),
                )
            })
            .collect();
        let religion = if self.stage.islamic(&self.sub_type) {
            "ISLAM"
        } else {
            ""
        };
        let rows = people
            .iter()
            .enumerate()
            .map(|(index, (nik, one))| {
                json!({
                    "id": self.id(&format!("person:emp-{}", index + 1)),
                    "nik": nik,
                    "full_name": one.full_name,
                    "birth_place": one.birth_place,
                    "birth_date": one.birth_date,
                    "gender": one.gender,
                    "religion": if religion.is_empty() && index % 9 == 4 { "KRISTEN" } else { "ISLAM" },
                    "marital_status": if index % 4 == 3 { "BELUM KAWIN" } else { "KAWIN" },
                    "phone": names::phone(self.mix * 1000 + index),
                    "address_line": format!("Kota {}", names::city(self.mix + index)),
                })
            })
            .collect();
        let persons = self.persons(rows).await?;

        let ids: Vec<Uuid> = (0..posts.len())
            .map(|i| self.id(&format!("employee:emp-{}", i + 1)))
            .collect();
        let missing = self.missing("m_employees.mod_employees", &ids).await?;
        let mut rows = Vec::new();
        for (index, post) in posts
            .iter()
            .enumerate()
            .filter(|(i, _)| missing.contains(&ids[*i]))
        {
            let (nik, one) = &people[index];
            let member_number = self
                .number(
                    "EMPLOYEE",
                    "SELECT EXISTS (SELECT 1 FROM m_employees.mod_employees
                                    WHERE scope_id = $1 AND member_number = $2)",
                    None,
                )
                .await?;
            let started = year - 1 - (index as i32 * 5 % 12);
            let status = match (post.teaches, index % 4) {
                (true, 3) => "GTT",
                (true, _) => "GTY",
                (false, 3) => "PTT",
                (false, _) => "PTY",
            };
            let lecturer = post.role == "DOSEN";
            rows.push(json!({
                "id": ids[index],
                "nik": nik,
                "full_name": one.full_name,
                "birth_date": one.birth_date,
                "birth_place": one.birth_place,
                "gender": one.gender,
                "marital_status": if index % 4 == 3 { "BELUM KAWIN" } else { "KAWIN" },
                "education": post.education,
                "position": post.title.chars().take(120).collect::<String>(),
                "status": "ACTIVE",
                "person_id": persons.get(nik),
                "gtk_type": if post.teaches { "GURU" } else { "TENDIK" },
                "workforce_category": if post.teaches { "PENDIDIK" } else { "TENAGA_KEPENDIDIKAN" },
                "employee_class": match (self.scope_type, self.stage) {
                    (ScopeType::Foundation, _) => "YAYASAN",
                    (_, Stage::Higher) => "PERGURUAN_TINGGI",
                    _ => "SATUAN_PENDIDIKAN",
                },
                "employment_status": status,
                "functional_role": post.role,
                "functional_position": match (lecturer, index % 3) {
                    (true, 0) => Some("Lektor Kepala"),
                    (true, 1) => Some("Lektor"),
                    (true, _) => Some("Asisten Ahli"),
                    _ => None,
                },
                "nidn": lecturer.then(|| format!("99{:08}", self.roll(&format!("nidn-{index}"), 100_000_000))),
                "member_number": member_number,
                "phone": names::phone(self.mix * 1000 + index),
                "started_on": format!("{started}-07-01"),
                "satminkal_type": self.scope_type.as_str(),
                "satminkal_id": self.scope_id,
                "satminkal_name": self.workspace_name,
                "data_verification_status": "VERIFIED",
            }));
        }
        let added = self.insert("m_employees.mod_employees", rows).await?;
        self.summary.employees += added.len();
        let staff: Vec<Option<Uuid>> = {
            let missing = self.missing("m_employees.mod_employees", &ids).await?;
            ids.iter()
                .map(|id| (!missing.contains(id)).then_some(*id))
                .collect()
        };
        part!(self, "riwayat pegawai", self.careers(posts, &ids, &added));
        Ok(staff)
    }

    /// Education and positions of staff that were just added.
    async fn careers(
        &mut self,
        posts: &[Post],
        ids: &[Uuid],
        added: &HashSet<Uuid>,
    ) -> Result<(), AppError> {
        let year = self.today.year();
        let new = || {
            posts
                .iter()
                .enumerate()
                .filter(|(index, _)| added.contains(&ids[*index]))
        };
        let mut rows = Vec::new();
        for (index, post) in new() {
            let finished = year - 3 - (index as i32 * 5 % 12);
            let steps = [("S1", 4), ("S2", 2), ("S3", 4)];
            let top = steps.iter().position(|step| step.0 == post.education);
            let mut path: Vec<(&str, i32, &str)> = match top {
                Some(top) => steps[..=top]
                    .iter()
                    .map(|step| (step.0, step.1, post.study))
                    .collect(),
                None => vec![(post.education, 3, post.study)],
            };
            if post.education != "SMA/SMK/MA" {
                path.insert(0, ("SMA/SMK/MA", 3, "SMA Contoh"));
            }
            let mut out = finished;
            for (level, years, school) in path.into_iter().rev() {
                rows.push(json!({
                    "id": self.id(&format!("education:{index}:{level}")),
                    "employee_id": ids[index],
                    "level": level,
                    "year_in": out - years,
                    "year_out": out,
                    "school_name": school,
                }));
                out -= years;
            }
        }
        self.add("m_employees.mod_employee_educations", rows)
            .await?;

        let titled: Vec<(usize, String, &str)> = new()
            .filter_map(|(index, post)| post.kind.map(|kind| (index, post.title.clone(), kind)))
            .collect();
        let level = if self.scope_type == ScopeType::Foundation {
            "YAYASAN"
        } else {
            "LEMBAGA"
        };
        let positions = titled
            .iter()
            .map(|(_, title, kind)| {
                json!({
                    "id": self.id(&format!("position:{title}")),
                    "name": title, "kind": kind, "level": level, "status": "ACTIVE",
                })
            })
            .collect();
        self.add("m_employees.hr_positions", positions).await?;
        let rows = titled
            .iter()
            .map(|(index, title, _)| {
                json!({
                    "id": self.id(&format!("position-of:{index}")),
                    "employee_id": ids[*index],
                    "position_id": self.id(&format!("position:{title}")),
                    "starts_on": format!("{}-07-01", year - 1),
                    "status": "ACTIVE",
                    "assignment_kind": "UTAMA",
                    "unit_label": self.workspace_name,
                })
            })
            .collect();
        self.add("m_employees.hr_position_assignments", rows)
            .await?;
        Ok(())
    }

    pub(super) async fn pupils(
        &mut self,
        campus: Option<&Campus>,
        staff: &[Option<Uuid>],
    ) -> Result<Vec<Pupil>, AppError> {
        let school = School::plan(self.stage, &self.sub_type);
        let term = Term::on(self.today);
        let first_year = term.first_year();
        let one_faith = self.stage.islamic(&self.sub_type);
        let people: Vec<(String, names::Learner, i32)> = (0..LEARNERS)
            .map(|index| {
                let (age, entry_year, gender) = if self.stage == Stage::Higher {
                    let cohort = Campus::cohort(index);
                    (18 + cohort, first_year - cohort, None)
                } else {
                    let class = school.class_of(index);
                    let level = &school.levels[school.classes[class].level];
                    let first = school.levels[0].age;
                    (
                        level.age,
                        first_year - (level.age - first).clamp(0, 5),
                        school.gender(class),
                    )
                };
                let nik = synthetic_nik(self.scope_id, &format!("stu-{}", index + 1));
                let one = names::learner(self.mix, index, first_year - age, one_faith, gender);
                (nik, one, entry_year)
            })
            .collect();
        let rows = people
            .iter()
            .enumerate()
            .map(|(index, (nik, one, _))| {
                json!({
                    "id": self.id(&format!("person:stu-{}", index + 1)),
                    "nik": nik,
                    "full_name": one.full_name,
                    "birth_place": one.birth_place,
                    "birth_date": one.birth_date,
                    "gender": one.gender,
                    "religion": one.religion,
                    "blood_type": one.blood_type,
                    "address_line": one.address,
                    "father_name": one.father,
                    "mother_name": one.mother,
                    "phone": (first_year - one.birth_date.year() >= 13)
                        .then(|| names::phone(self.mix * 1000 + 100 + index)),
                })
            })
            .collect();
        let persons = self.persons(rows).await?;

        let ids: Vec<Uuid> = (0..LEARNERS)
            .map(|i| self.id(&format!("student:stu-{}", i + 1)))
            .collect();
        let missing = self.missing("m_students.mod_students", &ids).await?;
        let mut rows = Vec::new();
        for (index, (nik, one, entry_year)) in people.iter().enumerate() {
            if !missing.contains(&ids[index]) {
                continue;
            }
            let program = campus.map(|campus| &campus.programs[Campus::program(index)]);
            let nis = self
                .number(
                    "STUDENT",
                    "SELECT EXISTS (SELECT 1 FROM m_students.mod_students
                                    WHERE scope_id = $1 AND nis = $2)",
                    program.map(|program| program.code),
                )
                .await?;
            let school_age = !matches!(self.stage, Stage::Early | Stage::Course | Stage::Higher);
            rows.push(json!({
                "id": ids[index],
                "nik": nik,
                "full_name": one.full_name,
                "birth_date": one.birth_date,
                "birth_place": one.birth_place,
                "gender": one.gender,
                "religion": one.religion,
                "address": one.address,
                "status": "ACTIVE",
                "person_id": persons.get(nik),
                "nis": nis,
                // National numbers start with the birth year; none starts with 99.
                "nisn": school_age.then(|| {
                    format!("99{:08}", self.roll(&format!("nisn-{index}"), 100_000_000))
                }),
                "enrolled_on": format!("{entry_year}-07-13"),
                "entry_year": entry_year,
                "boarding_status": (self.stage == Stage::Pesantren).then_some("MUKIM"),
                "study_program_id": program.map(|program| program.id),
                "advisor_employee_id": program
                    .and_then(|_| staff.get(index % 10).copied().flatten()),
            }));
        }
        self.summary.students += self.insert("m_students.mod_students", rows).await?.len();
        let found: Vec<(Uuid, Option<Uuid>, String, Option<String>)> = sqlx::query_as(
            "SELECT id, person_id, full_name::text, gender::text FROM m_students.mod_students
             WHERE id = ANY($1) AND scope_type = $2 AND scope_id = $3 AND status = 'ACTIVE'",
        )
        .bind(&ids)
        .bind(self.scope_type.as_str())
        .bind(self.scope_id)
        .fetch_all(&mut *self.tx)
        .await?;
        let mut pupils: Vec<Pupil> = found
            .into_iter()
            .filter_map(|(id, person_id, full_name, gender)| {
                Some(Pupil {
                    index: ids.iter().position(|one| *one == id)?,
                    id,
                    person_id: person_id?,
                    full_name,
                    girl: gender.as_deref() == Some("P"),
                })
            })
            .collect();
        pupils.sort_by_key(|pupil| pupil.index);
        let learners: Vec<names::Learner> = people.into_iter().map(|row| row.1).collect();
        // Only pupils added now get parents: the parents of others may have been changed.
        part!(
            self,
            "orang tua",
            self.parents(&learners, &pupils, &missing)
        );
        Ok(pupils)
    }

    async fn parents(
        &mut self,
        learners: &[names::Learner],
        pupils: &[Pupil],
        added: &HashSet<Uuid>,
    ) -> Result<(), AppError> {
        let year = self.today.year();
        let mut rows = Vec::new();
        let mut links: Vec<(String, Uuid, &str, bool)> = Vec::new();
        let mut seen = HashSet::new();
        for pupil in pupils.iter().filter(|pupil| added.contains(&pupil.id)) {
            let one = &learners[pupil.index];
            let family = one.family;
            // Every ninth family has a guardian instead of parents at hand.
            let adults: &[(&str, &str, &String)] = if family % 9 == 8 {
                &[("WALI", "L", &one.father)]
            } else {
                &[("AYAH", "L", &one.father), ("IBU", "P", &one.mother)]
            };
            for (relation, gender, name) in adults {
                let slot = format!("parent-{family}-{relation}");
                let nik = synthetic_nik(self.scope_id, &slot);
                let number = family * 2 + usize::from(*gender == "P");
                if seen.insert(slot.clone()) {
                    rows.push(json!({
                        "id": self.id(&format!("person:{slot}")),
                        "nik": nik,
                        "full_name": name,
                        "birth_place": names::city(self.mix + number),
                        "birth_date": format!("{}-{:02}-15", year - 38 - number as i32 % 14, number % 12 + 1),
                        "gender": gender,
                        "religion": one.religion,
                        "occupation": if *gender == "P" && number % 3 == 1 {
                            "Ibu rumah tangga"
                        } else {
                            names::job(self.mix + number)
                        },
                        "marital_status": "KAWIN",
                        "address_line": one.address,
                        "phone": names::phone(self.mix * 1000 + 200 + number),
                    }));
                }
                let primary = match *relation {
                    "IBU" => family % 4 == 1,
                    "AYAH" => family % 4 != 1,
                    _ => true,
                };
                links.push((nik, pupil.person_id, relation, primary));
            }
        }
        let persons = self.persons(rows).await?;
        let rows = links
            .into_iter()
            .filter_map(|(nik, child, relation, is_primary)| {
                let guardian = persons.get(&nik)?;
                Some(json!({
                    "id": self.id(&format!("guardian:{guardian}:{child}")),
                    "guardian_person_id": guardian,
                    "student_person_id": child,
                    "relation": relation,
                    "is_primary": is_primary,
                }))
            })
            .collect();
        self.summary.guardians += self.insert("core_guardianships", rows).await?.len();
        Ok(())
    }
}
