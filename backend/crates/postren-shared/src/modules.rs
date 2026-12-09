use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModuleCategory {
    Finance,
    Operations,
    HumanResources,
    Governance,
    WebAndLearning,
    Education,
    HigherEducation,
}

/// All 34 independent Postren modules that can be installed or disabled per workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModuleCode {
    Invoicing,
    Accounting,
    Expenses,
    Wallet,
    Pos,
    Inventory,
    Assets,
    Employees,
    Recruitment,
    TimeOff,
    Payroll,
    Appraisals,
    Approvals,
    Sign,
    Letters,
    IdCards,
    Website,
    Blog,
    Elearning,
    Cbt,
    Library,
    Students,
    Attendance,
    Academic,
    TeachingModules,
    Counseling,
    StudentAffairs,
    Industry,
    Boarding,
    PddiktiConnector,
    Repository,
    Journal,
    QualityAssurance,
    LppmActivities,
}

impl ModuleCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Invoicing => "invoicing",
            Self::Accounting => "accounting",
            Self::Expenses => "expenses",
            Self::Wallet => "wallet",
            Self::Pos => "pos",
            Self::Inventory => "inventory",
            Self::Assets => "assets",
            Self::Employees => "employees",
            Self::Recruitment => "recruitment",
            Self::TimeOff => "time_off",
            Self::Payroll => "payroll",
            Self::Appraisals => "appraisals",
            Self::Approvals => "approvals",
            Self::Sign => "sign",
            Self::Letters => "letters",
            Self::IdCards => "id_cards",
            Self::Website => "website",
            Self::Blog => "blog",
            Self::Elearning => "elearning",
            Self::Cbt => "cbt",
            Self::Library => "library",
            Self::Students => "students",
            Self::Attendance => "attendance",
            Self::Academic => "academic",
            Self::TeachingModules => "teaching_modules",
            Self::Counseling => "counseling",
            Self::StudentAffairs => "student_affairs",
            Self::Industry => "industry",
            Self::Boarding => "boarding",
            Self::PddiktiConnector => "pddikti_connector",
            Self::Repository => "repository",
            Self::Journal => "journal",
            Self::QualityAssurance => "quality_assurance",
            Self::LppmActivities => "lppm_activities",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        ALL_MODULES.iter().copied().find(|m| m.as_str() == code)
    }

    pub const fn depends_on(self) -> &'static [Self] {
        match self {
            Self::Accounting => &[Self::Invoicing],
            Self::Expenses => &[Self::Employees, Self::Approvals],
            Self::Pos => &[Self::Invoicing, Self::Inventory],
            Self::Recruitment => &[Self::Employees],
            Self::TimeOff => &[Self::Employees, Self::Attendance],
            Self::Payroll => &[
                Self::Employees,
                Self::Attendance,
                Self::TimeOff,
                Self::Expenses,
            ],
            Self::Appraisals => &[Self::Employees],
            Self::Blog => &[Self::Website],
            Self::Academic => &[Self::Students, Self::Employees],
            Self::TeachingModules => &[Self::Academic, Self::Elearning],
            Self::Counseling => &[Self::Students, Self::Employees],
            Self::StudentAffairs => &[Self::Students, Self::Employees],
            Self::Industry => &[Self::Students],
            Self::Boarding => &[Self::Students],
            Self::PddiktiConnector => &[Self::Academic],
            // Tagihan menyimpan student_id dengan foreign key ke mod_students.
            Self::Invoicing => &[Self::Students],
            Self::Repository => &[Self::Academic],
            Self::QualityAssurance => &[Self::Academic],
            Self::LppmActivities => &[Self::Employees],
            Self::Library => &[Self::Students],
            Self::Elearning => &[Self::Academic, Self::Students],
            Self::Cbt => &[Self::Academic, Self::Students],
            Self::Letters => &[Self::Sign],
            Self::Wallet => &[Self::IdCards],
            _ => &[],
        }
    }

    /// Modul operasional satu unit pendidikan disembunyikan di ruang kerja Yayasan.
    pub const fn audience(self) -> ModuleAudience {
        match self {
            Self::Academic
            | Self::TeachingModules
            | Self::Counseling
            | Self::StudentAffairs
            | Self::Industry
            | Self::Boarding
            | Self::Elearning
            | Self::Cbt
            | Self::Library
            | Self::PddiktiConnector
            | Self::Repository
            | Self::Journal
            | Self::QualityAssurance
            | Self::LppmActivities => ModuleAudience::Unit,
            _ => ModuleAudience::Both,
        }
    }

    pub const fn manifest(self) -> ModuleManifest {
        let (name, summary, category) = match self {
            Self::Invoicing => (
                "Invoicing",
                "Tagihan SPP/Syahriah/UKT, Single Invoice lintas unit, & Payment Gateway",
                ModuleCategory::Finance,
            ),
            Self::Accounting => (
                "Accounting",
                "Buku besar ISAK 35 & SAK EP, RAPBS/RKAS, serta SPJ BOS (ARKAS/ERKAM)",
                ModuleCategory::Finance,
            ),
            Self::Expenses => (
                "Expenses",
                "Klaim pengeluaran operasional & reimbursement pegawai berfoto struk",
                ModuleCategory::Finance,
            ),
            Self::Wallet => (
                "Wallet & Tabungan",
                "Dompet Cashless (Kartu & Sidik Jari), Tabungan ber-target, & Bayar Tagihan",
                ModuleCategory::Finance,
            ),
            Self::Pos => (
                "Point of Sale",
                "Kasir kantin, koperasi, & toko dengan dukungan offline-first & Wallet",
                ModuleCategory::Operations,
            ),
            Self::Inventory => (
                "Inventory",
                "Stok multi-gudang (koperasi, dapur asrama, ATK) & potong stok otomatis",
                ModuleCategory::Operations,
            ),
            Self::Assets => (
                "Assets & Maintenance",
                "Inventaris QR Label, tiket kerusakan sarpras, & peminjaman aset/ruang",
                ModuleCategory::Operations,
            ),
            Self::Employees => (
                "Employees (GTK)",
                "Direktori SDM/GTK berbasis NIK, riwayat pendidikan/ijazah, & SK",
                ModuleCategory::HumanResources,
            ),
            Self::Recruitment => (
                "Recruitment",
                "Pipeline rekrutmen kanban hingga konversi 1-klik ke Employees",
                ModuleCategory::HumanResources,
            ),
            Self::TimeOff => (
                "Time Off",
                "Alokasi cuti tahunan (PTO) & izin yang terhubung ke Guru Pengganti",
                ModuleCategory::HumanResources,
            ),
            Self::Payroll => (
                "Payroll",
                "Slip gaji, honor mengajar & guru pengganti, serta employer costs",
                ModuleCategory::HumanResources,
            ),
            Self::Appraisals => (
                "Appraisals",
                "Evaluasi kinerja berkala & supervisi akademik pengajar",
                ModuleCategory::HumanResources,
            ),
            Self::Approvals => (
                "Approvals",
                "Mesin alur persetujuan dinamis berjenjang lintas unit",
                ModuleCategory::Governance,
            ),
            Self::Sign => (
                "Sign (E-Signature)",
                "Tanda tangan elektronik PDF bersegel SHA-256 & QR verifikasi",
                ModuleCategory::Governance,
            ),
            Self::Letters => (
                "Letters & Permits",
                "Pembuat surat resmi, SK, & surat perizinan otomatis",
                ModuleCategory::Governance,
            ),
            Self::IdCards => (
                "ID Card Studio",
                "Editor visual kartu 2 sisi CR80/kustom, cetak massal, E-Card, & RFID",
                ModuleCategory::Governance,
            ),
            Self::Website => (
                "Website",
                "Pembuat situs profil publik Yayasan/Lembaga & custom domain",
                ModuleCategory::WebAndLearning,
            ),
            Self::Blog => (
                "Blog",
                "Publikasi berita kegiatan, pengumuman, & artikel ber-SEO",
                ModuleCategory::WebAndLearning,
            ),
            Self::Elearning => (
                "LMS / E-Learning",
                "Ruang kelas harian (materi, tugas, pengumuman) & kursus daring",
                ModuleCategory::WebAndLearning,
            ),
            Self::Cbt => (
                "CBT",
                "Bank soal lintas unit, anti-curang SEB, Mode Lokal LAN, & Berita Acara",
                ModuleCategory::WebAndLearning,
            ),
            Self::Library => (
                "e-Perpus",
                "Katalog ISBN/DDC, sirkulasi/denda, bebas pustaka, & E-Book Reader",
                ModuleCategory::WebAndLearning,
            ),
            Self::Students => (
                "Students & PPDB",
                "Buku induk peserta didik berbasis NIK & PPDB Hibrida tersentral/terpisah",
                ModuleCategory::Education,
            ),
            Self::Attendance => (
                "Attendance",
                "Presensi QR/RFID, GPS Selfie, Fingerprint, & Wajah AI (group photo)",
                ModuleCategory::Education,
            ),
            Self::Academic => (
                "Academic / SIAKAD",
                "Multi-Level/Peminatan/Rombel/Prodi, Multi-Kurikulum, Jadwal, Nilai, Rapor, TA, & KKN",
                ModuleCategory::Education,
            ),
            Self::TeachingModules => (
                "Modul Ajar & AI",
                "Perangkat ajar lengkap 1-klik (CP/ATP/RPP/LKPD) + AI Generator ke LMS",
                ModuleCategory::Education,
            ),
            Self::Counseling => (
                "Bimbingan Konseling",
                "Booking konseling, early warning otomatis, minat-bakat, & home visit",
                ModuleCategory::Education,
            ),
            Self::StudentAffairs => (
                "Kesiswaan & E-Vote",
                "Poin, SP, ekstrakurikuler/SKPI, OSIS/OPPM/BEM, & E-Voting anonim",
                ModuleCategory::Education,
            ),
            Self::Industry => (
                "Industri / DU-DI",
                "Mitra DU/DI, PKL/Magang, Jurnal Harian foto+GPS, & BKK",
                ModuleCategory::Education,
            ),
            Self::Boarding => (
                "Boarding & Pesantren",
                "Asrama putra/putri, Tahfidz, kitab, izin pulang QR, & Poskestren",
                ModuleCategory::Education,
            ),
            Self::PddiktiConnector => (
                "Konektor Neo Feeder",
                "Sinkronisasi API dua arah Neo Feeder PDDIKTI & EMIS Pendis + Excel",
                ModuleCategory::HigherEducation,
            ),
            Self::Repository => (
                "Repository Kampus",
                "Institutional Repository OAI-PMH & Dublin Core (auto-ingest TA)",
                ModuleCategory::HigherEducation,
            ),
            Self::Journal => (
                "Portal Jurnal Ilmiah",
                "Manajemen jurnal OJS-style double-blind review & DOI Crossref",
                ModuleCategory::HigherEducation,
            ),
            Self::QualityAssurance => (
                "SPMI & SPME",
                "Audit Mutu Internal (PPEPP) & Auto-Populasi LKPS BAN-PT/LAM",
                ModuleCategory::HigherEducation,
            ),
            Self::LppmActivities => (
                "LPPM & Kegiatan",
                "Hibah penelitian/PkM, HKI, BKD SISTER, & LPJ kegiatan ke SPMI",
                ModuleCategory::HigherEducation,
            ),
        };

        ModuleManifest {
            code: self,
            name,
            summary,
            category,
            depends_on: self.depends_on(),
        }
    }
}

