<script lang="ts">
	// Cetak massal: pilih rombel → pilih penerima → lembar A4 berisi 8 kartu → cetak (menaikkan versi kartu).
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { titleOf } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import IdCard from "../../ui/IdCard.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let groupId = $state("");
	let picked = $state<string[]>([]);
	let side = $state<"front" | "back">("front");

	const query = createQuery(() => {
		if (!demo.can("HR_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Cetak kartu memerlukan izin HR.");
		return scoped("edu_study_groups", (g) => g.group_type === "PRIMARY_HOMEROOM");
	});
	const students = $derived(groupId ? db.where("mod_students", (s) => s.study_group_id === groupId && s.status === "ACTIVE") : []);
	const chosen = $derived(students.filter((s) => picked.includes(s.id)));
	const cardOf = (s: Row) => db.first("mod_id_cards", (c) => c.person_id === s.id && c.status === "ACTIVE");

	async function print() {
		const res = await perform(() => {
			for (const s of chosen) {
				const old = cardOf(s);
				if (old) db.update("mod_id_cards", old.id, { status: "REVOKED" });
				db.insert("mod_id_cards", { template_id: old?.template_id ?? null, person_id: s.id, holder_name: s.full_name, card_uid: old?.card_uid ?? null, qr_payload: `POSTREN:STUDENT:${s.id.slice(0, 8)}`, status: "ACTIVE", issued_at: new Date().toISOString(), card_version: Number(old?.card_version ?? 0) + 1, valid_until: "2027-07-31" });
			}
			return chosen.length;
		}, { success: (n) => `${n} kartu versi baru diterbitkan; versi lama dicabut.` });
		if (res.ok) window.print();
	}
</script>

<PageHeader title={view.label} description="Lembar A4 berisi 8 kartu; mencetak ulang membuat versi kartu baru dan mencabut versi lama." icon="printer" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}
		<Button icon="rotate" onclick={() => (side = side === "front" ? "back" : "front")}>Sisi {side === "front" ? "belakang" : "depan"}</Button>
		{#if demo.can("HR_WRITE")}<Button variant="primary" icon="printer" reason={chosen.length ? null : "Pilih minimal satu penerima."} onclick={print}>Cetak {chosen.length} kartu</Button>{/if}
	{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards">
	{#snippet children(groups)}
		<div class="grid gap-4 lg:grid-cols-[18rem_1fr]">
			<section class="rounded-lg border border-slate-200 bg-white p-4 print:hidden">
				<label class="block text-sm"><span class="mb-1 block font-medium">Rombel</span><select class="min-h-11 w-full rounded-md border border-slate-300 px-3" bind:value={groupId} onchange={() => (picked = [])}><option value="">— Pilih rombel —</option>{#each groups as g (g.id)}<option value={g.id}>{titleOf("edu_study_groups", g)}</option>{/each}</select></label>
				{#if students.length}
					<div class="mt-3 flex items-center justify-between text-sm"><span>{picked.length}/{students.length} dipilih</span><button type="button" class="text-teal-800 hover:underline" onclick={() => (picked = picked.length === students.length ? [] : students.map((s) => s.id))}>{picked.length === students.length ? "Kosongkan" : "Pilih semua"}</button></div>
					<ul class="mt-2 max-h-96 space-y-1 overflow-y-auto">
						{#each students as s (s.id)}<li><label class="flex min-h-10 items-center gap-2 rounded px-2 text-sm hover:bg-slate-50"><input type="checkbox" class="size-4 accent-teal-700" checked={picked.includes(s.id)} onchange={() => (picked = picked.includes(s.id) ? picked.filter((x) => x !== s.id) : [...picked, s.id])} />{s.full_name}<span class="ml-auto text-xs text-slate-500">v{cardOf(s)?.card_version ?? 0}</span></label></li>{/each}
					</ul>
				{:else if groupId}
					<p class="mt-3 text-sm text-slate-600">Tidak ada peserta didik aktif di rombel ini.</p>
				{/if}
			</section>
			<section class="rounded-lg border border-slate-200 bg-slate-100 p-4">
				{#if chosen.length}
					<div class="grid justify-items-center gap-4 sm:grid-cols-2">
						{#each chosen.slice(0, 8) as s (s.id)}<IdCard name={String(s.full_name)} role={demo.terms.student} idNumber="NIS {s.nis} · NISN {s.nisn}" {side} validUntil="2027-07-31" qr="POSTREN:STUDENT:{s.id.slice(0, 8)}" scale={0.9} />{/each}
					</div>
					{#if chosen.length > 8}<p class="mt-3 text-center text-xs text-slate-600">Pratinjau halaman 1 dari {Math.ceil(chosen.length / 8)}.</p>{/if}
				{:else}
					<Banner tone="info">Pilih rombel dan penerima untuk melihat pratinjau lembar cetak.</Banner>
				{/if}
			</section>
		</div>
	{/snippet}
</QueryView>
