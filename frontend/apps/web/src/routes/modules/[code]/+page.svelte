<script lang="ts">
	import { page } from "$app/state";
	import { goto } from "$app/navigation";
	import { type ModuleRecord, PostrenApiError } from "@postren/api-client";
	import { EmptyState, ErrorState, LoadingState } from "@postren/ui";
	import { session } from "#lib";

	type Field = {
		name: string;
		label: string;
		type?: "text" | "date" | "number" | "select";
		options?: string[];
		placeholder?: string;
	};
	type Column = { key: string; label: string };
	type RowAction = { key: string; label: string; fields?: Field[] };
	type Config = {
		title: string;
		description: string;
		fields: Field[];
		columns: Column[];
		actions?: RowAction[];
		importable?: boolean;
		pdfColumn?: boolean;
		transform?: (values: Record<string, string>) => Record<string, unknown>;
	};

	const configs: Record<string, Config> = {
		approvals: {
			title: "Persetujuan",
			description: "Ajukan permintaan persetujuan dan catat keputusan akhir.",
			fields: [
				{ name: "module_code", label: "Modul Asal", type: "select", options: ["employees", "letters", "invoicing", "expenses"] },
				{ name: "entity_id", label: "ID Entitas", placeholder: "UUID" },
				{ name: "stage", label: "Tahap", placeholder: "REVIEW" },
			],
			columns: [
				{ key: "module_code", label: "Modul" },
				{ key: "stage", label: "Tahap" },
				{ key: "status", label: "Status" },
			],
			actions: [
				{
					key: "decide",
					label: "Putuskan",
					fields: [
						{ name: "decision", label: "Keputusan", type: "select", options: ["APPROVED", "REJECTED"] },
						{ name: "note", label: "Catatan" },
					],
				},
			],
		},
		sign: {
			title: "Tanda Tangan",
			description: "Terbitkan PDF dengan segel SHA-256 dan QR verifikasi.",
			fields: [
				{ name: "title", label: "Judul Dokumen" },
				{ name: "content", label: "Isi Dokumen" },
			],
			columns: [
				{ key: "title", label: "Judul" },
				{ key: "sha256_hex", label: "SHA-256" },
				{ key: "signed_at", label: "Ditandatangani" },
			],
			pdfColumn: true,
		},
		letters: {
			title: "Surat & SK",
			description: "Buat surat bernomor, lalu tandatangani dalam satu klik.",
			fields: [
				{ name: "title", label: "Judul Surat" },
				{ name: "body", label: "Isi Surat" },
			],
			columns: [
				{ key: "letter_number", label: "Nomor" },
				{ key: "title", label: "Judul" },
				{ key: "sign_document_id", label: "Status Tanda Tangan" },
			],
			actions: [{ key: "sign", label: "Tanda Tangani" }],
		},
		employees: {
			title: "Pegawai",
			description: "Profil induk GTK berbasis NIK dengan alur SK.",
			fields: [
				{ name: "nik", label: "NIK", placeholder: "16 digit" },
				{ name: "full_name", label: "Nama Lengkap" },
				{ name: "birth_date", label: "Tanggal Lahir", type: "date" },
				{ name: "education", label: "Pendidikan Terakhir" },
				{ name: "position", label: "Jabatan" },
			],
			columns: [
				{ key: "nik", label: "NIK" },
				{ key: "full_name", label: "Nama" },
				{ key: "position", label: "Jabatan" },
				{ key: "status", label: "Status" },
			],
			actions: [{ key: "sk", label: "Buat SK" }],
		},
		students: {
			title: "Peserta Didik",
			description: "Buku induk NIK dan impor data dari CSV atau Excel yang diekspor ke CSV.",
			fields: [
				{ name: "nik", label: "NIK", placeholder: "16 digit" },
				{ name: "full_name", label: "Nama Lengkap" },
				{ name: "birth_date", label: "Tanggal Lahir", type: "date" },
				{ name: "grade", label: "Kelas" },
			],
			columns: [
				{ key: "nik", label: "NIK" },
				{ key: "full_name", label: "Nama" },
				{ key: "grade", label: "Kelas" },
				{ key: "status", label: "Status" },
			],
			importable: true,
		},
		attendance: {
			title: "Presensi",
			description: "Presensi harian manual, QR, RFID, GPS, dan sidik jari.",
			fields: [
				{ name: "person_id", label: "ID Orang", placeholder: "UUID" },
				{ name: "person_type", label: "Jenis", type: "select", options: ["GTK", "STUDENT"] },
				{ name: "attendance_date", label: "Tanggal", type: "date" },
				{ name: "method", label: "Metode", type: "select", options: ["MANUAL", "QR", "RFID", "GPS", "FINGERPRINT"] },
				{ name: "latitude", label: "Latitude", type: "number" },
				{ name: "longitude", label: "Longitude", type: "number" },
			],
			columns: [
				{ key: "person_id", label: "ID Orang" },
				{ key: "person_type", label: "Jenis" },
				{ key: "attendance_date", label: "Tanggal" },
				{ key: "method", label: "Metode" },
				{ key: "check_in", label: "Check-in" },
			],
		},
		invoicing: {
			title: "Tagihan",
			description: "Invoice siswa dengan buku besar terpisah dan pembayaran VA, QRIS, atau tunai.",
			fields: [
				{ name: "student_id", label: "ID Siswa", placeholder: "UUID dari modul students" },
				{ name: "item_label", label: "Jenis Tagihan", placeholder: "SPP" },
				{ name: "amount_minor", label: "Jumlah (sen)", type: "number" },
			],
			columns: [
				{ key: "invoice_number", label: "Nomor" },
				{ key: "total_minor", label: "Total (sen)" },
				{ key: "paid_minor", label: "Dibayar (sen)" },
				{ key: "status", label: "Status" },
			],
			actions: [
				{
					key: "pay",
					label: "Bayar",
					fields: [
						{ name: "channel", label: "Kanal", type: "select", options: ["CASH", "VA", "QRIS"] },
						{ name: "amount_minor", label: "Jumlah (sen)", type: "number" },
					],
				},
			],
			transform: (values) => ({
				student_id: values.student_id,
				items: [{ label: values.item_label, amount_minor: Number(values.amount_minor) }],
			}),
		},
		id_cards: {
			title: "Kartu Identitas",
			description: "Cetak kartu CR80 dua sisi, E-Card, dan siklus RFID atau QR.",
			fields: [
				{ name: "person_id", label: "ID Orang", placeholder: "UUID" },
				{ name: "holder_name", label: "Nama Pemegang" },
				{ name: "card_uid", label: "UID Kartu (opsional)" },
			],
			columns: [
				{ key: "holder_name", label: "Pemegang" },
				{ key: "card_uid", label: "UID" },
				{ key: "qr_payload", label: "QR" },
				{ key: "status", label: "Status" },
			],
			actions: [{ key: "revoke", label: "Cabut" }],
		},
		wallet: {
			title: "Dompet Cashless",
			description: "Saldo dompet, tabungan, otorisasi kartu dan sidik jari, serta auto-debit tagihan.",
			fields: [
				{ name: "person_id", label: "ID Orang", placeholder: "UUID" },
				{ name: "person_type", label: "Jenis", type: "select", options: ["GTK", "STUDENT"] },
				{ name: "card_uid", label: "UID Kartu" },
				{ name: "fingerprint_template", label: "Template Sidik Jari" },
			],
			columns: [
				{ key: "person_id", label: "ID Orang" },
				{ key: "balance_minor", label: "Saldo (sen)" },
				{ key: "card_uid", label: "Kartu" },
				{ key: "status", label: "Status" },
			],
			actions: [
				{
					key: "topup",
					label: "Top Up",
					fields: [{ name: "amount_minor", label: "Jumlah (sen)", type: "number" }],
				},
				{
					key: "debit",
					label: "Debit",
					fields: [
						{ name: "amount_minor", label: "Jumlah (sen)", type: "number" },
						{ name: "card_uid", label: "UID Kartu" },
					],
				},
				{
					key: "auto-debit",
					label: "Bayar Tagihan",
					fields: [{ name: "invoice_id", label: "ID Tagihan" }],
				},
			],
		},
		pos: {
			title: "Kasir Offline-First",
			description: "Penjualan tunai, QRIS, kartu, atau sidik jari dengan potong stok otomatis.",
			fields: [
				{ name: "item_id", label: "ID Barang" },
				{ name: "quantity", label: "Jumlah", type: "number" },
				{ name: "price_minor", label: "Harga (sen)", type: "number" },
				{ name: "payment_method", label: "Metode", type: "select", options: ["CASH", "QRIS", "WALLET_CARD"] },
				{ name: "client_nonce", label: "Nonce Perangkat" },
				{ name: "wallet_id", label: "ID Dompet (opsional)" },
				{ name: "card_uid", label: "UID Kartu (opsional)" },
			],
			columns: [
				{ key: "sale_number", label: "Nomor" },
				{ key: "payment_method", label: "Metode" },
				{ key: "total_minor", label: "Total (sen)" },
				{ key: "client_nonce", label: "Nonce" },
			],
			transform: (values) => ({
				items: [
					{
						item_id: values.item_id,
						quantity: Number(values.quantity),
						price_minor: Number(values.price_minor),
					},
				],
				payment_method: values.payment_method,
				client_nonce: values.client_nonce,
				wallet_id: values.wallet_id || undefined,
				card_uid: values.card_uid || undefined,
			}),
		},
		inventory: {
			title: "Inventori Multi-Gudang",
			description: "Stok per gudang dan penyesuaian hasil stok opname.",
			fields: [
				{ name: "warehouse_id", label: "ID Gudang" },
				{ name: "sku", label: "SKU" },
				{ name: "name", label: "Nama Barang" },
				{ name: "unit", label: "Satuan" },
			],
			columns: [
				{ key: "sku", label: "SKU" },
				{ key: "name", label: "Barang" },
				{ key: "warehouse_id", label: "Gudang" },
				{ key: "quantity", label: "Stok" },
			],
			actions: [
				{
					key: "adjust",
					label: "Sesuaikan Stok",
					fields: [{ name: "quantity_delta", label: "Selisih", type: "number" }],
				},
			],
		},
		expenses: {
			title: "Klaim Biaya",
			description: "Klaim nota pegawai masuk ke persetujuan sebelum dibayar.",
			fields: [
				{ name: "employee_id", label: "ID Pegawai" },
				{ name: "amount_minor", label: "Jumlah (sen)", type: "number" },
				{ name: "receipt_key", label: "Kunci Nota" },
				{ name: "note", label: "Catatan" },
			],
			columns: [
				{ key: "employee_id", label: "Pegawai" },
				{ key: "amount_minor", label: "Jumlah (sen)" },
				{ key: "status", label: "Status" },
				{ key: "approval_id", label: "Persetujuan" },
			],
			actions: [{ key: "pay", label: "Bayar" }],
		},
		accounting: {
			title: "Akuntansi",
			description: "Buku besar double-entry, liabilitas dana titipan, dan anggaran RAPBS/RKAS.",
			fields: [
				{ name: "code", label: "Kode Akun" },
				{ name: "name", label: "Nama Akun" },
				{ name: "category", label: "Kategori", type: "select", options: ["ASSET", "LIABILITY", "EQUITY", "REVENUE", "EXPENSE"] },
			],
			columns: [
				{ key: "code", label: "Kode" },
				{ key: "name", label: "Akun" },
				{ key: "category", label: "Kategori" },
			],
		},
		assets: {
			title: "Aset & Pemeliharaan",
			description: "Inventaris QR, penyusutan, tiket kerusakan, dan peminjaman.",
			fields: [
				{ name: "asset_code", label: "Kode Aset" },
				{ name: "name", label: "Nama Aset" },
				{ name: "purchase_minor", label: "Nilai Beli (sen)", type: "number" },
				{ name: "useful_life_months", label: "Umur Pakai (bulan)", type: "number" },
				{ name: "acquired_at", label: "Tanggal Perolehan", type: "date" },
			],
			columns: [
				{ key: "asset_code", label: "Kode" },
				{ key: "name", label: "Aset" },
				{ key: "purchase_minor", label: "Nilai (sen)" },
				{ key: "status", label: "Status" },
			],
			actions: [
				{
					key: "tickets",
					label: "Tiket Rusak",
					fields: [{ name: "note", label: "Catatan" }],
				},
				{
					key: "loans",
					label: "Pinjamkan",
					fields: [
						{ name: "borrower", label: "Peminjam" },
						{ name: "due_at", label: "Batas Kembali", type: "date" },
					],
				},
			],
		},
		time_off: {
			title: "Cuti & Izin",
			description: "Kuota PTO, persetujuan cuti, dan pemicu guru pengganti.",
			fields: [
				{ name: "employee_id", label: "ID Pegawai" },
				{ name: "leave_type", label: "Jenis Cuti", placeholder: "PTO" },
				{ name: "start_date", label: "Mulai", type: "date" },
				{ name: "end_date", label: "Selesai", type: "date" },
				{ name: "reason", label: "Alasan" },
			],
			columns: [
				{ key: "employee_id", label: "Pegawai" },
				{ key: "leave_type", label: "Jenis" },
				{ key: "start_date", label: "Mulai" },
				{ key: "end_date", label: "Selesai" },
				{ key: "status", label: "Status" },
			],
			actions: [
				{
					key: "decide",
					label: "Putuskan",
					fields: [
						{ name: "decision", label: "Keputusan", type: "select", options: ["APPROVED", "REJECTED"] },
					],
				},
			],
		},
		payroll: {
			title: "Penggajian",
			description: "Slip gaji, honor mengajar, biaya employer, dan PPh21.",
			fields: [
				{ name: "employee_id", label: "ID Pegawai" },
				{ name: "base_minor", label: "Gaji Pokok (sen)", type: "number" },
				{ name: "teaching_hours", label: "Jam Mengajar", type: "number" },
				{ name: "substitute_hours", label: "Jam Guru Pengganti", type: "number" },
				{ name: "employer_bpjs_minor", label: "BPJS Employer (sen)", type: "number" },
				{ name: "pph21_minor", label: "PPh21 (sen)", type: "number" },
			],
			columns: [
				{ key: "employee_id", label: "Pegawai" },
				{ key: "base_minor", label: "Pokok (sen)" },
				{ key: "teaching_hours", label: "Jam" },
				{ key: "gross_minor", label: "Bruto (sen)" },
				{ key: "net_minor", label: "Bersih (sen)" },
			],
		},
		recruitment: {
			title: "Rekrutmen",
			description: "Kanban pelamar dan konversi satu klik menjadi pegawai. NIK 16 digit dan tanggal lahir wajib diisi sebelum konversi.",
			fields: [
				{ name: "full_name", label: "Nama Pelamar" },
				{ name: "email", label: "Email" },
				{ name: "phone", label: "Telepon" },
				{ name: "position", label: "Posisi" },
				{ name: "nik", label: "NIK (opsional)" },
				{ name: "birth_date", label: "Tanggal Lahir", type: "date" },
				{ name: "source", label: "Sumber" },
			],
			columns: [
				{ key: "full_name", label: "Pelamar" },
				{ key: "position", label: "Posisi" },
				{ key: "stage", label: "Tahap" },
				{ key: "converted_employee_id", label: "Pegawai" },
			],
			actions: [
				{
					key: "stage",
					label: "Ubah Tahap",
					fields: [
						{ name: "stage", label: "Tahap", type: "select", options: ["APPLIED", "SCREENING", "INTERVIEW", "OFFER", "HIRED", "REJECTED"] },
					],
				},
				{ key: "convert", label: "Jadikan Pegawai" },
			],
		},
		appraisals: {
			title: "Penilaian Kinerja",
			description: "KPI dan supervisi akademik per siklus.",
			fields: [
				{ name: "employee_id", label: "ID Pegawai" },
				{ name: "kpi_score", label: "Skor KPI", type: "number" },
				{ name: "supervision_note", label: "Catatan Supervisi" },
			],
			columns: [
				{ key: "employee_id", label: "Pegawai" },
				{ key: "kpi_score", label: "Skor" },
				{ key: "supervision_note", label: "Supervisi" },
			],
		},
	};

	const code = $derived(page.params.code ?? "");
	const config = $derived(configs[code]);

	let rows = $state<ModuleRecord[]>([]);
	let form = $state<Record<string, string>>({});
	let actionForm = $state<Record<string, string>>({});
	let activeAction = $state<{ id: string; action: RowAction } | null>(null);
	let loading = $state(true);
	let errorMessage = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state(false);
	let importText = $state("");

	function explain(error: unknown, fallback: string) {
		return error instanceof PostrenApiError ? error.message : fallback;
	}

	function blankForm(fields: Field[]) {
		return Object.fromEntries(fields.map((field) => [field.name, ""]));
	}

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		if (!config) return;
		loading = true;
		errorMessage = null;
		try {
			rows = await session.client.listModule(code);
		} catch (error) {
			errorMessage = explain(error, "Gagal memuat data modul.");
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		code;
		form = blankForm(config?.fields ?? []);
		activeAction = null;
		notice = null;
		if (config) void load();
	});

	function payloadFrom(fields: Field[], values: Record<string, string>) {
		const payload: Record<string, unknown> = {};
		for (const field of fields) {
			const value = values[field.name]?.trim() ?? "";
			if (!value) continue;
			payload[field.name] = field.type === "number" ? Number(value) : value;
		}
		return payload;
	}

	async function submit() {
		if (!config) return;
		busy = true;
		notice = null;
		errorMessage = null;
		try {
			const values = payloadFrom(config.fields, form);
			const payload = config.transform ? config.transform(form) : values;
			await session.client.createModule(code, payload);
			notice = "Data berhasil disimpan.";
			form = blankForm(config.fields);
			await load();
		} catch (error) {
			errorMessage = explain(error, "Gagal menyimpan data.");
		} finally {
			busy = false;
		}
	}

	async function runAction(row: ModuleRecord, action: RowAction) {
		if (action.fields?.length) {
			activeAction = { id: row.id, action };
			actionForm = blankForm(action.fields);
			return;
		}
		await sendAction(row.id, action.key, {});
	}

	async function sendAction(id: string, key: string, payload: Record<string, unknown>) {
		busy = true;
		notice = null;
		errorMessage = null;
		try {
			await session.client.moduleAction(code, id, key, payload);
			notice = `Aksi ${key.toLowerCase()} berhasil.`;
			activeAction = null;
			await load();
		} catch (error) {
			errorMessage = explain(error, "Gagal menjalankan aksi.");
		} finally {
			busy = false;
		}
	}

	function confirmAction() {
		if (!activeAction) return;
		const payload = payloadFrom(activeAction.action.fields ?? [], actionForm);
		void sendAction(activeAction.id, activeAction.action.key, payload);
	}

	async function runImport() {
		busy = true;
		notice = null;
		errorMessage = null;
		try {
			const rows = importText
				.split(/\r?\n/)
				.map((line) => line.trim())
				.filter((line) => line.length > 0 && !line.startsWith("nik"))
				.map((line) => {
					const [nik, full_name, birth_date, grade] = line.split(",").map((part) => part.trim());
					return { nik, full_name, birth_date, grade };
				});
			const result = await session.client.importModule(code, rows);
			notice = `${result.inserted} dari ${result.submitted} baris berhasil diimpor.`;
			importText = "";
			await load();
		} catch (error) {
			errorMessage = explain(error, "Gagal mengimpor data.");
		} finally {
			busy = false;
		}
	}

	function display(value: unknown) {
		if (value === null || value === undefined || value === "") return "-";
		return String(value);
	}