/// Ruang kerja tempat sebuah modul masuk akal dipasang.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModuleAudience {
    /// Relevan untuk Yayasan (lintas unit) maupun lembaga pendidikan.
    Both,
    /// Operasional satu unit pendidikan (akademik, siswa, asrama, kampus).
    Unit,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct ModuleManifest {
    pub code: ModuleCode,
    pub name: &'static str,
    pub summary: &'static str,
    pub category: ModuleCategory,
    pub depends_on: &'static [ModuleCode],
}

pub const ALL_MODULES: [ModuleCode; 34] = [
    ModuleCode::Invoicing,
    ModuleCode::Accounting,
    ModuleCode::Expenses,
    ModuleCode::Wallet,
    ModuleCode::Pos,
    ModuleCode::Inventory,
    ModuleCode::Assets,
    ModuleCode::Employees,
    ModuleCode::Recruitment,
    ModuleCode::TimeOff,
    ModuleCode::Payroll,
    ModuleCode::Appraisals,
    ModuleCode::Approvals,
    ModuleCode::Sign,
    ModuleCode::Letters,
    ModuleCode::IdCards,
    ModuleCode::Website,
    ModuleCode::Blog,
    ModuleCode::Elearning,
    ModuleCode::Cbt,
    ModuleCode::Library,
    ModuleCode::Students,
    ModuleCode::Attendance,
    ModuleCode::Academic,
    ModuleCode::TeachingModules,
    ModuleCode::Counseling,
    ModuleCode::StudentAffairs,
    ModuleCode::Industry,
    ModuleCode::Boarding,
    ModuleCode::PddiktiConnector,
    ModuleCode::Repository,
    ModuleCode::Journal,
    ModuleCode::QualityAssurance,
    ModuleCode::LppmActivities,
];

