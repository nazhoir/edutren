<script lang="ts">
	// Pengaturan lembaga: identitas, penomoran dokumen, merek aplikasi mobile, keamanan, integrasi pembayaran.
	import { unitIdentifiers, unitInfo } from "../../data/units";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { periodLabel } from "../../state/persona";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	let tab = $state("identitas");
	let dirty = $state(false);
	const unit = $derived(unitInfo(demo.activeUnitId));
	const head = $derived(db.first("mod_employees", (e) => e.scope_id === demo.activeUnitId && e.status === "ACTIVE" && /Kepala Sekolah|Mudir|Ketua|Direktur|Kepala Madrasah/.test(String(e.position))));
	let numbering = $state({ invoice: "INV/{YYYY}/{SEQ5}", letter: "{SEQ3}/SMA-AH/{ROMAN_MONTH}/{YYYY}", journal: "JU/{YYYY}/{SEQ4}", reset: "YEARLY" });
	let brand = $state({ app: "Al-Hikmah Mobile", color: "#0F766E", slug: "alhikmah", version: "1.4.0", status: "PUBLISHED" });
	let security = $state({ session: 15, lockout: 5, mfa: false, ipAllow: "" });
	let payments = $state({ va: true, qris: true, provider: "Bank Syariah Indonesia", status: "CONNECTED" });
	const query = createQuery(() => {
		if (!demo.can("MANAGE")) throw new ApiError(403, "PERMISSION_DENIED", "Pengaturan hanya untuk admin.");
		return true;
	}, { isEmpty: () => false });
	const preview = (pattern: string) => pattern.replace("{YYYY}", "2026").replace("{SEQ5}", "00042").replace("{SEQ4}", "0042").replace("{SEQ3}", "042").replace("{ROMAN_MONTH}", "XII");

	async function save() {
		if (!numbering.invoice.includes("{SEQ")) return demo.toast("Pola penomoran wajib memuat {SEQn}", "danger");
		const r = await perform(() => true, { success: "Pengaturan disimpan." });
		if (r.ok) dirty = false;
	}
</script>

