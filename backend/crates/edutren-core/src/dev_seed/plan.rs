//! What a sample institution looks like: its kind, grades, classes, subjects, staff, and a
//! timetable without clashes. Pure data; writing it happens in the sibling modules.

use std::{collections::HashSet, sync::LazyLock};

use serde::Deserialize;

/// Learners in every sample institution, spread evenly over its classes.
pub(super) const LEARNERS: usize = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// PAUD and TK.
    Early,
    Primary,
    Junior,
    Senior,
    Vocational,
    Pesantren,
    Diniyah,
    Course,
    Higher,
}

impl Stage {
    pub(super) fn of(category: Option<&str>, sub_type: Option<&str>) -> Self {
        let upper = |value: Option<&str>| value.unwrap_or_default().trim().to_uppercase();
        match (upper(category).as_str(), upper(sub_type).as_str()) {
            ("HIGHER_ED", _) => Self::Higher,
            ("NON_FORMAL", _) => Self::Course,
            ("DINIYAH", _) | ("PESANTREN", "DINIYAH") => Self::Diniyah,
            ("PESANTREN", _) => Self::Pesantren,
            (_, "PAUD" | "TK") => Self::Early,
            (_, "SD" | "MI") => Self::Primary,
            (_, "SMP" | "MTS") => Self::Junior,
            (_, "SMK") => Self::Vocational,
            _ => Self::Senior,
        }
    }

    /// Schools where every learner is Muslim.
    pub(super) fn islamic(self, sub_type: &str) -> bool {
        matches!(self, Self::Pesantren | Self::Diniyah)
            || matches!(sub_type, "MI" | "MTS" | "MA" | "MAHAD_ALY")
    }

    /// Monthly fee, or the fee of one term in higher education, in minor units.
    pub(super) fn fee(self) -> (&'static str, i64) {
        match self {
            Self::Early => ("SPP", 15_000_000),
            Self::Primary => ("SPP", 20_000_000),
            Self::Junior => ("SPP", 25_000_000),
            Self::Senior => ("SPP", 30_000_000),
            Self::Vocational => ("SPP", 35_000_000),
            Self::Pesantren => ("Syahriah", 65_000_000),
            Self::Diniyah => ("Infak bulanan", 5_000_000),
            Self::Course => ("Biaya kursus", 45_000_000),
            Self::Higher => ("UKT", 350_000_000),
        }
    }

    /// A second fee that is asked for once.
    pub(super) fn extra_fee(self) -> (&'static str, i64) {
        match self {
            Self::Early => ("Kegiatan luar kelas", 12_500_000),
            Self::Pesantren => ("Kitab dan perlengkapan", 45_000_000),
            Self::Diniyah => ("Kitab dan seragam", 17_500_000),
            Self::Course => ("Modul dan ujian", 15_000_000),
            Self::Higher => ("Praktikum dan perpustakaan", 50_000_000),
            Self::Vocational => ("Praktik kejuruan", 60_000_000),
            _ => ("Kegiatan dan buku", 35_000_000),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct CatalogSubject {
    pub key: String,
    pub framework: String,
    pub stage: String,
    pub code: String,
    pub name: String,
    pub cluster: String,
    pub group: String,
    pub category: String,
    pub phases: Vec<String>,
    pub grade_hours: std::collections::BTreeMap<String, f64>,
    pub weekly_hours: i32,
}

/// The national subjects that the subject catalog screen offers, so that the sample ones show
/// there as already chosen.
static CATALOG: LazyLock<Vec<CatalogSubject>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../modules/mod-academic/catalog/subjects.json"
    ))
    .expect("katalog mapel valid")
});

#[derive(Debug, Clone)]
pub(super) struct Level {
    pub name: &'static str,
    pub sequence: i32,
    /// Age in years when the school year starts.
    pub age: i32,
}