</script>

<svelte:head>
	<title>{config?.title ?? "Modul"} | Postren</title>
</svelte:head>

{#if !config}
	<EmptyState
		title="Modul belum punya layar"
		description="Modul ini belum tersedia di antarmuka web. Kembali ke katalog untuk memilih modul lain."
		actionLabel="Kembali ke Apps"
		onAction={() => void goto("/apps")}
	/>
{:else}
	<div class="space-y-6">
		<div>
			<h1 class="text-2xl font-bold text-slate-900">{config.title}</h1>
			<p class="mt-1 text-sm text-slate-600">{config.description}</p>
		</div>

		{#if notice}
			<div role="status" class="rounded-lg border border-teal-200 bg-teal-50 px-4 py-3 text-sm font-medium text-teal-900">
				{notice}
			</div>
		{/if}

		{#if errorMessage}
			<ErrorState message={errorMessage} onRetry={() => void load()} />
		{/if}

		<form onsubmit={(event) => { event.preventDefault(); void submit(); }} class="grid gap-4 rounded-xl border border-slate-200 bg-white p-5 sm:grid-cols-2">
			{#each config.fields as field (field.name)}
				<div class={field.type === "text" && field.name === "content" || field.name === "body" ? "sm:col-span-2" : ""}>
					<label for={`field-${field.name}`} class="block text-sm font-medium text-slate-800">{field.label}</label>
					{#if field.type === "select"}
						<select id={`field-${field.name}`} bind:value={form[field.name]} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
							<option value="">Pilih</option>
							{#each field.options ?? [] as option (option)}
								<option value={option}>{option}</option>
							{/each}
						</select>
					{:else if field.name === "content" || field.name === "body"}
						<textarea id={`field-${field.name}`} bind:value={form[field.name]} rows="3" class="mt-1 block w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900"></textarea>
					{:else}
						<input
							id={`field-${field.name}`}
							type={field.type ?? "text"}
							placeholder={field.placeholder ?? ""}
							bind:value={form[field.name]}
							class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900"
						/>
					{/if}
				</div>
			{/each}
			<div class="sm:col-span-2">
				<button
					type="submit"
					disabled={busy}
					class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-5 py-2.5 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60"
				>
					{busy ? "Memproses..." : "Simpan Data"}
				</button>
			</div>
		</form>

		{#if config.importable}
			<div class="rounded-xl border border-slate-200 bg-white p-5">
				<label for="import-csv" class="block text-sm font-medium text-slate-800">Impor CSV</label>
				<p class="mt-1 text-xs text-slate-600">Satu baris per siswa: nik,nama,tanggal_lahir,kelas</p>
				<textarea id="import-csv" bind:value={importText} rows="3" placeholder="3174012308900001,Siswa Contoh,2010-05-12,VII A" class="mt-2 block w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900"></textarea>
				<button type="button" onclick={() => void runImport()} disabled={busy} class="mt-2 min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-semibold text-slate-800 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-60">
					Impor Baris
				</button>
			</div>
		{/if}

		{#if activeAction}
			<div class="rounded-xl border border-teal-200 bg-teal-50 p-5">
				<h2 class="text-base font-semibold text-teal-900">{activeAction.action.label}</h2>
				{#each activeAction.action.fields ?? [] as field (field.name)}
					<div class="mt-3">
						<label for={`action-${field.name}`} class="block text-sm font-medium text-teal-900">{field.label}</label>
						{#if field.type === "select"}
							<select id={`action-${field.name}`} bind:value={actionForm[field.name]} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900">
								{#each field.options ?? [] as option (option)}
									<option value={option}>{option}</option>
								{/each}
							</select>
						{:else}
							<input id={`action-${field.name}`} type="text" bind:value={actionForm[field.name]} class="mt-1 block min-h-11 w-full rounded-md border border-slate-300 px-3 py-2 text-sm text-slate-900" />
						{/if}
					</div>
				{/each}
				<div class="mt-4 flex flex-wrap gap-3">
					<button type="button" onclick={confirmAction} disabled={busy} class="min-h-11 cursor-pointer rounded-md bg-teal-700 px-4 py-2 text-sm font-semibold text-white hover:bg-teal-800 disabled:cursor-not-allowed disabled:opacity-60">Kirim</button>
					<button type="button" onclick={() => (activeAction = null)} class="min-h-11 cursor-pointer rounded-md border border-slate-300 bg-white px-4 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50">Batal</button>
				</div>
			</div>
		{/if}

		{#if loading}
			<LoadingState label="Memuat data modul..." />
		{:else if rows.length === 0}
			<EmptyState
				title="Belum ada data"
				description="Isi formulir di atas untuk membuat data pertama pada modul ini."
			/>
		{:else}
			<div class="overflow-x-auto rounded-xl border border-slate-200 bg-white">
				<table class="w-full min-w-[640px] text-left text-sm">
					<caption class="sr-only">Daftar {config.title}</caption>
					<thead class="bg-slate-50 text-xs font-semibold uppercase text-slate-600">
						<tr>
							{#each config.columns as column (column.key)}
								<th scope="col" class="px-4 py-3">{column.label}</th>
							{/each}
							{#if config.actions?.length || config.pdfColumn}
								<th scope="col" class="px-4 py-3">Aksi</th>
							{/if}
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each rows as row (row.id)}
							<tr>
								{#each config.columns as column (column.key)}
									<td class="px-4 py-3 text-slate-800">{display(row[column.key])}</td>
								{/each}
								{#if config.actions?.length || config.pdfColumn}
									<td class="px-4 py-3">
										<div class="flex flex-wrap gap-2">
											{#if config.pdfColumn}
												<a href={session.client.moduleFileUrl(code, row.id, "pdf")} target="_blank" rel="noopener" class="min-h-11 inline-flex items-center rounded-md border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50">PDF</a>
											{/if}
											{#each config.actions ?? [] as action (action.key)}
												<button type="button" onclick={() => void runAction(row, action)} class="min-h-11 cursor-pointer rounded-md border border-slate-300 px-3 py-2 text-sm font-medium text-slate-700 hover:bg-slate-50">{action.label}</button>
											{/each}
										</div>
									</td>
								{/if}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</div>
{/if}