<PageHeader title="Pengaturan" description="Berlaku untuk {unit?.name ?? 'SMA Al-Hikmah'}; pengaturan yayasan dapat diwariskan ke unit." icon="settings" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: "Pengaturan" }]}>
	{#snippet actions()}<Button variant="primary" icon="check" reason={dirty ? null : "Belum ada perubahan."} onclick={save}>Simpan</Button>{/snippet}
</PageHeader>

<Tabs tabs={[{ key: "identitas", label: "Identitas" }, { key: "penomoran", label: "Penomoran dokumen" }, { key: "mobile", label: "Merek aplikasi" }, { key: "pembayaran", label: "Pembayaran" }, { key: "keamanan", label: "Keamanan" }]} active={tab} onChange={(k) => (tab = k)} />

<QueryView {query} skeleton="form">
	{#snippet children()}
		<section class="rounded-lg border border-slate-200 bg-white p-5" oninput={() => (dirty = true)} onchange={() => (dirty = true)}>
			{#if tab === "identitas"}
				<div class="grid gap-4 sm:grid-cols-2">
					{#each [["Nama lembaga", unit?.name ?? "SMA Al-Hikmah"], ["Identitas statistik", unitIdentifiers(unit)], [unit?.head ?? "Pimpinan", String(head?.full_name ?? "Drs. Bambang Hermawan, M.Pd.")], ["Telepon", "022-7801234"], ["Zona waktu", "Asia/Jakarta (WIB)"], ["Kalender", unit?.calendar === "HIJRI" ? "Hijriah (1448 H)" : "Masehi"], ["Tahun ajaran aktif", periodLabel()]] as [l, v]}
						<label class="text-sm"><span class="mb-1 block font-medium">{l}</span><input value={v} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					{/each}
					<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Alamat (kop surat)</span><textarea rows="2" class="w-full rounded-md border border-slate-300 px-3 py-2">{unit?.address ?? "Jl. Pesantren No. 12, Bandung"}</textarea></label>
				</div>
			{:else if tab === "penomoran"}
				<div class="space-y-4">
					{#each [["invoice", "Tagihan"], ["letter", "Surat"], ["journal", "Jurnal umum"]] as [k, l]}
						<label class="block text-sm"><span class="mb-1 block font-medium">{l}</span><input class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono" value={numbering[k as "invoice"]} oninput={(e) => (numbering = { ...numbering, [k]: (e.currentTarget as HTMLInputElement).value })} /><span class="mt-1 block text-xs text-slate-500">Contoh: <span class="font-mono">{preview(numbering[k as "invoice"])}</span></span></label>
					{/each}
					<label class="block text-sm"><span class="mb-1 block font-medium">Reset nomor urut</span><select bind:value={numbering.reset} class="min-h-11 rounded-md border border-slate-300 px-3"><option value="YEARLY">Setiap tahun</option><option value="MONTHLY">Setiap bulan</option><option value="NEVER">Tidak pernah</option></select></label>
					<Banner tone="info">Variabel: {"{YYYY}"}, {"{MM}"}, {"{ROMAN_MONTH}"}, {"{SEQn}"}. Nomor dikunci saat dokumen terbit dan tidak dipakai ulang.</Banner>
				</div>
			{:else if tab === "mobile"}
				<div class="grid gap-4 sm:grid-cols-2">
					<label class="text-sm"><span class="mb-1 block font-medium">Nama aplikasi</span><input bind:value={brand.app} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					<label class="text-sm"><span class="mb-1 block font-medium">Warna utama</span><input type="color" bind:value={brand.color} class="h-11 w-24 rounded-md border border-slate-300" /></label>
					<label class="text-sm"><span class="mb-1 block font-medium">Slug merek</span><input bind:value={brand.slug} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono" /></label>
					<label class="text-sm"><span class="mb-1 block font-medium">Versi minimum</span><input bind:value={brand.version} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono" /></label>
					<div class="sm:col-span-2"><Banner tone="warning" title="Fitur berbayar">Aplikasi mobile ber-merek sendiri (white-label) memerlukan langganan add-on; build Play Store/App Store diproses pabrik white-label.</Banner></div>
				</div>
			{:else if tab === "pembayaran"}
				<div class="space-y-3 text-sm">
					<label class="flex min-h-11 items-center justify-between"><span>Virtual account</span><input type="checkbox" bind:checked={payments.va} class="size-4 accent-teal-700" /></label>
					<label class="flex min-h-11 items-center justify-between"><span>QRIS</span><input type="checkbox" bind:checked={payments.qris} class="size-4 accent-teal-700" /></label>
					<label class="block"><span class="mb-1 block font-medium">Penyedia</span><select bind:value={payments.provider} class="min-h-11 rounded-md border border-slate-300 px-3"><option>Bank Syariah Indonesia</option><option>Bank Mandiri</option><option>Xendit</option><option>Midtrans</option></select></label>
					<Banner tone="success" title="Terhubung">Webhook pembayaran aktif · callback terakhir 3 menit lalu. Kunci API disimpan sebagai variabel lingkungan, tidak ditampilkan.</Banner>
				</div>
			{:else}
				<div class="grid gap-4 sm:grid-cols-2">
					<label class="text-sm"><span class="mb-1 block font-medium">Masa berlaku token akses (menit)</span><input type="number" min="5" max="60" bind:value={security.session} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					<label class="text-sm"><span class="mb-1 block font-medium">Kunci akun setelah gagal masuk</span><input type="number" min="3" max="10" bind:value={security.lockout} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					<label class="flex min-h-11 items-center justify-between text-sm sm:col-span-2"><span>Wajibkan verifikasi dua langkah untuk admin</span><input type="checkbox" bind:checked={security.mfa} class="size-4 accent-teal-700" /></label>
					<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Batasi akses admin ke IP (opsional)</span><input bind:value={security.ipAllow} placeholder="10.10.0.0/16, 103.28.12.45" class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono" /></label>
				</div>
			{/if}
		</section>
	{/snippet}
</QueryView>
