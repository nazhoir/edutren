// New modules from the list of 64 modules (crates `mod-services` and `mod-integrations`).
// Add through the module endpoints (balance, stock, date, and transition validation lives on the
// server); edit/delete master data through the admin generic path.
import type { Permission } from "../core/types";
import type { ModuleUi } from "./types";

const ACADEMIC = { read: "ACADEMIC_READ", write: "ACADEMIC_WRITE" } as const;
const FINANCE = { read: "FINANCE_READ", write: "FINANCE_WRITE" } as const;
const STORE: { read: Permission[]; write: Permission } = {
	read: ["STORE_MANAGE", "FINANCE_READ"],
	write: "STORE_MANAGE",
};
const ASSET = { read: "ASSET_MANAGE", write: "ASSET_MANAGE" } as const;
const ADMIN = { read: "MANAGE", write: "MANAGE" } as const;
const NOT_COURSE = ["FORMAL", "PESANTREN", "DINIYAH", "HIGHER_ED"] as const;
const SCHOOLS = ["FORMAL", "PESANTREN", "DINIYAH"] as const;
/** The events the server can send; the same list as `EVENTS` in `mod-services`. */
const WEBHOOK_EVENTS = [
	{ value: "student.created", label: "Siswa baru dicatat" },
	{ value: "student.updated", label: "Data siswa berubah" },
	{ value: "invoice.created", label: "Tagihan dibuat" },
	{ value: "invoice.paid", label: "Tagihan dibayar" },
	{ value: "attendance.recorded", label: "Presensi dicatat" },
	{ value: "permit.approved", label: "Izin disetujui" },
];

