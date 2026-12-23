// What `SmartDetailPanel.svelte` adds under a record. The record page already lists every
// column and shows related rows as tabs, so a panel only holds what those two cannot.

export interface SmartPanelSpec {
	title: string;
	description: string;
	/** `content`: one long column at full width. The others are worked out from other rows. */
	kind: "content" | "depreciation" | "payroll-totals";
	/** The column a `content` panel shows; the record's own list then leaves it out. */
	field?: string;
	printable?: boolean;
}

export const SMART_PANEL_SPECS: Record<string, SmartPanelSpec> = {
	"teaching_modules/preview": {
		title: "Isi modul ajar",
		description: "Tujuan, kegiatan, dan asesmen yang tertulis di modul ini.",
		kind: "content",
		field: "content",
		printable: true,
	},
	"approvals/steps": {
		title: "Isi permintaan",
		description: "Perubahan yang akan berlaku bila permintaan ini disetujui.",
		kind: "content",
		field: "payload",
	},
	"letters/template-preview": {
		title: "Isi templat surat",
		description: "Penanda variabel diisi otomatis saat templat dipakai di surat.",
		kind: "content",
		field: "body",
		printable: true,
	},
	"pddikti/job-errors": {
		title: "Kesalahan data",
		description: "Baris yang ditolak pada pengiriman ini beserta alasannya.",
		kind: "content",
		field: "errors",
	},
	"qa/lkps": {
		title: "Data LKPS",
		description: "Bukti yang sudah terkumpul untuk akreditasi ini.",
		kind: "content",
		field: "ledger",
		printable: true,
	},
	"cbt/question-preview": {
		title: "Pilihan jawaban",
		description: "Pilihan yang dilihat peserta pada soal ini.",
		kind: "content",
		field: "options",
	},
	"payroll/run-summary": {
		title: "Jumlah periode ini",
		description: "Dihitung dari semua slip gaji pada periode ini.",
		kind: "payroll-totals",
		printable: true,
	},
	"assets/depreciation": {
		title: "Penyusutan aset",
		description:
			"Garis lurus, dihitung dari harga perolehan dan umur manfaat.",
		kind: "depreciation",
		printable: true,
	},
};

/** The column a record's panel shows in its place, if any. */
export function panelField(key: string | undefined): string | undefined {
	return key ? SMART_PANEL_SPECS[key]?.field : undefined;
}
