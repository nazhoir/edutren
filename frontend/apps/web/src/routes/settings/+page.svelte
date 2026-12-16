<script lang="ts">
	// Pengaturan lembaga — selaras penuh 5 tab `/demo/admin/settings` (`lib/demo/pages/admin/Settings.svelte`),
	// tersimpan langsung ke PostgreSQL melalui `GET /api/v1/settings` dan `PUT /api/v1/settings/{key}`.
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import Tabs from "../../lib/demo/ui/Tabs.svelte";
	import { session } from "#lib";

	type SettingRow = { setting_key: string; value: Record<string, unknown>; updated_at: string };

	let tab = $state("identitas");
	let dirty = $state(false);
	let loading = $state(true);
	let saving = $state(false);
	let error = $state<string | null>(null);
	let notice = $state<string | null>(null);

	let identity = $state({
		institution_name: "",
		statistical_id: "",
		leader_name: "",
		phone: "",
		timezone: "Asia/Jakarta",
		calendar: "MASEHI",
		academic_year: "2026/2027",
		address: "",
	});

	let numbering = $state({
		invoice: "INV/{YYYY}/{SEQ5}",
		letter: "{SEQ3}/LMB/{ROMAN_MONTH}/{YYYY}",
		journal: "JU/{YYYY}/{SEQ4}",
		reset: "YEARLY",
	});

	let brand = $state({
		app_name: "Edutren Mobile",
		primary_color: "#0F766E",
		slug: "edutren",
		min_version: "1.0.0",
	});

	let payments = $state({
		va_enabled: true,
		qris_enabled: true,
		provider: "Bank Syariah Indonesia",
	});

	let security = $state({
		access_token_minutes: 15,
		lockout_attempts: 5,
		require_admin_mfa: false,
		ip_allowlist: "",
	});

	const preview = (pat: string) =>
		pat
			.replaceAll("{YYYY}", String(new Date().getFullYear()))
			.replaceAll("{SEQ5}", "00042")
			.replaceAll("{SEQ4}", "0042")
			.replaceAll("{SEQ3}", "042")
			.replaceAll("{ROMAN_MONTH}", "XII");

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		error = null;
		try {
			identity.institution_name = session.activeContext?.workspace_name ?? "";
			const cat = session.activeContext?.institution_category;
			if (cat === "PESANTREN" || cat === "DINIYAH") {
				identity.calendar = "HIJRI";
			}
			const res = await fetch("/api/v1/settings", { credentials: "same-origin" });
			const json = await res.json();
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal memuat pengaturan.");
			const rows = (json.data ?? []) as SettingRow[];
			for (const row of rows) {
				if (row.setting_key === "identitas" || row.setting_key === "general") {
					identity = { ...identity, ...(row.value as Partial<typeof identity>) };
				} else if (row.setting_key === "penomoran") {
					numbering = { ...numbering, ...(row.value as Partial<typeof numbering>) };
				} else if (row.setting_key === "mobile") {
					brand = { ...brand, ...(row.value as Partial<typeof brand>) };
				} else if (row.setting_key === "pembayaran") {
					payments = { ...payments, ...(row.value as Partial<typeof payments>) };
				} else if (row.setting_key === "keamanan") {
					security = { ...security, ...(row.value as Partial<typeof security>) };
				}
			}
			dirty = false;
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal memuat pengaturan.";
		} finally {
			loading = false;
		}
	}

	function currentPayload(): Record<string, unknown> {
		if (tab === "identitas") return { ...identity };
		if (tab === "penomoran") return { ...numbering };
		if (tab === "mobile") return { ...brand };
		if (tab === "pembayaran") return { ...payments };
		return { ...security };
	}

	async function save() {
		error = null;
		notice = null;
		if (tab === "penomoran" && !numbering.invoice.includes("{SEQ")) {
			error = "Pola penomoran tagihan wajib memuat token {SEQn}.";
			return;
		}
		saving = true;
		try {
			const res = await fetch(`/api/v1/settings/${encodeURIComponent(tab)}`, {
				method: "PUT",
				credentials: "same-origin",
				headers: { "content-type": "application/json" },
				body: JSON.stringify({ value: currentPayload() }),
			});
			const json = await res.json();
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal menyimpan pengaturan.");
			notice = "Pengaturan berhasil disimpan.";
			dirty = false;
		} catch (err) {
			error = err instanceof Error ? err.message : "Gagal menyimpan pengaturan.";
		} finally {
			saving = false;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Pengaturan · Edutren</title>
</svelte:head>

<PageHeader
	title="Pengaturan"
	description="Berlaku untuk {session.activeContext?.workspace_name ?? 'ruang kerja aktif'}; pengaturan yayasan dapat diwariskan ke unit."
	icon="settings"
	crumbs={[{ label: "Admin", href: "/" }, { label: "Pengaturan" }]}
>
	{#snippet actions()}
		<Button
			variant="primary"
			icon="check"
			loading={saving}
			reason={dirty ? null : "Belum ada perubahan pada tab ini."}
			onclick={() => void save()}
		>
			Simpan
		</Button>
	{/snippet}
</PageHeader>

{#if notice}
	<div class="mb-4"><Banner tone="success">{notice}</Banner></div>
{/if}
{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

<Tabs
	tabs={[
		{ key: "identitas", label: "Identitas" },
		{ key: "penomoran", label: "Penomoran dokumen" },
		{ key: "mobile", label: "Merek aplikasi" },
		{ key: "pembayaran", label: "Pembayaran" },
		{ key: "keamanan", label: "Keamanan" },
	]}
	active={tab}
	onChange={(k) => (tab = k)}
/>

{#if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat pengaturan…</p>
{:else}
	<section
		class="rounded-lg border border-slate-200 bg-white p-5"
		oninput={() => (dirty = true)}
		onchange={() => (dirty = true)}
	>
		{#if tab === "identitas"}
			<div class="grid gap-4 sm:grid-cols-2">
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Nama lembaga</span>
					<input bind:value={identity.institution_name} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Identitas statistik (NPSN / NSM / NSPP / NSMD)</span>
					<input bind:value={identity.statistical_id} placeholder="Mis. NPSN 20212345" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">{session.terms.headmaster}</span>
					<input bind:value={identity.leader_name} placeholder="Nama lengkap pimpinan" class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Telepon resmi</span>
					<input bind:value={identity.phone} placeholder="022-7801234" class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Zona waktu</span>
					<select bind:value={identity.timezone} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
						<option value="Asia/Jakarta">Asia/Jakarta (WIB)</option>
						<option value="Asia/Makassar">Asia/Makassar (WITA)</option>
						<option value="Asia/Jayapura">Asia/Jayapura (WIT)</option>
					</select>
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Kalender utama</span>
					<select bind:value={identity.calendar} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3 text-sm">
						<option value="MASEHI">Masehi</option>
						<option value="HIJRI">Hijriah</option>
					</select>
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">{session.terms.period} aktif</span>
					<input bind:value={identity.academic_year} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
				</label>
				<label class="text-sm sm:col-span-2">
					<span class="mb-1 block font-medium text-slate-800">Alamat resmi (kop surat)</span>
					<textarea rows="2" bind:value={identity.address} class="w-full rounded-md border border-slate-300 px-3 py-2 text-sm"></textarea>
				</label>
			</div>
		{:else if tab === "penomoran"}
			<div class="space-y-4">
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Tagihan</span>
					<input bind:value={numbering.invoice} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm" />
					<span class="mt-1 block text-xs text-slate-500">Contoh: <span class="font-mono">{preview(numbering.invoice)}</span></span>
				</label>
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Surat keluar</span>
					<input bind:value={numbering.letter} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm" />
					<span class="mt-1 block text-xs text-slate-500">Contoh: <span class="font-mono">{preview(numbering.letter)}</span></span>
				</label>
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Jurnal umum</span>
					<input bind:value={numbering.journal} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm" />
					<span class="mt-1 block text-xs text-slate-500">Contoh: <span class="font-mono">{preview(numbering.journal)}</span></span>
				</label>
				<label class="block text-sm">
					<span class="mb-1 block font-medium text-slate-800">Reset nomor urut</span>
					<select bind:value={numbering.reset} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">
						<option value="YEARLY">Setiap tahun</option>
						<option value="MONTHLY">Setiap bulan</option>
						<option value="NEVER">Tidak pernah</option>
					</select>
				</label>
				<Banner tone="info">
					Variabel: {"{YYYY}"}, {"{MM}"}, {"{ROMAN_MONTH}"}, {"{SEQn}"}. Nomor dikunci saat dokumen terbit dan tidak dipakai ulang.
				</Banner>
			</div>
		{:else if tab === "mobile"}
			<div class="grid gap-4 sm:grid-cols-2">
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Nama aplikasi</span>
					<input bind:value={brand.app_name} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Warna utama</span>
					<input type="color" bind:value={brand.primary_color} class="h-11 w-24 rounded-md border border-slate-300" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Slug merek</span>
					<input bind:value={brand.slug} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Versi minimum</span>
					<input bind:value={brand.min_version} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm" />
				</label>
				<div class="sm:col-span-2">
					<Banner tone="info" title="Aplikasi mobile bermerek">
						Konfigurasi ini dibaca oleh aplikasi mobile saat pengguna masuk ke alamat instans ini.
					</Banner>
				</div>
			</div>
		{:else if tab === "pembayaran"}
			<div class="space-y-3 text-sm">
				<label class="flex min-h-11 items-center justify-between">
					<span>Virtual Account</span>
					<input type="checkbox" bind:checked={payments.va_enabled} class="size-4 accent-teal-700" />
				</label>
				<label class="flex min-h-11 items-center justify-between">
					<span>QRIS</span>
					<input type="checkbox" bind:checked={payments.qris_enabled} class="size-4 accent-teal-700" />
				</label>
				<label class="block">
					<span class="mb-1 block font-medium text-slate-800">Penyedia gerbang pembayaran</span>
					<select bind:value={payments.provider} class="min-h-11 rounded-md border border-slate-300 bg-white px-3 text-sm">
						<option>Bank Syariah Indonesia</option>
						<option>Bank Mandiri</option>
						<option>Xendit</option>
						<option>Midtrans</option>
					</select>
				</label>
				<Banner tone="info" title="Rahasia kredensial">
					Kunci API dan rahasia tanda tangan webhook disimpan di variabel lingkungan server, tidak pernah ditampilkan di antarmuka web.
				</Banner>
			</div>
		{:else}
			<div class="grid gap-4 sm:grid-cols-2">
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Masa berlaku token akses (menit)</span>
					<input type="number" min="5" max="60" bind:value={security.access_token_minutes} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
				</label>
				<label class="text-sm">
					<span class="mb-1 block font-medium text-slate-800">Kunci akun setelah gagal masuk</span>
					<input type="number" min="3" max="10" bind:value={security.lockout_attempts} class="min-h-11 w-full rounded-md border border-slate-300 px-3 text-sm" />
				</label>
				<label class="flex min-h-11 items-center justify-between text-sm sm:col-span-2">
					<span>Wajibkan verifikasi dua langkah untuk admin</span>
					<input type="checkbox" bind:checked={security.require_admin_mfa} class="size-4 accent-teal-700" />
				</label>
				<label class="text-sm sm:col-span-2">
					<span class="mb-1 block font-medium text-slate-800">Batasi akses admin ke IP (opsional)</span>
					<input bind:value={security.ip_allowlist} placeholder="10.10.0.0/16, 103.28.12.45" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono text-sm" />
				</label>
			</div>
		{/if}
	</section>
{/if}