export const SERVICE_MODULES: ModuleUi[] = [
	{
		code: "alumni",
		label: "Alumni & Tracer Study",
		icon: "graduation",
		description:
			"Direktori alumni dengan kabar karier untuk tracer study, serta lowongan, acara, dan kabar untuk alumni.",
		views: [
			{
				key: "alumni",
				table: "alm_alumni",
				label: "Alumni",
				singular: "Alumni",
				icon: "users",
				columns: [
					"full_name",
					"graduation_year",
					"career_status",
					"occupation",
					"city",
				],
				search: ["full_name"],
				filters: ["career_status", "status"],
				...ACADEMIC,
				form: [
					{
						title: "Data alumni",
						fields: [
							"full_name",
							"graduation_year",
							"last_level",
							"phone",
							"email",
						],
					},
					{
						title: "Kabar karier",
						fields: ["career_status", "occupation", "employer", "city"],
					},
				],
			},
			{
				key: "kiriman",
				table: "alm_posts",
				label: "Lowongan & acara",
				singular: "Kiriman",
				icon: "megaphone",
				columns: [
					"kind",
					"title",
					"location",
					"starts_at",
					"closes_on",
					"status",
				],
				filters: ["kind", "status"],
				...ACADEMIC,
				form: [
					{
						title: "Kiriman",
						fields: [
							"kind",
							"title",
							"body",
							"location",
							"starts_at",
							"closes_on",
							"contact",
						],
					},
				],
			},
		],
	},
	{
		code: "installments",
		label: "Cicilan & Tunggakan",
		icon: "calendar",
		description:
			"Rencana cicilan tagihan dengan jadwal angsuran bulanan otomatis, pencatatan bayar angsuran, dan daftar tunggakan.",
		views: [
			{
				key: "rencana",
				table: "ins_plans",
				label: "Rencana cicilan",
				singular: "Rencana cicilan",
				icon: "list",
				columns: [
					"title",
					"total_minor",
					"installment_count",
					"first_due_on",
					"status",
				],
				search: ["title"],
				filters: ["status"],
				...FINANCE,
				// Bill references are filled from the bills screen (a soft cross-module reference).
				fields: { invoice_ref: { hidden: true } },
				form: [
					{
						title: "Rencana cicilan",
						description:
							"Total dibagi rata per bulan; sisa pembagian masuk ke angsuran terakhir.",
						fields: [
							"title",
							"total_minor",
							"installment_count",
							"first_due_on",
						],
					},
				],
				children: [
					{
						table: "ins_schedules",
						fk: "plan_id",
						label: "Jadwal angsuran",
						columns: ["seq", "due_on", "amount_minor", "paid_minor", "paid_at"],
					},
				],
			},
			{
				key: "angsuran",
				table: "ins_schedules",
				label: "Jadwal angsuran",
				singular: "Angsuran",
				icon: "clock",
				columns: [
					"plan_id",
					"seq",
					"due_on",
					"amount_minor",
					"paid_minor",
					"paid_at",
				],
				readonly: true,
				read: "FINANCE_READ",
			},
		],
	},
	{
		code: "ziswaf",
		label: "ZISWAF & Donasi",
		icon: "heart",
		description:
			"Program zakat, infak, sedekah, wakaf, dan donasi beserta penerimaan, penyaluran, dan saldo tiap program.",
		views: [
			{
				key: "program",
				table: "zis_programs",
				label: "Program",
				singular: "Program",
				icon: "flag",
				columns: ["name", "fund_kind", "target_minor", "status"],
				search: ["name"],
				filters: ["fund_kind", "status"],
				...FINANCE,
				form: [
					{
						title: "Program",
						fields: ["name", "fund_kind", "target_minor", "description"],
					},
				],
				children: [
					{
						table: "zis_receipts",
						fk: "program_id",
						label: "Penerimaan",
						columns: ["donor_name", "amount_minor", "received_on", "method"],
					},
					{
						table: "zis_distributions",
						fk: "program_id",
						label: "Penyaluran",
						columns: ["recipient_name", "amount_minor", "distributed_on"],
					},
				],
			},
			{
				key: "penerimaan",
				table: "zis_receipts",
				label: "Penerimaan",
				singular: "Penerimaan",
				icon: "banknote",
				columns: [
					"program_id",
					"donor_name",
					"amount_minor",
					"received_on",
					"method",
				],
				search: ["donor_name"],
				filters: ["method"],
				...FINANCE,
				form: [
					{
						title: "Penerimaan",
						fields: [
							"program_id",
							"donor_name",
							"donor_phone",
							"amount_minor",
							"received_on",
							"method",
							"note",
						],
					},
				],
			},
			{
				key: "penyaluran",
				table: "zis_distributions",
				label: "Penyaluran",
				singular: "Penyaluran",
				icon: "send",
				columns: [
					"program_id",
					"recipient_name",
					"amount_minor",
					"distributed_on",
				],
				search: ["recipient_name"],
				...FINANCE,
				form: [
					{
						title: "Penyaluran",
						description: "Penyaluran tidak bisa melebihi saldo program.",
						fields: [
							"program_id",
							"recipient_name",
							"amount_minor",
							"distributed_on",
							"note",
						],
					},
				],
			},
		],
	},
	{
		code: "cooperative",
		label: "Koperasi & Unit Usaha",
		icon: "store",
		description:
			"Anggota koperasi, simpanan pokok/wajib/sukarela, dan pinjaman anggota beserta angsurannya.",
		views: [
			{
				key: "anggota",
				table: "kop_members",
				label: "Anggota",
				singular: "Anggota",
				icon: "users",
				columns: ["member_no", "full_name", "joined_on", "status"],
				search: ["full_name"],
				filters: ["status"],
				...STORE,
				form: [
					{ title: "Anggota", fields: ["member_no", "full_name", "joined_on"] },
				],
				children: [
					{
						table: "kop_savings",
						fk: "member_id",
						label: "Simpanan",
						columns: [
							"saving_kind",
							"direction",
							"amount_minor",
							"recorded_on",
						],
					},
					{
						table: "kop_loans",
						fk: "member_id",
						label: "Pinjaman",
						columns: [
							"principal_minor",
							"paid_minor",
							"tenor_months",
							"status",
						],
					},
				],
			},
			{
				key: "simpanan",
				table: "kop_savings",
				label: "Simpanan",
				singular: "Simpanan",
				icon: "piggy",
				columns: [
					"member_id",
					"saving_kind",
					"direction",
					"amount_minor",
					"recorded_on",
				],
				filters: ["saving_kind", "direction"],
				...STORE,
				form: [
					{
						title: "Setor atau tarik",
						description:
							"Simpanan pokok dan wajib hanya bisa ditarik setelah keanggotaan berakhir.",
						fields: [
							"member_id",
							"saving_kind",
							"direction",
							"amount_minor",
							"recorded_on",
							"note",
						],
					},
				],
			},
			{
				key: "pinjaman",
				table: "kop_loans",
				label: "Pinjaman",
				singular: "Pinjaman",
				icon: "banknote",
				columns: [
					"member_id",
					"principal_minor",
					"paid_minor",
					"tenor_months",
					"disbursed_on",
					"status",
				],
				filters: ["status"],
				...STORE,
				form: [
					{
						title: "Pinjaman",
						fields: [
							"member_id",
							"principal_minor",
							"tenor_months",
							"disbursed_on",
						],
					},
				],
			},
		],
	},
	{
		code: "parent_shop",
		label: "Toko Online Wali",
		icon: "cart",
		description:
			"Katalog kebutuhan siswa/santri yang dipesan wali dari portal; koperasi menyiapkan dan menyerahkan pesanan.",
		views: [
			{
				key: "pesanan",
				table: "shp_orders",
				label: "Pesanan",
				singular: "Pesanan",
				icon: "inbox",
				columns: [
					"order_no",
					"buyer_name",
					"recipient_name",
					"total_minor",
					"status",
					"created_at",
				],
				search: ["buyer_name"],
				filters: ["status"],
				read: ["STORE_SELL", "STORE_MANAGE"],
				write: "STORE_SELL",
				create: false,
				children: [
					{
						table: "shp_order_items",
						fk: "order_id",
						label: "Barang",
						columns: ["product_id", "qty", "price_minor"],
					},
				],
			},
			{
				key: "produk",
				table: "shp_products",
				label: "Produk",
				singular: "Produk",
				icon: "package",
				columns: ["name", "price_minor", "stock", "status"],
				search: ["name"],
				filters: ["status"],
				read: ["STORE_SELL", "STORE_MANAGE"],
				write: "STORE_MANAGE",
				form: [
					{
						title: "Produk",
						fields: ["name", "price_minor", "stock", "description"],
					},
				],
			},
			{
				key: "rincian-pesanan",
				table: "shp_order_items",
				label: "Rincian pesanan",
				singular: "Barang pesanan",
				hidden: true,
				readonly: true,
				read: ["STORE_SELL", "STORE_MANAGE"],
			},
		],
	},
	{
		code: "guest_house",
		label: "Penginapan Tamu",
		icon: "bed",
		description:
			"Kamar tamu dan pemesanan untuk wali yang berkunjung; pemesanan yang tanggalnya bertumpuk ditolak otomatis.",
		views: [
			{
				key: "pemesanan",
				table: "gst_bookings",
				label: "Pemesanan",
				singular: "Pemesanan",
				icon: "calendar",
				columns: [
					"room_id",
					"guest_name",
					"check_in",
					"check_out",
					"guest_count",
					"status",
				],
				search: ["guest_name"],
				filters: ["status"],
				...ASSET,
				form: [
					{
						title: "Pemesanan",
						fields: [
							"room_id",
							"guest_name",
							"guest_phone",
							"guest_count",
							"check_in",
							"check_out",
							"note",
						],
					},
				],
			},
			{
				key: "kamar",
				table: "gst_rooms",
				label: "Kamar",
				singular: "Kamar",
				icon: "door",
				columns: ["name", "capacity", "rate_minor", "status"],
				search: ["name"],
				filters: ["status"],
				...ASSET,
				form: [
					{
						title: "Kamar",
						fields: ["name", "capacity", "rate_minor", "note"],
					},
				],
				children: [
					{
						table: "gst_bookings",
						fk: "room_id",
						label: "Pemesanan",
						columns: ["guest_name", "check_in", "check_out", "status"],
					},
				],
			},
		],
	},
	{
		code: "kiosk",
		label: "Anjungan Mandiri",
		icon: "monitor",
		description:
			"Perangkat layar mandiri untuk cek saldo, jadwal, dan presensi kegiatan, lengkap dengan kode pasangan perangkat.",
		views: [
			{
				key: "perangkat",
				table: "ksk_devices",
				label: "Perangkat",
				singular: "Perangkat",
				icon: "tablet",
				columns: ["name", "location", "device_code", "last_seen_at", "status"],
				search: ["name"],
				filters: ["status"],
				...ADMIN,
				form: [{ title: "Perangkat", fields: ["name", "location"] }],
			},
		],
	},
	{
		code: "transport",
		label: "Antar Jemput",
		icon: "map-pin",
		description:
			"Armada, rute, penumpang tetap, dan catatan jemput/antar harian di kendaraan.",
		views: [
			{
				key: "rute",
				table: "trn_routes",
				label: "Rute",
				singular: "Rute",
				icon: "compass",
				columns: ["name", "vehicle_id", "departs_at", "status"],
				search: ["name"],
				filters: ["status"],
				...ASSET,
				form: [
					{
						title: "Rute",
						fields: ["name", "vehicle_id", "departs_at", "note"],
					},
				],
				children: [
					{
						table: "trn_passengers",
						fk: "route_id",
						label: "Penumpang",
						columns: ["passenger_name", "stop_name"],
						create: true,
					},
					{
						table: "trn_boardings",
						fk: "route_id",
						label: "Jemput/antar",
						columns: ["passenger_id", "direction", "boarded_at"],
					},
				],
			},
			{
				key: "kendaraan",
				table: "trn_vehicles",
				label: "Kendaraan",
				singular: "Kendaraan",
				icon: "box",
				columns: ["plate_no", "name", "capacity", "driver_name", "status"],
				search: ["plate_no"],
				filters: ["status"],
				...ASSET,
				form: [
					{
						title: "Kendaraan",
						fields: [
							"plate_no",
							"name",
							"capacity",
							"driver_name",
							"driver_phone",
						],
					},
				],
			},
			{
				key: "penumpang",
				table: "trn_passengers",
				label: "Penumpang",
				singular: "Penumpang",
				icon: "users",
				columns: ["route_id", "passenger_name", "stop_name"],
				search: ["passenger_name"],
				...ASSET,
				form: [
					{
						title: "Penumpang",
						fields: ["route_id", "passenger_name", "stop_name"],
					},
				],
			},
			{
				key: "jemput-antar",
				table: "trn_boardings",
				label: "Jemput & antar",
				singular: "Catatan jemput/antar",
				icon: "check-circle",
				columns: ["route_id", "passenger_id", "direction", "boarded_at"],
				filters: ["direction"],
				...ASSET,
				form: [
					{
						title: "Catat jemput/antar",
						fields: ["passenger_id", "direction"],
					},
				],
			},
		],
	},
	{
		code: "front_office",
		label: "Buku Tamu",
		icon: "clipboard",
		description:
			"Pencatatan tamu yang datang, keperluan, pegawai yang dituju, dan waktu pulang.",
		views: [
			{
				key: "tamu",
				table: "fo_visitors",
				label: "Tamu",
				singular: "Tamu",
				icon: "user-plus",
				columns: [
					"visitor_name",
					"organization",
					"purpose",
					"host_name",
					"checked_in_at",
					"status",
				],
				search: ["visitor_name"],
				filters: ["status"],
				read: "LETTER_PROCESS",
				write: "LETTER_PROCESS",
				createLabel: "Catat tamu",
				form: [
					{
						title: "Tamu",
						fields: [
							"visitor_name",
							"organization",
							"phone",
							"purpose",
							"host_name",
						],
					},
				],
			},
		],
	},
	{
		code: "obe",
		label: "Kurikulum OBE",
		icon: "layers",
		description:
			"Capaian Pembelajaran Lulusan (CPL) per prodi, pemetaannya ke mata kuliah, dan ketercapaian per periode terhadap target.",
		units: ["HIGHER_ED"],
		views: [
			{
				key: "cpl",
				table: "obe_outcomes",
				label: "CPL",
				singular: "CPL",
				icon: "flag",
				columns: ["program_code", "code", "domain", "target_percent"],
				search: ["code"],
				filters: ["domain"],
				...ACADEMIC,
				form: [
					{
						title: "Capaian Pembelajaran Lulusan",
						fields: [
							"program_code",
							"code",
							"description",
							"domain",
							"target_percent",
						],
					},
				],
				children: [
					{
						table: "obe_course_maps",
						fk: "outcome_id",
						label: "Mata kuliah",
						columns: ["course_code", "contribution_percent"],
					},
					{
						table: "obe_attainments",
						fk: "outcome_id",
						label: "Ketercapaian",
						columns: ["period_label", "attained_percent"],
					},
				],
			},
			{
				key: "pemetaan",
				table: "obe_course_maps",
				label: "Pemetaan mata kuliah",
				singular: "Pemetaan",
				icon: "git-branch",
				columns: ["outcome_id", "course_code", "contribution_percent"],
				search: ["course_code"],
				...ACADEMIC,
				form: [
					{
						title: "Pemetaan CPL",
						description: "Total kontribusi satu CPL paling banyak 100%.",
						fields: ["outcome_id", "course_code", "contribution_percent"],
					},
				],
			},
			{
				key: "ketercapaian",
				table: "obe_attainments",
				label: "Ketercapaian",
				singular: "Ketercapaian",
				icon: "gauge",
				columns: ["outcome_id", "period_label", "attained_percent"],
				search: ["period_label"],
				...ACADEMIC,
				form: [
					{
						title: "Ketercapaian CPL",
						fields: ["outcome_id", "period_label", "attained_percent", "note"],
					},
				],
			},
		],
	},
	{
		code: "open_api",
		label: "API & Webhook",
		icon: "link",
		description:
			"Langganan webhook untuk menyambungkan aplikasi lain milik lembaga, beserta antrean dan riwayat kirimannya.",
		views: [
			{
				key: "webhook",
				table: "oapi_webhooks",
				label: "Webhook",
				singular: "Webhook",
				icon: "link",
				columns: ["name", "target_url", "events", "status"],
				search: ["name"],
				filters: ["status"],
				...ADMIN,
				form: [{ title: "Webhook", fields: ["name", "target_url", "events"] }],
				fields: {
					target_url: {
						kind: "url",
						placeholder: "https://aplikasi.sekolah.sch.id/webhook",
						hint: "Harus diawali https dan bukan alamat jaringan lokal.",
					},
					events: {
						kind: "choices",
						label: "Kirim saat",
						required: true,
						options: WEBHOOK_EVENTS,
					},
				},
				children: [
					{
						table: "oapi_deliveries",
						fk: "webhook_id",
						label: "Kiriman",
						columns: ["event", "status", "attempts", "response_code", "last_error", "created_at"],
					},
				],
			},
			{
				key: "kiriman",
				table: "oapi_deliveries",
				label: "Kiriman",
				singular: "Kiriman",
				icon: "send",
				columns: ["webhook_id", "event", "status", "attempts", "last_error", "created_at"],
				filters: ["status"],
				readonly: true,
				read: "MANAGE",
			},
		],
	},
	{
		code: "dapodik_emis",
		label: "Konektor Dapodik & EMIS",
		icon: "refresh",
		description:
			"Tahap rencana: pengaturan penyamaan data siswa, GTK, dan rombel dengan Dapodik dan EMIS. Sinkronisasi belum tersambung.",
		units: [...SCHOOLS],
		views: [
			{
				key: "pengaturan",
				table: "dpd_settings",
				label: "Pengaturan",
				singular: "Pengaturan",
				icon: "settings",
				columns: [
					"npsn",
					"nsm",
					"sync_students",
					"sync_employees",
					"sync_study_groups",
				],
				...ADMIN,
				form: [
					{
						title: "Pengaturan sinkronisasi",
						fields: [
							"npsn",
							"nsm",
							"sync_students",
							"sync_employees",
							"sync_study_groups",
						],
					},
				],
			},
		],
	},
	{
		code: "whatsapp",
		label: "Notifikasi WhatsApp",
		icon: "message",
		description:
			"Tahap rencana: pengaturan kabar WhatsApp dan templat pesan per peristiwa. Pengiriman belum tersambung.",
		views: [
			{
				key: "templat",
				table: "wa_templates",
				label: "Templat pesan",
				singular: "Templat",
				icon: "file-text",
				columns: ["event", "body", "status"],
				filters: ["event", "status"],
				...ADMIN,
				form: [{ title: "Templat pesan", fields: ["event", "body"] }],
			},
			{
				key: "pengaturan",
				table: "wa_settings",
				label: "Pengaturan",
				singular: "Pengaturan",
				icon: "settings",
				columns: [
					"sender_label",
					"notify_invoices",
					"notify_attendance",
					"notify_permits",
				],
				...ADMIN,
				form: [
					{
						title: "Pengaturan kabar",
						fields: [
							"sender_label",
							"notify_invoices",
							"notify_attendance",
							"notify_permits",
						],
					},
				],
			},
		],
	},
	{
		code: "ai_assistant",
		label: "Asisten AI",
		icon: "sparkles",
		description:
			"Tahap rencana: pengaturan siapa yang boleh bertanya dan batas pertanyaan harian. Asisten belum tersambung.",
		views: [
			{
				key: "pengaturan",
				table: "ai_settings",
				label: "Pengaturan",
				singular: "Pengaturan",
				icon: "settings",
				columns: ["allow_staff", "allow_guardians", "daily_question_limit"],
				...ADMIN,
				form: [
					{
						title: "Pengaturan asisten",
						fields: ["allow_staff", "allow_guardians", "daily_question_limit"],
					},
				],
			},
		],
	},
	{
		code: "google_workspace",
		label: "Google Workspace",
		icon: "mail",
		description:
			"Email Google siswa dan pegawai: buat sekaligus, atur ulang kata sandi, grup, dan penangguhan.",
		views: [
			{
				key: "akun",
				table: "gws_accounts",
				label: "Akun",
				singular: "Akun Google",
				icon: "mail",
				custom: "google_workspace/accounts",
				...ADMIN,
			},
			{
				key: "pengajuan",
				table: "gws_requests",
				label: "Pengajuan",
				singular: "Pengajuan",
				icon: "inbox",
				custom: "google_workspace/requests",
				...ADMIN,
			},
			{
				key: "grup",
				table: "gws_groups",
				label: "Grup dan unit",
				singular: "Grup",
				icon: "users",
				custom: "google_workspace/groups",
				...ADMIN,
			},
			{
				key: "lembaga",
				table: "gws_shares",
				label: "Lembaga",
				singular: "Izin lembaga",
				icon: "building",
				custom: "google_workspace/institutions",
				scopes: ["FOUNDATION"],
				...ADMIN,
			},
			{
				key: "koneksi",
				table: "gws_connections",
				label: "Koneksi dan pengaturan",
				singular: "Koneksi",
				icon: "settings",
				custom: "google_workspace/connection",
				...ADMIN,
			},
		],
	},
];
