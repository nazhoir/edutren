//! Made-up people for the sample data. Names are common Indonesian ones put together at random;
//! phone numbers and addresses belong to nobody.

use chrono::NaiveDate;

const BOYS: [&str; 40] = [
    "Adi", "Aditya", "Akbar", "Alif", "Andika", "Arif", "Bagas", "Bayu", "Danang", "Daffa",
    "Dimas", "Fadli", "Fajar", "Farhan", "Fikri", "Galih", "Gilang", "Hafiz", "Haikal", "Hanif",
    "Ilham", "Irfan", "Iqbal", "Jaka", "Kevin", "Luthfi", "Naufal", "Nizar", "Rafi", "Raka",
    "Rangga", "Rayhan", "Reza", "Rizky", "Satria", "Surya", "Tegar", "Wahyu", "Yoga", "Zaki",
];

const GIRLS: [&str; 40] = [
    "Aisyah",
    "Alya",
    "Amelia",
    "Anisa",
    "Aulia",
    "Ayu",
    "Bunga",
    "Citra",
    "Dewi",
    "Dinda",
    "Fatimah",
    "Farah",
    "Fitri",
    "Gita",
    "Hana",
    "Indah",
    "Intan",
    "Kartika",
    "Khadijah",
    "Laila",
    "Lestari",
    "Maya",
    "Melati",
    "Nabila",
    "Nadia",
    "Najwa",
    "Nayla",
    "Nur",
    "Putri",
    "Rahma",
    "Rania",
    "Ratna",
    "Salma",
    "Salsabila",
    "Sari",
    "Shafira",
    "Siti",
    "Syifa",
    "Tiara",
    "Zahra",
];

const LAST_NAMES: [&str; 41] = [
    "Pratama",
    "Ramadhan",
    "Hidayat",
    "Saputra",
    "Nugroho",
    "Wijaya",
    "Kurniawan",
    "Setiawan",
    "Firmansyah",
    "Maulana",
    "Hakim",
    "Santoso",
    "Permana",
    "Gunawan",
    "Rahman",
    "Syahputra",
    "Lubis",
    "Siregar",
    "Nasution",
    "Harahap",
    "Wibowo",
    "Purnomo",
    "Susanto",
    "Hasan",
    "Yusuf",
    "Anwar",
    "Fauzi",
    "Mahendra",
    "Prasetyo",
    "Utomo",
    "Suryadi",
    "Iskandar",
    "Mulyana",
    "Suherman",
    "Abdullah",
    "Ismail",
    "Kusuma",
    "Wardana",
    "Basri",
    "Sulaiman",
    "Azhari",
];

const FATHERS: [&str; 23] = [
    "Agus", "Ahmad", "Bambang", "Budi", "Dedi", "Eko", "Hendra", "Heri", "Imam", "Joko", "Khairul",
    "Lukman", "Mulyadi", "Nanang", "Rahmat", "Rudi", "Slamet", "Sugeng", "Teguh", "Tono", "Umar",
    "Yanto", "Zainal",
];

const MOTHERS: [&str; 23] = [
    "Ani",
    "Dian",
    "Endang",
    "Erna",
    "Eti",
    "Ida",
    "Iis",
    "Kurniasih",
    "Lina",
    "Lilis",
    "Mariam",
    "Murni",
    "Neneng",
    "Nining",
    "Nurhayati",
    "Rina",
    "Rohani",
    "Sri",
    "Sulastri",
    "Sumiati",
    "Tuti",
    "Wati",
    "Yuli",
];

const CITIES: [&str; 12] = [
    "Bandung",
    "Semarang",
    "Surabaya",
    "Yogyakarta",
    "Malang",
    "Bogor",
    "Padang",
    "Medan",
    "Makassar",
    "Banjarmasin",
    "Cirebon",
    "Palembang",
];

const STREETS: [&str; 10] = [
    "Melati",
    "Kenanga",
    "Mawar",
    "Cempaka",
    "Anggrek",
    "Merdeka",
    "Pahlawan",
    "Diponegoro",
    "Kartini",
    "Sudirman",
];

const JOBS: [&str; 10] = [
    "Wiraswasta",
    "Karyawan swasta",
    "Petani",
    "Pedagang",
    "Guru",
    "Pegawai negeri",
    "Nelayan",
    "Pengemudi",
    "Perawat",
    "Buruh harian",
];

const BLOOD: [&str; 4] = ["O", "A", "B", "AB"];