#[derive(Debug, Clone)]
pub(super) struct Class {
    pub name: String,
    pub level: usize,
    /// Index in `SPECIALIZATIONS` for a vocational class.
    pub specialization: Option<usize>,
}

#[derive(Debug, Clone)]
pub(super) struct Subject {
    pub code: String,
    pub name: String,
    pub category: String,
    /// Lessons of two hours a week in each class, 0 when a grade does not have the subject.
    pub blocks: Vec<usize>,
    pub national: Option<&'static CatalogSubject>,
}

#[derive(Debug, Clone)]
pub(super) struct Post {
    pub title: String,
    pub role: &'static str,
    pub degree: &'static str,
    pub education: &'static str,
    pub study: &'static str,
    pub teaches: bool,
    pub kind: Option<&'static str>,
}

impl Post {
    /// Jobs that a dormitory gives to a man or to a woman.
    pub(super) fn gender(&self) -> Option<&'static str> {
        match self.title.as_str() {
            "Musyrif Asrama Putra" | "Satpam" => Some("L"),
            "Musyrifah Asrama Putri" => Some("P"),
            _ => None,
        }
    }

    fn teacher(title: impl Into<String>, role: &'static str) -> Self {
        Self {
            title: title.into(),
            role,
            degree: "S.Pd.",
            education: "S1",
            study: "Universitas Pendidikan Contoh",
            teaches: true,
            kind: None,
        }
    }

    fn office(
        title: &str,
        role: &'static str,
        degree: &'static str,
        education: &'static str,
        kind: Option<&'static str>,
    ) -> Self {
        Self {
            title: title.to_string(),
            role,
            degree,
            education,
            study: if education == "SMA/SMK/MA" {
                "SMK Contoh"
            } else {
                "Universitas Contoh"
            },
            teaches: false,
            kind,
        }
    }
}

pub(super) const SPECIALIZATIONS: [(&str, &str); 2] = [
    ("TKJ", "Teknik Komputer dan Jaringan"),
    ("AKL", "Akuntansi dan Keuangan Lembaga"),
];

#[derive(Debug, Clone)]
pub(super) struct School {
    pub levels: Vec<Level>,
    pub classes: Vec<Class>,
    pub subjects: Vec<Subject>,
    /// Teachers first, so that `taught_by` can point at them.
    pub posts: Vec<Post>,
    /// `[class][subject]` to an index in `posts`.
    pub taught_by: Vec<Vec<usize>>,
    /// Class teacher of each class, an index in `posts`.
    pub homeroom: Vec<usize>,
}

const ROMAN: [&str; 13] = [
    "", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
];

fn grades(from: usize, to: usize) -> Vec<Level> {
    (from..=to)
        .map(|grade| Level {
            name: ROMAN[grade],
            sequence: grade as i32,
            age: grade as i32 + 6,
        })
        .collect()
}

/// Every grade name this module may create; other names mean that the school made its own.
pub(super) fn known_levels() -> HashSet<&'static str> {
    [
        Stage::Early,
        Stage::Primary,
        Stage::Junior,
        Stage::Senior,
        Stage::Pesantren,
        Stage::Diniyah,
        Stage::Course,
    ]
    .into_iter()
    .flat_map(|stage| levels(stage, ""))
    .chain(levels(Stage::Early, "PAUD"))
    .map(|level| level.name)
    .collect()
}

