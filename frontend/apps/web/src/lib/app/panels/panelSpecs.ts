// Declarative specs for the 16 remaining detail panels served by `SmartDetailPanel.svelte`.
// Every `fetchPath` references a real backend route verified against the Rust routers.

export interface SmartPanelSpec {
	title: string;
	description: string;
	kind: "fetch-list" | "depreciation" | "json-preview" | "summary-card" | "journal-lines";
	fetchPath?: string; // supports `{id}` placeholder
	fetchFilterKey?: string;
	jsonField?: string;
	highlightFields?: Array<{ key: string; label: string; money?: boolean; date?: boolean }>;
	printable?: boolean;
}

export const SMART_PANEL_SPECS: Record<string, SmartPanelSpec> = {
	"courses/batch": {
		title: "Ringkasan sesi & jadwal angkatan",
		description: "Daftar sesi tatap muka atau daring yang tercatat pada angkatan ini.",
		kind: "fetch-list",
		fetchPath: "/rows/courses/crs_sessions",
		fetchFilterKey: "batch_id",
		highlightFields: [
			{ key: "code", label: "Kode angkatan" },
			{ key: "starts_on", label: "Mulai", date: true },
			{ key: "ends_on", label: "Selesai", date: true },
		],
	},
	"courses/session-attendance": {
		title: "Presensi sesi kursus",
		description: "Kehadiran peserta pada sesi ini.",
		kind: "fetch-list",
		fetchPath: "/rows/courses/crs_session_attendance",
		fetchFilterKey: "session_id",
	},
	"courses/certificate": {
		title: "Pratinjau sertifikat kelulusan",
		description: "Identitas dan nomor sertifikat siap cetak atau diverifikasi.",
		kind: "summary-card",
		highlightFields: [
			{ key: "certificate_number", label: "Nomor sertifikat" },
			{ key: "student_id", label: "ID Peserta" },
			{ key: "batch_id", label: "ID Angkatan" },
			{ key: "issued_on", label: "Tanggal terbit", date: true },
			{ key: "status", label: "Status" },
		],
		printable: true,
	},
	"students/summary": {
		title: "Riwayat mutasi peserta didik",
		description: "Catatan perpindahan, keluar, atau pindah lembaga terkait siswa ini.",
		kind: "fetch-list",
		fetchPath: "/students/transfers",
		fetchFilterKey: "student_id",
	},
	"academic/group-summary": {
		title: "Jadwal rombongan belajar",
		description: "Jadwal mata pelajaran yang terhubung ke rombel ini.",
		kind: "fetch-list",
		fetchPath: "/academic/schedules",
		fetchFilterKey: "study_group_id",
	},
	"teaching_modules/preview": {
		title: "Pratinjau isi modul ajar",
		description: "Struktur konten modul ajar yang tersimpan (JSON terformat).",
		kind: "json-preview",
		jsonField: "content",
		highlightFields: [
			{ key: "title", label: "Judul" },
			{ key: "status", label: "Status" },
		],
		printable: true,
	},
	"accounting/journal-lines": {
		title: "Keseimbangan baris jurnal",
		description: "Pemeriksaan debit, kredit, dan rincian baris ayat jurnal ini.",
		kind: "journal-lines",
		jsonField: "lines",
		printable: true,
	},
	"approvals/steps": {
		title: "Detail langkah persetujuan",
		description: "Posisi tahap, peran penyetuju, catatan keputusan, dan muatan permintaan.",
		kind: "json-preview",
		jsonField: "payload",
		highlightFields: [
			{ key: "module_code", label: "Modul" },
			{ key: "stage", label: "Tahap" },
			{ key: "current_step", label: "Langkah aktif" },
			{ key: "approver_role", label: "Peran penyetuju" },
			{ key: "decision_note", label: "Catatan keputusan" },
		],
	},
	"letters/template-preview": {
		title: "Pratinjau templat surat",
		description: "Isi templat beserta penanda variabel sebelum digunakan di editor surat.",
		kind: "json-preview",
		jsonField: "body",
		highlightFields: [
			{ key: "code", label: "Kode klasifikasi" },
			{ key: "name", label: "Nama templat" },
		],
		printable: true,
	},
	"pddikti/job-errors": {
		title: "Hasil pra-validasi & log error job",
		description: "Ringkasan jumlah baris, status pengiriman, dan daftar error per baris.",
		kind: "json-preview",
		jsonField: "errors",
		highlightFields: [
			{ key: "direction", label: "Arah sinkron" },
			{ key: "total_rows", label: "Total baris" },
			{ key: "error_rows", label: "Baris error" },
			{ key: "transport_status", label: "Status transport" },
			{ key: "transport_attempts", label: "Percobaan kirim" },
			{ key: "last_error", label: "Error terakhir" },
		],
	},
	"qa/lkps": {
		title: "Ringkasan LKPS & ledger akreditasi",
		description: "Instrumen, skor, dan data terstruktur akreditasi (ledger).",
		kind: "json-preview",
		jsonField: "ledger",
		highlightFields: [
			{ key: "instrument", label: "Instrumen" },
			{ key: "status", label: "Status" },
			{ key: "score", label: "Skor" },
		],
		printable: true,
	},
	"employees/assignments": {
		title: "Riwayat pendidikan pegawai",
		description: "Data pendidikan formal pegawai yang terdaftar pada server.",
		kind: "fetch-list",
		fetchPath: "/employees/{id}/educations",
	},
	"payroll/run-summary": {
		title: "Ringkasan slip gaji periode ini",
		description: "Rekap bruto, potongan BPJS & PPh 21, dan total THP untuk periode gaji ini.",
		kind: "fetch-list",
		fetchPath: "/payroll/payslips",
		fetchFilterKey: "run_id",
		printable: true,
	},
	"assets/depreciation": {
		title: "Kalkulasi penyusutan aset",
		description: "Nilai buku dan penyusutan garis lurus berdasarkan harga perolehan dan umur manfaat.",
		kind: "depreciation",
		printable: true,
	},
	"cbt/question-preview": {
		title: "Pratinjau butir soal CBT",
		description: "Tampilan teks soal, tipe, dan opsi jawaban sebelum dimasukkan ke ujian.",
		kind: "json-preview",
		jsonField: "options",
		highlightFields: [
			{ key: "question_type", label: "Tipe soal" },
			{ key: "points", label: "Bobot poin" },
			{ key: "answer_key", label: "Kunci jawaban" },
		],
		printable: true,
	},
	"cbt/proctor": {
		title: "Pemantauan peserta sesi CBT",
		description: "Daftar percobaan peserta pada sesi ujian ini untuk keperluan pengawasan.",
		kind: "fetch-list",
		fetchPath: "/cbt/sessions/{id}/attempts",
		printable: true,
	},
};