/// Learners of another faith, so that lists and filters show more than one: position, name,
/// gender, religion, father, mother.
const OTHER_FAITHS: [(usize, &str, &str, &str, &str, &str); 3] = [
    (
        5,
        "Yohanes Kristanto",
        "L",
        "KRISTEN",
        "Petrus Kristanto",
        "Ester Kristanti",
    ),
    (
        14,
        "Maria Angelina Wijayanti",
        "P",
        "KATOLIK",
        "Antonius Wijaya",
        "Theresia Wijayanti",
    ),
    (
        23,
        "I Made Wirawan",
        "L",
        "HINDU",
        "I Ketut Wirawan",
        "Ni Luh Sariani",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Learner {
    pub full_name: String,
    pub gender: &'static str,
    pub religion: &'static str,
    pub birth_place: &'static str,
    pub birth_date: NaiveDate,
    pub blood_type: &'static str,
    pub address: String,
    pub family: usize,
    pub father: String,
    pub mother: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Worker {
    pub full_name: String,
    pub gender: &'static str,
    pub birth_place: &'static str,
    pub birth_date: NaiveDate,
}

fn date(year: i32, month: usize, day: usize) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month as u32 + 1, day as u32 + 1).unwrap_or_default()
}

fn address(number: usize) -> String {
    format!(
        "Jl. {} No. {}, RT {:02}/RW {:02}, {}",
        STREETS[number % STREETS.len()],
        number * 7 % 90 + 1,
        number % 8 + 1,
        number % 5 + 1,
        CITIES[number * 5 % CITIES.len()],
    )
}

/// The learner at `index`. `mix` differs per workspace, so two schools of one foundation do not
/// get the same people. `birth_year` follows the grade, `gender` the class when that is for boys
/// or girls only.
pub(super) fn learner(
    mix: usize,
    index: usize,
    birth_year: i32,
    one_faith: bool,
    gender: Option<&str>,
) -> Learner {
    // Some families have two children at the same school.
    let family = if matches!(index, 11 | 20 | 31) {
        index - 7
    } else {
        index
    };
    let surname = LAST_NAMES[(mix + family * 7) % LAST_NAMES.len()];
    // Boys and girls in changing order, about half each.
    let boy = gender.map_or(
        matches!(index % 7, 0 | 2 | 3 | 6) != (index / 7 % 2 == 1),
        |gender| gender == "L",
    );
    let first = if boy { &BOYS } else { &GIRLS }[(mix + index) % 40];
    let mut one = Learner {
        full_name: format!("{first} {surname}"),
        gender: if boy { "L" } else { "P" },
        religion: "ISLAM",
        birth_place: CITIES[(mix + family) % CITIES.len()],
        birth_date: date(birth_year, (index * 5 + mix) % 12, (index * 11 + mix) % 28),
        blood_type: BLOOD[(index * 3 + mix) % BLOOD.len()],
        address: address(mix + family),
        family,
        father: format!("{} {surname}", FATHERS[(mix + family) % FATHERS.len()]),
        mother: format!(
            "{} {}",
            MOTHERS[(mix + family) % MOTHERS.len()],
            LAST_NAMES[(mix + family * 7 + 13) % LAST_NAMES.len()]
        ),
    };
    if !one_faith
        && let Some((_, name, gender, religion, father, mother)) =
            OTHER_FAITHS.iter().find(|row| row.0 == index)
    {
        one.full_name = (*name).to_string();
        one.gender = gender;
        one.religion = religion;
        one.father = (*father).to_string();
        one.mother = (*mother).to_string();
    }
    one
}

/// The staff member at `index`, between 25 and 58 years old in `year`. `degree` follows the
/// name, as schools write it.
pub(super) fn worker(
    mix: usize,
    index: usize,
    year: i32,
    degree: &str,
    gender: Option<&str>,
) -> Worker {
    let man = gender.map_or(!matches!(index % 5, 1 | 3), |gender| gender == "L");
    let first = if man {
        FATHERS[(mix * 3 + index) % FATHERS.len()]
    } else {
        MOTHERS[(mix * 3 + index) % MOTHERS.len()]
    };
    let surname = LAST_NAMES[(mix + index * 11 + 5) % LAST_NAMES.len()];
    let name = format!("{first} {surname}");
    Worker {
        full_name: if degree.is_empty() {
            name
        } else {
            format!("{name}, {degree}")
        },
        gender: if man { "L" } else { "P" },
        birth_place: CITIES[(mix + index * 7) % CITIES.len()],
        birth_date: date(
            year - 25 - (index * 13 % 34) as i32,
            (index * 7 + mix) % 12,
            (index * 5 + mix) % 28,
        ),
    }
}

pub(super) fn job(index: usize) -> &'static str {
    JOBS[index % JOBS.len()]
}

pub(super) fn city(index: usize) -> &'static str {
    CITIES[index % CITIES.len()]
}

/// A number no operator hands out, so nothing can be sent to a real person by mistake.
pub(super) fn phone(number: usize) -> String {
    format!("0800{:08}", number % 100_000_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learners_of_one_school_have_their_own_names() {
        for mix in [0, 7, 39, 1234] {
            for one_faith in [true, false] {
                let all: Vec<Learner> = (0..36)
                    .map(|index| learner(mix, index, 2010, one_faith, None))
                    .collect();
                let names: std::collections::HashSet<&str> =
                    all.iter().map(|one| one.full_name.as_str()).collect();
                assert_eq!(names.len(), 36, "mix {mix}");
                let boys = all.iter().filter(|one| one.gender == "L").count();
                assert!((14..=22).contains(&boys), "mix {mix}: {boys}");
                assert_eq!(all.iter().all(|one| one.religion == "ISLAM"), one_faith);
                assert_eq!(all[4].father, all[11].father);
            }
        }
    }

    #[test]
    fn workers_are_adults_with_their_own_names() {
        for mix in [0, 11, 977] {
            let all: Vec<Worker> = (0..22)
                .map(|index| worker(mix, index, 2026, "S.Pd.", None))
                .collect();
            let names: std::collections::HashSet<&str> =
                all.iter().map(|one| one.full_name.as_str()).collect();
            assert_eq!(names.len(), 22);
            assert!(all.iter().all(|one| {
                let year: i32 = one.birth_date.format("%Y").to_string().parse().unwrap();
                (1967..=2001).contains(&year)
            }));
        }
    }
}