fn levels(stage: Stage, sub_type: &str) -> Vec<Level> {
    let named = |rows: &[(&'static str, i32, i32)]| {
        rows.iter()
            .map(|&(name, sequence, age)| Level {
                name,
                sequence,
                age,
            })
            .collect()
    };
    match stage {
        Stage::Early if sub_type == "PAUD" => named(&[
            ("Kelompok Bermain", 1, 3),
            ("Kelompok A", 2, 4),
            ("Kelompok B", 3, 5),
        ]),
        Stage::Early => named(&[("Kelompok A", 2, 4), ("Kelompok B", 3, 5)]),
        Stage::Primary => grades(1, 6),
        Stage::Junior => grades(7, 9),
        Stage::Senior | Stage::Vocational => grades(10, 12),
        Stage::Pesantren => named(&[
            ("Wustha 1", 21, 13),
            ("Wustha 2", 22, 14),
            ("Ulya 1", 31, 16),
        ]),
        Stage::Diniyah => named(&[("Ula 1", 11, 8), ("Ula 2", 12, 9), ("Wustha 1", 21, 12)]),
        Stage::Course => named(&[("Dasar", 41, 18), ("Menengah", 42, 20), ("Mahir", 43, 22)]),
        Stage::Higher => Vec::new(),
    }
}

fn classes(stage: Stage, levels: &[Level]) -> Vec<Class> {
    let mut all = Vec::new();
    for (level, grade) in levels.iter().enumerate() {
        let mut add = |name: String, specialization| {
            all.push(Class {
                name,
                level,
                specialization,
            });
        };
        let short = grade.name.trim_start_matches("Kelompok ");
        match stage {
            Stage::Primary => add(format!("{short}-A"), None),
            Stage::Junior => ["A", "B"]
                .iter()
                .for_each(|x| add(format!("{short}-{x}"), None)),
            Stage::Senior => ["1", "2"]
                .iter()
                .for_each(|x| add(format!("{short}-{x}"), None)),
            Stage::Vocational => (0..SPECIALIZATIONS.len())
                .for_each(|i| add(format!("{short} {}", SPECIALIZATIONS[i].0), Some(i))),
            Stage::Early if short == "Bermain" => add("Bermain 1".into(), None),
            Stage::Early => ["1", "2"]
                .iter()
                .for_each(|x| add(format!("{short}{x}"), None)),
            Stage::Pesantren | Stage::Diniyah => {
                ["Putra", "Putri"]
                    .iter()
                    .for_each(|x| add(format!("{short} {x}"), None));
            }
            Stage::Course => add(format!("{short} A"), None),
            Stage::Higher => {}
        }
    }
    all
}

/// Subjects of an institution's own: code, name, category, lessons a week.
type Own = (&'static str, &'static str, &'static str, usize);

const ISLAMIC: [Own; 5] = [
    ("QH", "Al-Qur'an Hadis", "DINIYAH", 1),
    ("AA", "Akidah Akhlak", "DINIYAH", 1),
    ("FIK", "Fikih", "DINIYAH", 1),
    ("SKI", "Sejarah Kebudayaan Islam", "DINIYAH", 1),
    ("BAR", "Bahasa Arab", "DINIYAH", 1),
];

fn own_subjects(stage: Stage, sub_type: &str) -> Vec<Own> {
    match (stage, sub_type) {
        (Stage::Early, _) => vec![
            ("AGM", "Nilai Agama dan Budi Pekerti", "UMUM", 3),
            ("JD", "Jati Diri", "UMUM", 3),
            ("LIT", "Dasar Literasi dan STEAM", "UMUM", 4),
        ],
        (Stage::Pesantren, "PONDOK_MODERN") => vec![
            ("BAR", "Bahasa Arab", "DINIYAH", 3),
            ("BIG", "Bahasa Inggris", "UMUM", 2),
            ("FIK", "Fikih", "KITAB", 2),
            ("AQD", "Akidah", "DINIYAH", 1),
            ("HDS", "Hadis", "KITAB", 1),
            ("TFS", "Tafsir", "KITAB", 1),
            ("NHW", "Nahwu", "KITAB", 2),
            ("SHF", "Sharaf", "KITAB", 1),
            ("MTK", "Matematika", "UMUM", 2),
        ],
        (Stage::Pesantren, _) => vec![
            ("NHW", "Nahwu", "KITAB", 3),
            ("SHF", "Sharaf", "KITAB", 2),
            ("FIK", "Fikih", "KITAB", 3),
            ("THD", "Tauhid", "KITAB", 1),
            ("HDS", "Hadis", "KITAB", 1),
            ("TFS", "Tafsir", "KITAB", 1),
            ("AKH", "Akhlak", "KITAB", 1),
            ("TJW", "Tajwid", "DINIYAH", 1),
            ("BAR", "Bahasa Arab", "DINIYAH", 2),
        ],
        (Stage::Diniyah, _) => vec![
            ("QRN", "Al-Qur'an dan Tajwid", "DINIYAH", 2),
            ("HDS", "Hadis", "DINIYAH", 1),
            ("AQD", "Akidah", "DINIYAH", 1),
            ("AKH", "Akhlak", "DINIYAH", 1),
            ("FIK", "Fikih", "DINIYAH", 2),
            ("TRK", "Tarikh Islam", "DINIYAH", 1),
            ("BAR", "Bahasa Arab", "DINIYAH", 1),
        ],
        (Stage::Course, "BIMBEL") => vec![
            ("MTK", "Matematika", "UMUM", 2),
            ("BIN", "Bahasa Indonesia", "UMUM", 1),
            ("BIG", "Bahasa Inggris", "UMUM", 1),
            ("IPA", "Ilmu Pengetahuan Alam", "UMUM", 2),
            ("TPS", "Tes Potensi Skolastik", "PILIHAN", 1),
        ],
        (Stage::Course, "PKBM") => vec![
            ("PPKN", "Pendidikan Pancasila", "UMUM", 1),
            ("BIN", "Bahasa Indonesia", "UMUM", 2),
            ("MTK", "Matematika", "UMUM", 2),
            ("BIG", "Bahasa Inggris", "UMUM", 1),
            ("KTR", "Keterampilan Wirausaha", "PILIHAN", 1),
        ],
        (Stage::Course, _) => vec![
            ("OFC", "Aplikasi Perkantoran", "KEJURUAN", 2),
            ("DGR", "Desain Grafis", "KEJURUAN", 2),
            ("BIG", "Bahasa Inggris Kerja", "UMUM", 1),
            ("ETK", "Etika dan Kesiapan Kerja", "PILIHAN", 1),
        ],
        (_, "MI" | "MTS" | "MA") => ISLAMIC.to_vec(),
        _ => Vec::new(),
    }
}

fn national_keys(stage: Stage, madrasah: bool) -> Vec<&'static str> {
    match (stage, madrasah) {
        (Stage::Primary, false) => vec![
            "sd.pai", "sd.ppanc", "sd.bin", "sd.mtk", "sd.ipas", "sd.pjok", "sd.srup", "sd.big",
        ],
        (Stage::Primary, true) => {
            vec![
                "sd.ppanc", "sd.bin", "sd.mtk", "sd.ipas", "sd.pjok", "sd.big",
            ]
        }
        (Stage::Junior, false) => vec![
            "smp.pai",
            "smp.ppanc",
            "smp.bin",
            "smp.mtk",
            "smp.ipa",
            "smp.ips",
            "smp.big",
            "smp.pjok",
            "smp.inf",
            "smp.srup",
        ],
        (Stage::Junior, true) => vec![
            "smp.ppanc",
            "smp.bin",
            "smp.mtk",
            "smp.ipa",
            "smp.ips",
            "smp.big",
            "smp.pjok",
        ],
        (Stage::Senior, false) => vec![
            "sma.pai",
            "sma.ppanc",
            "sma.bin",
            "sma.mtk",
            "sma.big",
            "sma.pjok",
            "sma.sej",
            "sma.fis",
            "sma.bio",
            "sma.eko",
            "sma.inf",
        ],
        (Stage::Senior, true) => vec![
            "sma.ppanc",
            "sma.bin",
            "sma.mtk",
            "sma.big",
            "sma.pjok",
            "sma.fis",
            "sma.bio",
            "sma.eko",
        ],
        (Stage::Vocational, _) => vec![
            "smk.pai",
            "smk.ppanc",
            "smk.bin",
            "smk.mtk",
            "smk.big",
            "smk.pjok",
            "smk.sej",
            "smk.inf",
            "smk.ddpk",
            "smk.kk",
            "smk.kik",
        ],
        _ => Vec::new(),
    }
}

fn lessons(stage: Stage, subject: &CatalogSubject, grade: i32) -> usize {
    let hours = subject
        .grade_hours
        .get(&grade.to_string())
        .copied()
        .unwrap_or(0.0);
    let most = match (stage, subject.key.as_str()) {
        // The craft itself fills most of a vocational week.
        (_, "merdeka.smk.ddpk" | "merdeka.smk.kk") => 5,
        (Stage::Primary, _) => 3,
        _ => 2,
    };
    ((hours / 2.0).ceil() as usize).min(most)
}

fn office(stage: Stage) -> Vec<Post> {
    let head = match stage {
        Stage::Pesantren => "Pengasuh Pondok",
        Stage::Diniyah => "Kepala Madrasah Diniyah",
        Stage::Course => "Pimpinan Lembaga",
        Stage::Higher => "Rektor",
        _ => "Kepala Sekolah",
    };
    let head_role = if stage == Stage::Pesantren {
        "PENGASUH"
    } else {
        "KEPALA_SEKOLAH"
    };
    let mut all = vec![
        Post::office(head, head_role, "M.Pd.", "S2", Some("STRUKTURAL")),
        Post::office(
            "Kepala Tata Usaha",
            "KEPALA_TATA_USAHA",
            "S.E.",
            "S1",
            Some("STRUKTURAL"),
        ),
        Post::office("Bendahara", "BENDAHARA", "S.Ak.", "S1", Some("STRUKTURAL")),
        Post::office("Operator Data", "OPERATOR", "S.Kom.", "S1", None),
    ];
    if matches!(stage, Stage::Junior | Stage::Senior | Stage::Vocational) {
        all.push(Post {
            teaches: true,
            ..Post::office(
                "Guru Bimbingan Konseling",
                "GURU_BK",
                "S.Pd.",
                "S1",
                Some("FUNGSIONAL"),
            )
        });
    }
    if !matches!(stage, Stage::Early | Stage::Diniyah | Stage::Course) {
        all.push(Post::office(
            "Pustakawan",
            "PUSTAKAWAN",
            "A.Md.",
            "D3",
            Some("FUNGSIONAL"),
        ));
    }
    if stage == Stage::Pesantren {
        all.push(Post::office(
            "Musyrif Asrama Putra",
            "MUSYRIF",
            "S.Ag.",
            "S1",
            Some("FUNGSIONAL"),
        ));
        all.push(Post::office(
            "Musyrifah Asrama Putri",
            "MUSYRIF",
            "S.Ag.",
            "S1",
            Some("FUNGSIONAL"),
        ));
        all.push(Post::office(
            "Petugas Kesehatan",
            "PERAWAT",
            "A.Md.Kep.",
            "D3",
            None,
        ));
        all.push(Post::office(
            "Juru Masak",
            "JURU_MASAK",
            "",
            "SMA/SMK/MA",
            None,
        ));
    }
    all.push(Post::office("Satpam", "SATPAM", "", "SMA/SMK/MA", None));
    all.push(Post::office(
        "Petugas Kebersihan",
        "KEBERSIHAN",
        "",
        "SMA/SMK/MA",
        None,
    ));
    all
}

/// Staff of a foundation's own office.
pub(super) fn foundation_posts() -> Vec<Post> {
    vec![
        Post::office("Ketua Yayasan", "TENDIK", "M.M.", "S2", Some("STRUKTURAL")),
        Post::office(
            "Sekretaris Yayasan",
            "TATA_USAHA",
            "S.H.",
            "S1",
            Some("STRUKTURAL"),
        ),
        Post::office(
            "Bendahara Yayasan",
            "BENDAHARA",
            "S.E.",
            "S1",
            Some("STRUKTURAL"),
        ),
        Post::office(
            "Kepala Bidang Pendidikan",
            "TENDIK",
            "M.Pd.",
            "S2",
            Some("STRUKTURAL"),
        ),
        Post::office("Staf Keuangan", "BENDAHARA", "S.Ak.", "S1", None),
        Post::office("Staf SDM", "TATA_USAHA", "S.Psi.", "S1", None),
        Post::office("Staf Sarana Prasarana", "TEKNISI", "A.Md.", "D3", None),
        Post::office("Operator Data", "OPERATOR", "S.Kom.", "S1", None),
    ]
}

/// Ten lecturers and the office of a campus.
pub(super) fn campus_posts(sub_type: &str) -> Vec<Post> {
    let mut all: Vec<Post> = (0..10)
        .map(|index| Post {
            degree: if index % 4 == 0 {
                "M.T., Ph.D."
            } else {
                "M.Kom."
            },
            education: if index % 4 == 0 { "S3" } else { "S2" },
            study: "Institut Teknologi Contoh",
            ..Post::teacher("Dosen Tetap", "DOSEN")
        })
        .collect();
    let mut staff = office(Stage::Higher);
    staff[0].title = match sub_type {
        "SEKOLAH_TINGGI" => "Ketua",
        "POLITEKNIK" | "AKADEMI" => "Direktur",
        "MAHAD_ALY" => "Mudir",
        _ => "Rektor",
    }
    .to_string();
    all.extend(staff);
    all
}

impl School {
    pub(super) fn plan(stage: Stage, sub_type: &str) -> Self {
        let madrasah = matches!(sub_type, "MI" | "MTS" | "MA");
        let levels = levels(stage, sub_type);
        let classes = classes(stage, &levels);
        let mut subjects: Vec<Subject> = national_keys(stage, madrasah)
            .into_iter()
            .filter_map(|key| {
                CATALOG
                    .iter()
                    .find(|row| row.key.strip_prefix("merdeka.") == Some(key))
            })
            .map(|row| Subject {
                code: row.code.clone(),
                name: row.name.clone(),
                category: row.category.clone(),
                blocks: classes
                    .iter()
                    .map(|class| lessons(stage, row, levels[class.level].sequence))
                    .collect(),
                national: Some(row),
            })
            .collect();
        subjects.extend(own_subjects(stage, sub_type).into_iter().map(
            |(code, name, category, blocks)| Subject {
                code: code.to_string(),
                name: name.to_string(),
                category: category.to_string(),
                blocks: vec![blocks; classes.len()],
                national: None,
            },
        ));

        let role = match stage {
            Stage::Pesantren | Stage::Diniyah => "USTAZ",
            Stage::Course => "INSTRUKTUR",
            _ => "GURU_MAPEL",
        };
        let mut posts: Vec<Post> = Vec::new();
        let taught_by: Vec<Vec<usize>> = if matches!(stage, Stage::Early | Stage::Primary) {
            // The class teacher gives most lessons; a few subjects have their own teacher.
            for class in &classes {
                posts.push(Post::teacher(
                    format!("Guru Kelas {}", class.name),
                    "GURU_KELAS",
                ));
            }
            let mut special: Vec<(&[&str], &str)> = Vec::new();
            if stage == Stage::Primary && madrasah {
                special = vec![
                    (&["FIK", "SKI"], "Guru Fikih dan SKI"),
                    (&["BAR", "SD-BIG"], "Guru Bahasa Arab dan Inggris"),
                    (&["SD-PJOK"], "Guru PJOK"),
                ];
            } else if stage == Stage::Primary {
                special = vec![
                    (&["SD-PAI"], "Guru Pendidikan Agama"),
                    (&["SD-PJOK"], "Guru PJOK"),
                    (&["SD-BIG", "SD-SRUP"], "Guru Bahasa Inggris dan Seni"),
                ];
            }
            let first = posts.len();
            posts.extend(
                special
                    .iter()
                    .map(|(_, title)| Post::teacher(*title, "GURU_MAPEL")),
            );
            (0..classes.len())
                .map(|class| {
                    subjects
                        .iter()
                        .map(|subject| {
                            special
                                .iter()
                                .position(|(codes, _)| codes.contains(&subject.code.as_str()))
                                .map_or(class, |index| first + index)
                        })
                        .collect()
                })
                .collect()
        } else {
            for subject in &subjects {
                let word = match stage {
                    Stage::Pesantren | Stage::Diniyah => "Pengajar",
                    Stage::Course => "Instruktur",
                    _ => "Guru",
                };
                posts.push(Post::teacher(format!("{word} {}", subject.name), role));
            }
            // Vocational lessons differ per programme, so the busy craft posts are doubled.
            if stage == Stage::Vocational {
                posts.push(Post::teacher("Guru Produktif TKJ", role));
                posts.push(Post::teacher("Guru Produktif AKL", role));
            }
            let count = subjects.len();
            classes
                .iter()
                .map(|class| {
                    subjects
                        .iter()
                        .enumerate()
                        .map(|(index, subject)| match class.specialization {
                            Some(programme) if subject.code == "SMK-KK" => count + programme,
                            _ => index,
                        })
                        .collect()
                })
                .collect()
        };
        let teachers = posts.len();
        let homeroom = (0..classes.len()).map(|class| class % teachers).collect();
        posts.extend(office(stage));
        Self {
            levels,
            classes,
            subjects,
            posts,
            taught_by,
            homeroom,
        }
    }

    /// Only boys or only girls in this class.
    pub(super) fn gender(&self, class: usize) -> Option<&'static str> {
        let name = &self.classes[class].name;
        if name.ends_with("Putra") {
            Some("L")
        } else if name.ends_with("Putri") {
            Some("P")
        } else {
            None
        }
    }

    /// Learner positions of each class: an even, unbroken split.
    pub(super) fn class_of(&self, learner: usize) -> usize {
        learner * self.classes.len() / LEARNERS
    }

    pub(super) fn lessons(&self) -> Vec<Lesson> {
        let mut wanted = Vec::new();
        for class in 0..self.classes.len() {
            for (subject, row) in self.subjects.iter().enumerate() {
                for _ in 0..row.blocks[class] {
                    wanted.push((class, subject, self.taught_by[class][subject]));
                }
            }
        }
        timetable(wanted)
    }
}

