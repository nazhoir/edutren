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
    /// Connectors and integrations with outside services (Dapodik/EMIS, WhatsApp, API).
    Integration,
}

impl ModuleCategory {
    /// Catalog display order: finance → operations → HR → governance →
    /// web & learning → education → higher education.
    pub const fn rank(self) -> u8 {
        match self {
            Self::Finance => 0,
            Self::Operations => 1,
            Self::HumanResources => 2,
            Self::Governance => 3,
            Self::WebAndLearning => 4,
            Self::Education => 5,
            Self::HigherEducation => 6,
            Self::Integration => 7,
        }
    }
}

/// The catalog is split in two: core modules (master data referenced by other modules) and
/// plugins (additions on top of them).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ModuleTier {
    Core,
    Plugin,
}

impl ModuleTier {
    pub const fn rank(self) -> u8 {
        match self {
            Self::Core => 0,
            Self::Plugin => 1,
        }
    }
}

/// All 64 independent Edutren modules that can be installed or disabled per workspace.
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
    Evote,
    Industry,
    Boarding,
    Courses,
    PddiktiConnector,
    Repository,
    Journal,
    QualityAssurance,
    LppmActivities,
    // Features that already existed in a parent module, now modules of their own (tables stay in the
    // parent schema; for the gate see `crate::facets`).
    Timetable,
    ReportCards,
    CourseRegistration,
    Thesis,
    Admissions,
    Tahfidz,
    Permits,
    Health,
    Discipline,
    Payments,
    QuestionBank,
    LecturerWorkload,
    // New modules.
    Alumni,
    Installments,
    CashlessCard,
    Ziswaf,
    Cooperative,
    ParentShop,
    GuestHouse,
    Kiosk,
    Transport,
    FrontOffice,
    Obe,
    OpenApi,
    // Integrasi layanan luar: tahap rencana, kode dasar saja.
    DapodikEmis,
    Whatsapp,
    AiAssistant,
    /// Accounts, units, and groups in Google Workspace.
    GoogleWorkspace,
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
            Self::Evote => "evote",
            Self::Industry => "industry",
            Self::Boarding => "boarding",
            Self::Courses => "courses",
            Self::PddiktiConnector => "pddikti_connector",
            Self::Repository => "repository",
            Self::Journal => "journal",
            Self::QualityAssurance => "quality_assurance",
            Self::LppmActivities => "lppm_activities",
            Self::Timetable => "timetable",
            Self::ReportCards => "report_cards",
            Self::CourseRegistration => "course_registration",
            Self::Thesis => "thesis",
            Self::Admissions => "admissions",
            Self::Tahfidz => "tahfidz",
            Self::Permits => "permits",
            Self::Health => "health",
            Self::Discipline => "discipline",
            Self::Payments => "payments",
            Self::QuestionBank => "question_bank",
            Self::LecturerWorkload => "lecturer_workload",
            Self::Alumni => "alumni",
            Self::Installments => "installments",
            Self::CashlessCard => "cashless_card",
            Self::Ziswaf => "ziswaf",
            Self::Cooperative => "cooperative",
            Self::ParentShop => "parent_shop",
            Self::GuestHouse => "guest_house",
            Self::Kiosk => "kiosk",
            Self::Transport => "transport",
            Self::FrontOffice => "front_office",
            Self::Obe => "obe",
            Self::OpenApi => "open_api",
            Self::DapodikEmis => "dapodik_emis",
            Self::Whatsapp => "whatsapp",
            Self::AiAssistant => "ai_assistant",
            Self::GoogleWorkspace => "google_workspace",
        }
    }

    pub fn parse(code: &str) -> Option<Self> {
        ALL_MODULES.iter().copied().find(|m| m.as_str() == code)
    }

    /// Module key in the Edutren site and dashboard (`packages/data/modules.json` in the
    /// site repo): the code with `-` as the separator. The two lists are compared by tests
    /// through `docs/modules/catalog.json`.
    pub fn catalog_key(self) -> String {
        self.as_str().replace('_', "-")
    }

    /// The reverse of [`Self::catalog_key`]. Module codes (`snake_case`) are accepted too,
    /// and so are the keys the site used before 2026-12: licenses signed back then keep them.
    pub fn from_catalog_key(key: &str) -> Option<Self> {
        match key {
            "e-vote" => Some(Self::Evote),
            "research" => Some(Self::LppmActivities),
            "qa" => Some(Self::QualityAssurance),
            "pddikti" => Some(Self::PddiktiConnector),
            _ => Self::parse(&key.replace('-', "_")),
        }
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
            Self::Evote => &[Self::Students],
            Self::Industry => &[Self::Students],
            Self::Boarding => &[Self::Students],
            Self::Courses => &[Self::Students],
            Self::PddiktiConnector => &[Self::Academic],
            // Bills store student_id with a foreign key to mod_students.
            Self::Invoicing => &[Self::Students],
            Self::Repository => &[Self::Academic],
            Self::QualityAssurance => &[Self::Academic],
            Self::LppmActivities => &[Self::Employees],
            Self::Library => &[Self::Students],
            Self::Elearning => &[Self::Academic, Self::Students],
            Self::Cbt => &[Self::Academic, Self::Students],
            Self::Letters => &[Self::Sign],
            Self::Wallet => &[Self::IdCards],
            Self::Timetable => &[Self::Academic],
            Self::ReportCards => &[Self::Academic],
            Self::CourseRegistration => &[Self::Academic],
            Self::Thesis => &[Self::Academic],
            Self::Admissions => &[Self::Students],
            Self::Tahfidz => &[Self::Boarding],
            Self::Permits => &[Self::Boarding],
            Self::Health => &[Self::Boarding],
            Self::Discipline => &[Self::Students],
            Self::Payments => &[Self::Invoicing],
            Self::QuestionBank => &[Self::Cbt],
            Self::LecturerWorkload => &[Self::LppmActivities],
            Self::Alumni => &[Self::Students],
            Self::Installments => &[Self::Invoicing],
            Self::CashlessCard => &[Self::Wallet],
            Self::Obe => &[Self::Academic],
            Self::DapodikEmis => &[Self::Students],
            _ => &[],
        }
    }

    /// Why a module of the catalogue cannot be used by anyone yet: its outside service is not
    /// connected, so installing it would only show settings that change nothing.
    pub const fn not_ready(self) -> Option<&'static str> {
        match self {
            Self::DapodikEmis => {
                Some("Belum tersedia. Sambungan ke Dapodik dan EMIS masih disiapkan.")
            }
            Self::Whatsapp => Some("Belum tersedia. Pengiriman WhatsApp masih disiapkan."),
            Self::AiAssistant => Some("Belum tersedia. Asisten AI masih disiapkan."),
            _ => None,
        }
    }

    /// Core modules are master data referenced by other modules. The rest are plugins.
    pub const fn tier(self) -> ModuleTier {
        match self {
            Self::Students
            | Self::Employees
            | Self::Academic
            | Self::Invoicing
            | Self::Approvals => ModuleTier::Core,
            _ => ModuleTier::Plugin,
        }
    }

    pub const fn manifest(self) -> ModuleManifest {
        let (name, summary, category) = match self {
            Self::Invoicing => (
                "Tagihan",
                "Tagihan SPP/Syahriah/UKT, Single Invoice lintas unit, & Payment Gateway",
                ModuleCategory::Finance,
            ),
            Self::Accounting => (
                "Akuntansi",
                "Jurnal otomatis dari modul lain, buku besar, laporan ISAK 35 & SAK EP, dan anggaran RAPBS/RKAS",
                ModuleCategory::Finance,
            ),
            Self::Expenses => (
                "Pengeluaran",
                "Klaim pengeluaran operasional & reimbursement pegawai berfoto struk",
                ModuleCategory::Finance,
            ),
            Self::Wallet => (
                "Tabungan",
                "Dompet Cashless (Kartu & Sidik Jari), Tabungan ber-target, & Bayar Tagihan",
                ModuleCategory::Finance,
            ),
            Self::Pos => (
                "Kasir & Kantin",
                "Kasir kantin, koperasi, & toko: tunai atau dompet siswa, shift kasir, titip jual, dan pembatalan",
                ModuleCategory::Operations,
            ),
            Self::Inventory => (
                "Inventaris",
                "Stok multi-gudang (koperasi, dapur asrama, ATK) & potong stok otomatis",
                ModuleCategory::Operations,
            ),
            Self::Assets => (
                "Aset & Pemeliharaan",
                "Inventaris QR Label, tiket kerusakan sarpras, & peminjaman aset/ruang",
                ModuleCategory::Operations,
            ),
            Self::Employees => (
                "GTK",
                "Direktori SDM/GTK berbasis NIK, riwayat pendidikan/ijazah, & SK",
                ModuleCategory::HumanResources,
            ),
            Self::Recruitment => (
                "Rekrutmen",
                "Pipeline rekrutmen kanban hingga konversi 1-klik ke Employees",
                ModuleCategory::HumanResources,
            ),
            Self::TimeOff => (
                "Cuti",
                "Alokasi cuti tahunan (PTO) & izin yang terhubung ke Guru Pengganti",
                ModuleCategory::HumanResources,
            ),
            Self::Payroll => (
                "Penggajian",
                "Slip gaji, honor mengajar & guru pengganti, serta potongan dan klaim biaya",
                ModuleCategory::HumanResources,
            ),
            Self::Appraisals => (
                "Penilaian Kinerja",
                "Evaluasi kinerja berkala & supervisi akademik pengajar",
                ModuleCategory::HumanResources,
            ),
            Self::Approvals => (
                "Persetujuan",
                "Mesin alur persetujuan dinamis berjenjang lintas unit",
                ModuleCategory::Governance,
            ),
            Self::Sign => (
                "Tanda Tangan Elektronik",
                "Tanda tangan elektronik PDF bersegel SHA-256 & QR verifikasi",
                ModuleCategory::Governance,
            ),
            Self::Letters => (
                "Persuratan & Perizinan",
                "Pembuat surat resmi, SK, & surat perizinan otomatis",
                ModuleCategory::Governance,
            ),
            Self::IdCards => (
                "Kartu Identitas",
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
                "LMS",
                "Ruang kelas harian (materi, tugas, pengumuman) & kursus daring",
                ModuleCategory::WebAndLearning,
            ),
            Self::Cbt => (
                "Ujian CBT",
                "Bank soal bersama antarunit, ujian bertoken, catatan pindah layar, nilai otomatis, & berita acara",
                ModuleCategory::WebAndLearning,
            ),
            Self::Library => (
                "e-Perpus",
                "Katalog buku, eksemplar berbarkode, peminjaman, catatan denda, & e-book",
                ModuleCategory::WebAndLearning,
            ),
            Self::Students => (
                "Data Siswa",
                "Buku induk peserta didik berbasis NIK & PPDB Hibrida tersentral/terpisah",
                ModuleCategory::Education,
            ),
            Self::Attendance => (
                "Presensi",
                "Presensi siswa per kelas, presensi pegawai lewat GPS di ponsel, sidik jari, & anjungan kartu",
                ModuleCategory::Education,
            ),
            Self::Academic => (
                "SIAKAD",
                "Multi-Level/Peminatan/Rombel/Prodi, Multi-Kurikulum, Jadwal, Nilai, Rapor, TA, & KKN",
                ModuleCategory::Education,
            ),
            Self::TeachingModules => (
                "Modul Ajar",
                "Perangkat ajar lengkap (tujuan, kegiatan, asesmen, media), persetujuan, dan terbit ke LMS",
                ModuleCategory::Education,
            ),
            Self::Counseling => (
                "BK",
                "Permintaan konseling, kasus, sesi, asesmen, kunjungan rumah, & surat panggilan",
                ModuleCategory::Education,
            ),
            Self::StudentAffairs => (
                "Kesiswaan",
                "Poin, SP, ekstrakurikuler/SKPI, & OSIS/OPPM/BEM",
                ModuleCategory::Education,
            ),
            Self::Evote => (
                "E-Vote",
                "Pemilihan elektronik anonim: DPT, surat suara, & hasil tersegel",
                ModuleCategory::Education,
            ),
            Self::Industry => (
                "Industri/DU-DI",
                "Mitra DU/DI, PKL/Magang, Jurnal Harian foto+GPS, & BKK",
                ModuleCategory::Education,
            ),
            Self::Boarding => (
                "Asrama & Kamar",
                "Asrama putra/putri, Tahfidz, kitab, izin pulang QR, & Poskestren",
                ModuleCategory::Education,
            ),
            Self::PddiktiConnector => (
                "Konektor Neo Feeder",
                "Kirim data ke Neo Feeder PDDIKTI & EMIS Pendis, periksa sebelum kirim, dan impor CSV",
                ModuleCategory::HigherEducation,
            ),
            Self::Repository => (
                "Repositori",
                "Repositori karya ilmiah dengan OAI-PMH & Dublin Core, termasuk tugas akhir",
                ModuleCategory::HigherEducation,
            ),
            Self::Journal => (
                "Portal Jurnal",
                "Jurnal, terbitan, naskah, dan telaah sejawat tertutup ganda",
                ModuleCategory::HigherEducation,
            ),
            Self::QualityAssurance => (
                "SPMI & Akreditasi",
                "Audit Mutu Internal (PPEPP) & data LKPS untuk BAN-PT/LAM",
                ModuleCategory::HigherEducation,
            ),
            Self::LppmActivities => (
                "LPPM & Kegiatan",
                "Hibah penelitian/PkM, HKI, ringkasan BKD, & kegiatan kampus sebagai bukti SPMI",
                ModuleCategory::HigherEducation,
            ),
            Self::Courses => (
                "Kursus/LKP",
                "Program kursus, unit kompetensi, angkatan, presensi sesi, sertifikat & penyaluran",
                ModuleCategory::Education,
            ),
            Self::Timetable => (
                "Jadwal Pelajaran",
                "Penyusunan jadwal pelajaran tanpa bentrok, lengkap dengan usulan guru pengganti",
                ModuleCategory::Education,
            ),
            Self::ReportCards => (
                "Rapor",
                "Rapor format Kurikulum Merdeka, RDM madrasah, dan diniyah pesantren dari satu data nilai",
                ModuleCategory::Education,
            ),
            Self::CourseRegistration => (
                "Perkuliahan & KRS",
                "Pengisian KRS, perkuliahan, KHS, dan transkrip mahasiswa",
                ModuleCategory::HigherEducation,
            ),
            Self::Thesis => (
                "Tugas Akhir & Wisuda",
                "Pengajuan judul, bimbingan, sidang, yudisium, sampai wisuda",
                ModuleCategory::HigherEducation,
            ),
            Self::Admissions => (
                "PPDB & PMB Online",
                "Penerimaan siswa, santri, dan mahasiswa baru dari pendaftaran sampai daftar ulang",
                ModuleCategory::Education,
            ),
            Self::Tahfidz => (
                "Tahfidz & Hafalan",
                "Setoran hafalan, halaqah, murajaah, target juz, dan ujian tahfidz",
                ModuleCategory::Education,
            ),
            Self::Permits => (
                "Perizinan & Kunjungan",
                "Izin keluar, izin pulang dengan kode QR, dan jadwal kunjungan wali",
                ModuleCategory::Education,
            ),
            Self::Health => (
                "Kesehatan Santri",
                "Riwayat kesehatan, layanan poskestren/UKS, dan kabar sakit ke wali",
                ModuleCategory::Education,
            ),
            Self::Discipline => (
                "Poin Pelanggaran & Pengasuhan",
                "Poin pelanggaran dan prestasi, batas sanksi, dan surat peringatan",
                ModuleCategory::Education,
            ),
            Self::Payments => (
                "Pembayaran Online",
                "Pembayaran lewat VA, QRIS, e-wallet, dan minimarket dengan Payment Gateway",
                ModuleCategory::Finance,
            ),
            Self::QuestionBank => (
                "Bank Soal & Konten Belajar",
                "Bank soal yang bisa dipakai bersama antar guru dan antar unit",
                ModuleCategory::WebAndLearning,
            ),
            Self::LecturerWorkload => (
                "BKD Dosen",
                "Laporan beban kerja dosen dari data mengajar, penelitian, dan publikasi",
                ModuleCategory::HigherEducation,
            ),
            Self::Alumni => (
                "Alumni & Tracer Study",
                "Data alumni, kabar karier, serta lowongan dan acara alumni",
                ModuleCategory::Education,
            ),
            Self::Installments => (
                "Cicilan & Tunggakan",
                "Rencana cicilan tagihan, jadwal jatuh tempo, dan pantauan tunggakan",
                ModuleCategory::Finance,
            ),
            Self::CashlessCard => (
                "Kartu Non-Tunai & Uang Saku",
                "Kartu, gelang, atau QR untuk jajan dengan batas belanja harian dari wali",
                ModuleCategory::Finance,
            ),
            Self::Ziswaf => (
                "ZISWAF & Donasi",
                "Penerimaan dan penyaluran zakat, infak, sedekah, wakaf, dan donasi program",
                ModuleCategory::Finance,
            ),
            Self::Cooperative => (
                "Koperasi & Unit Usaha",
                "Anggota koperasi, simpanan pokok/wajib/sukarela, dan pinjaman anggota",
                ModuleCategory::Finance,
            ),
            Self::ParentShop => (
                "Toko Online Wali",
                "Katalog kebutuhan santri yang dipesan wali dan disiapkan koperasi",
                ModuleCategory::Operations,
            ),
            Self::GuestHouse => (
                "Penginapan Tamu",
                "Kamar tamu dan pemesanan untuk wali yang berkunjung",
                ModuleCategory::Operations,
            ),
            Self::Kiosk => (
                "Anjungan Mandiri",
                "Perangkat layar mandiri untuk cek saldo, jadwal, dan presensi kegiatan",
                ModuleCategory::Operations,
            ),
            Self::Transport => (
                "Antar Jemput",
                "Armada, rute antar jemput, penumpang, dan kehadiran di kendaraan",
                ModuleCategory::Operations,
            ),
            Self::FrontOffice => (
                "Buku Tamu",
                "Pencatatan tamu yang datang dan pegawai yang dituju",
                ModuleCategory::Operations,
            ),
            Self::Obe => (
                "Kurikulum OBE",
                "Pemetaan capaian lulusan ke mata kuliah dan ketercapaiannya",
                ModuleCategory::HigherEducation,
            ),
            Self::OpenApi => (
                "API & Webhook",
                "Langganan webhook untuk menyambungkan aplikasi lain yang dipakai lembaga",
                ModuleCategory::Integration,
            ),
            Self::DapodikEmis => (
                "Konektor Dapodik & EMIS",
                "Penyamaan data siswa, GTK, dan rombel dengan Dapodik dan EMIS (tahap rencana)",
                ModuleCategory::Integration,
            ),
            Self::Whatsapp => (
                "Notifikasi WhatsApp",
                "Kabar tagihan, presensi, izin, dan pengumuman ke WhatsApp (tahap rencana)",
                ModuleCategory::Integration,
            ),
            Self::AiAssistant => (
                "Asisten AI",
                "Jawaban cepat untuk pertanyaan rutin sesuai hak akses (tahap rencana)",
                ModuleCategory::Integration,
            ),
            Self::GoogleWorkspace => (
                "Google Workspace",
                "Akun email Google siswa dan pegawai: buat massal, atur ulang kata sandi, grup, dan penangguhan",
                ModuleCategory::Integration,
            ),
        };

        ModuleManifest {
            code: self,
            name,
            summary,
            category,
            tier: self.tier(),
            depends_on: self.depends_on(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
pub struct ModuleManifest {
    pub code: ModuleCode,
    pub name: &'static str,
    pub summary: &'static str,
    pub category: ModuleCategory,
    pub tier: ModuleTier,
    pub depends_on: &'static [ModuleCode],
}

pub const ALL_MODULES: [ModuleCode; 64] = [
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
    ModuleCode::Evote,
    ModuleCode::Industry,
    ModuleCode::Boarding,
    ModuleCode::Courses,
    ModuleCode::PddiktiConnector,
    ModuleCode::Repository,
    ModuleCode::Journal,
    ModuleCode::QualityAssurance,
    ModuleCode::LppmActivities,
    ModuleCode::Timetable,
    ModuleCode::ReportCards,
    ModuleCode::CourseRegistration,
    ModuleCode::Thesis,
    ModuleCode::Admissions,
    ModuleCode::Tahfidz,
    ModuleCode::Permits,
    ModuleCode::Health,
    ModuleCode::Discipline,
    ModuleCode::Payments,
    ModuleCode::QuestionBank,
    ModuleCode::LecturerWorkload,
    ModuleCode::Alumni,
    ModuleCode::Installments,
    ModuleCode::CashlessCard,
    ModuleCode::Ziswaf,
    ModuleCode::Cooperative,
    ModuleCode::ParentShop,
    ModuleCode::GuestHouse,
    ModuleCode::Kiosk,
    ModuleCode::Transport,
    ModuleCode::FrontOffice,
    ModuleCode::Obe,
    ModuleCode::OpenApi,
    ModuleCode::DapodikEmis,
    ModuleCode::Whatsapp,
    ModuleCode::AiAssistant,
    ModuleCode::GoogleWorkspace,
];

pub fn all_manifests() -> Vec<ModuleManifest> {
    ALL_MODULES.iter().map(|m| m.manifest()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Prerequisites are metadata only: no module is locked out of installation.
    #[test]
    fn every_module_declares_valid_dependency_codes() {
        for module in ALL_MODULES {
            for dependency in module.depends_on() {
                assert!(ALL_MODULES.contains(dependency));
                assert_ne!(dependency, &module);
            }
        }
    }

    #[test]
    fn catalog_keys_round_trip() {
        for m in ALL_MODULES {
            assert_eq!(ModuleCode::from_catalog_key(&m.catalog_key()), Some(m));
        }
        assert_eq!(
            ModuleCode::from_catalog_key("e-vote"),
            Some(ModuleCode::Evote)
        );
        assert_eq!(
            ModuleCode::from_catalog_key("question-bank"),
            Some(ModuleCode::QuestionBank)
        );
        assert_eq!(
            ModuleCode::from_catalog_key("research"),
            Some(ModuleCode::LppmActivities)
        );
        assert_eq!(ModuleCode::from_catalog_key("federation"), None);
    }

    #[test]
    fn parses_all_module_codes() {
        assert_eq!(ALL_MODULES.len(), 64);
        for m in ALL_MODULES {
            assert_eq!(ModuleCode::parse(m.as_str()), Some(m));
        }
    }
}
