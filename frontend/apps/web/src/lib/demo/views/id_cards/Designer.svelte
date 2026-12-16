<script lang="ts">
	// Desainer kartu dua sisi: pilih templat, warna, elemen; pratinjau langsung; simpan sebagai templat.
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import IdCard from "../../ui/IdCard.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const COLORS = ["#0F766E", "#0F172A", "#1D4ED8", "#9F1239", "#166534", "#7C2D12"];
	let templateId = $state("");
	let name = $state("Kartu Pelajar 2027");
	let color = $state("#0F766E");
	let photo = $state(true);
	let rules = $state(true);
	let size = $state("CR80");
	let dirty = $state(false);

	const query = createQuery(() => {
		if (!demo.can("HR_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Desainer kartu memerlukan izin HR.");
		return db.all("mod_id_card_templates");
	});

	function load(t: Row | undefined) {
		if (!t) return;
		templateId = t.id;
		name = String(t.name);
		size = String(t.size_code);
		const front = (t.front_json ?? {}) as Record<string, unknown>;
		const back = (t.back_json ?? {}) as Record<string, unknown>;
		color = String(front.warna ?? "#0F766E");
		photo = front.foto !== false;
		rules = back.tata_tertib !== false;
		dirty = false;
	}

	async function save(asNew: boolean) {
		const res = await perform(() => {
			const values = { name, size_code: size, front_json: { warna: color, foto: photo }, back_json: { qr: true, tata_tertib: rules } };
			if (!name.trim()) throw new Error("TEMPLATE_NAME_REQUIRED|Nama templat wajib diisi.");
			return asNew || !templateId ? db.insert("mod_id_card_templates", values) : db.update("mod_id_card_templates", templateId, values);
		}, { success: asNew || !templateId ? "Templat baru disimpan." : "Templat diperbarui." });
		if (res.ok && res.value) {
			templateId = res.value.id;
			dirty = false;
		}
	}
</script>

<PageHeader title={view.label} description="Atur tampilan kartu depan-belakang; kartu yang sudah terbit tidak berubah sampai dicetak ulang (versi baru)." icon="palette" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		{#if demo.can("HR_WRITE")}
			<Button onclick={() => save(true)}>Simpan sebagai baru</Button>
			<Button variant="primary" icon="check" reason={!templateId ? "Pilih templat atau simpan sebagai baru." : !dirty ? "Belum ada perubahan." : null} onclick={() => save(false)}>Simpan</Button>
		{/if}
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="form">
	{#snippet children(templates)}
		<div class="grid gap-4 lg:grid-cols-[20rem_1fr]">
			<section class="space-y-4 rounded-lg border border-slate-200 bg-white p-4">
				<label class="block text-sm"><span class="mb-1 block font-medium">Mulai dari templat</span>
					<select class="min-h-11 w-full rounded-md border border-slate-300 px-3" value={templateId} onchange={(e) => load(templates.find((t) => t.id === (e.currentTarget as HTMLSelectElement).value))}><option value="">— Templat baru —</option>{#each templates as t (t.id)}<option value={t.id}>{t.name}</option>{/each}</select>
				</label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Nama templat</span><input class="min-h-11 w-full rounded-md border border-slate-300 px-3" bind:value={name} oninput={() => (dirty = true)} /></label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Ukuran</span><select class="min-h-11 w-full rounded-md border border-slate-300 px-3" bind:value={size} onchange={() => (dirty = true)}><option value="CR80">CR80 (85,6 × 54 mm)</option><option value="A7">A7</option><option value="CUSTOM">Kustom</option></select></label>
				<fieldset><legend class="mb-1 text-sm font-medium">Warna utama</legend><div class="flex flex-wrap gap-2">{#each COLORS as c}<button type="button" class="size-9 rounded-full ring-2 ring-offset-2 {color === c ? 'ring-slate-900' : 'ring-transparent'}" style="background: {c}" aria-label="Warna {c}" aria-pressed={color === c} onclick={() => { color = c; dirty = true; }}></button>{/each}</div></fieldset>
				<label class="flex items-center justify-between text-sm"><span>Tampilkan foto</span><input type="checkbox" class="size-4 accent-teal-700" bind:checked={photo} onchange={() => (dirty = true)} /></label>
				<label class="flex items-center justify-between text-sm"><span>Tata tertib di belakang</span><input type="checkbox" class="size-4 accent-teal-700" bind:checked={rules} onchange={() => (dirty = true)} /></label>
				{#if !demo.can("HR_WRITE")}<Banner tone="info">Mode lihat saja: peran Anda tidak dapat menyimpan templat.</Banner>{/if}
			</section>
			<section class="rounded-lg border border-slate-200 bg-slate-100 p-6">
				<p class="mb-3 text-sm font-medium text-slate-700">Pratinjau ({size})</p>
				<div class="flex flex-wrap gap-6">
					<figure class="min-w-0"><IdCard name="Rizky Ramadhan" role={demo.terms.student} idNumber="NIS 20260417 · NISN 0098765432" {color} showPhoto={photo} validUntil="2027-07-31" /><figcaption class="mt-2 text-center text-xs text-slate-600">Depan</figcaption></figure>
					<figure class="min-w-0"><IdCard name="Rizky Ramadhan" role={demo.terms.student} idNumber="" side="back" {rules} qr="EDUTREN:STUDENT:demo" /><figcaption class="mt-2 text-center text-xs text-slate-600">Belakang</figcaption></figure>
				</div>
				{#if dirty}<p class="mt-4 text-xs text-amber-700">Perubahan belum disimpan.</p>{/if}
			</section>
		</div>
	{/snippet}
</QueryView>