pub(super) const DAYS: usize = 5;
/// Four double lessons a day, in minutes after midnight.
pub(super) const BLOCKS: [(i32, i32); 4] = [(420, 500), (500, 580), (600, 680), (680, 760)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Lesson {
    pub class: usize,
    pub subject: usize,
    pub teacher: usize,
    /// 0 is Monday.
    pub day: usize,
    pub block: usize,
}

/// Places `(class, subject, teacher)` lessons so that no class or teacher is in two places at
/// once, spreading a subject over the week when there is room.
pub(super) fn timetable(mut wanted: Vec<(usize, usize, usize)>) -> Vec<Lesson> {
    // The busiest teachers have the least choice, so they are placed first.
    let mut load = std::collections::HashMap::new();
    for (_, _, teacher) in &wanted {
        *load.entry(*teacher).or_insert(0usize) += 1;
    }
    wanted.sort_by_key(|(class, subject, teacher)| {
        (std::cmp::Reverse(load[teacher]), *subject, *class)
    });
    let mut taken: HashSet<(u8, usize, usize, usize)> = HashSet::new();
    let mut same_day: std::collections::HashMap<(usize, usize, usize), usize> = Default::default();
    let mut placed = Vec::with_capacity(wanted.len());
    for (class, subject, teacher) in wanted {
        let start = (class * 3 + subject * 2) % DAYS;
        let slot = (0..DAYS * BLOCKS.len())
            .map(|step| ((start + step) % DAYS, (class + step / DAYS) % BLOCKS.len()))
            .filter(|&(day, block)| {
                !taken.contains(&(0, class, day, block))
                    && !taken.contains(&(1, teacher, day, block))
            })
            .min_by_key(|&(day, _)| same_day.get(&(class, subject, day)).copied().unwrap_or(0));
        let Some((day, block)) = slot else { continue };
        taken.insert((0, class, day, block));
        taken.insert((1, teacher, day, block));
        *same_day.entry((class, subject, day)).or_insert(0) += 1;
        placed.push(Lesson {
            class,
            subject,
            teacher,
            day,
            block,
        });
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [(&str, &str); 18] = [
        ("FORMAL", "PAUD"),
        ("FORMAL", "TK"),
        ("FORMAL", "SD"),
        ("FORMAL", "MI"),
        ("FORMAL", "SMP"),
        ("FORMAL", "MTS"),
        ("FORMAL", "SMA"),
        ("FORMAL", "MA"),
        ("FORMAL", "SMK"),
        ("FORMAL", ""),
        ("PESANTREN", "PONDOK_SALAF"),
        ("PESANTREN", "PONDOK_MODERN"),
        ("PESANTREN", "DINIYAH"),
        ("DINIYAH", ""),
        ("NON_FORMAL", "LKP_KURSUS"),
        ("NON_FORMAL", "PKBM"),
        ("NON_FORMAL", "BIMBEL"),
        ("NON_FORMAL", "PELATIHAN"),
    ];

    #[test]
    fn every_kind_has_a_full_timetable_without_clashes() {
        for (category, sub_type) in KINDS {
            let stage = Stage::of(Some(category), Some(sub_type));
            let school = School::plan(stage, sub_type);
            let wanted: usize = school.subjects.iter().flat_map(|row| &row.blocks).sum();
            let lessons = school.lessons();
            assert_eq!(lessons.len(), wanted, "{category} {sub_type}");
            let mut seen = HashSet::new();
            for one in &lessons {
                assert!(
                    seen.insert((0, one.class, one.day, one.block)),
                    "{sub_type}: kelas"
                );
                assert!(
                    seen.insert((1, one.teacher, one.day, one.block)),
                    "{sub_type}: guru"
                );
                assert!(school.posts[one.teacher].teaches);
            }
            assert!(
                school.posts.len() <= 23,
                "{sub_type}: {}",
                school.posts.len()
            );
            let known = known_levels();
            assert!(school.levels.iter().all(|level| known.contains(level.name)));
            for class in 0..school.classes.len() {
                let size = (0..LEARNERS)
                    .filter(|one| school.class_of(*one) == class)
                    .count();
                assert!(size >= 6, "{sub_type}: {size}");
            }
        }
    }

    #[test]
    fn grades_and_subjects_follow_the_kind_of_school() {
        let names = |category: &str, sub_type: &str| {
            let school = School::plan(Stage::of(Some(category), Some(sub_type)), sub_type);
            (
                school
                    .levels
                    .iter()
                    .map(|level| level.name)
                    .collect::<Vec<_>>(),
                school
                    .subjects
                    .iter()
                    .map(|row| row.name.clone())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(names("FORMAL", "SD").0, ["I", "II", "III", "IV", "V", "VI"]);
        assert_eq!(names("FORMAL", "MTS").0, ["VII", "VIII", "IX"]);
        assert!(
            names("FORMAL", "MTS")
                .1
                .contains(&"Akidah Akhlak".to_string())
        );
        assert!(
            names("FORMAL", "SMK")
                .1
                .contains(&"Konsentrasi Keahlian".to_string())
        );
        assert!(
            names("PESANTREN", "PONDOK_SALAF")
                .1
                .contains(&"Nahwu".to_string())
        );
        assert!(
            !names("NON_FORMAL", "LKP_KURSUS")
                .1
                .contains(&"Matematika".to_string())
        );
    }
}