pub fn all_manifests() -> Vec<ModuleManifest> {
    ALL_MODULES.iter().map(|m| m.manifest()).collect()
}

/// Resolves transitive dependencies in topological order so prerequisites install first (BR-MOD-01).
pub fn resolve_install_order(target: ModuleCode) -> Vec<ModuleCode> {
    fn visit(node: ModuleCode, visited: &mut HashSet<ModuleCode>, out: &mut Vec<ModuleCode>) {
        if visited.contains(&node) {
            return;
        }
        visited.insert(node);
        for &dep in node.depends_on() {
            visit(dep, visited, out);
        }
        out.push(node);
    }

    let mut visited = HashSet::new();
    let mut order = Vec::new();
    visit(target, &mut visited, &mut order);
    order
}

/// Finds currently enabled modules that depend on `target`, blocking unsafe disablement (BR-MOD-02).
pub fn find_active_dependents(
    target: ModuleCode,
    active_modules: &HashSet<ModuleCode>,
) -> Vec<ModuleCode> {
    active_modules
        .iter()
        .copied()
        .filter(|&m| m != target && m.depends_on().contains(&target))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_payroll_dependencies_in_order() {
        let order = resolve_install_order(ModuleCode::Payroll);
        assert!(order.contains(&ModuleCode::Employees));
        assert!(order.contains(&ModuleCode::Attendance));
        assert!(order.contains(&ModuleCode::TimeOff));
        assert!(order.contains(&ModuleCode::Expenses));
        assert_eq!(order.last(), Some(&ModuleCode::Payroll));
    }

    #[test]
    fn invoicing_installs_students_first() {
        let order = resolve_install_order(ModuleCode::Invoicing);
        let position = |module: ModuleCode| {
            order
                .iter()
                .position(|&m| m == module)
                .expect("modul ada di urutan pemasangan")
        };
        assert!(position(ModuleCode::Students) < position(ModuleCode::Invoicing));
    }

    // Setiap prasyarat harus terpasang sebelum modul yang membutuhkannya (BR-MOD-01).
    #[test]
    fn every_dependency_precedes_its_dependent() {
        for module in ALL_MODULES {
            let order = resolve_install_order(module);
            let position = |target: ModuleCode| {
                order
                    .iter()
                    .position(|&m| m == target)
                    .expect("modul ada di urutan pemasangan")
            };
            for &dependency in module.depends_on() {
                assert!(
                    position(dependency) < position(module),
                    "{} harus terpasang sebelum {}",
                    dependency.as_str(),
                    module.as_str()
                );
            }
        }
    }

    #[test]
    fn blocks_disabling_employees_when_payroll_active() {
        let active = HashSet::from([
            ModuleCode::Employees,
            ModuleCode::Attendance,
            ModuleCode::TimeOff,
            ModuleCode::Payroll,
        ]);
        let dependents = find_active_dependents(ModuleCode::Employees, &active);
        assert!(dependents.contains(&ModuleCode::Payroll));
        assert!(dependents.contains(&ModuleCode::TimeOff));
    }

    // Modul Yayasan tidak boleh menarik modul unit lewat prasyarat otomatis.
    #[test]
    fn foundation_modules_never_pull_unit_modules() {
        for module in ALL_MODULES {
            if module.audience() == ModuleAudience::Unit {
                continue;
            }
            for dependency in resolve_install_order(module) {
                assert_eq!(
                    dependency.audience(),
                    ModuleAudience::Both,
                    "{} menarik modul unit {}",
                    module.as_str(),
                    dependency.as_str()
                );
            }
        }
    }

    #[test]
    fn parses_all_34_module_codes() {
        assert_eq!(ALL_MODULES.len(), 34);
        for m in ALL_MODULES {
            assert_eq!(ModuleCode::parse(m.as_str()), Some(m));
        }
    }
}
