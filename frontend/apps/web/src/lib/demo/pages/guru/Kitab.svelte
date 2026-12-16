<script lang="ts">
	// Progres kitab per kelas diniyah: bab & halaman yang sudah dikaji, metode (sorogan/bandongan/klasikal),
	// dan pencatatan pertemuan berikutnya.
	import { dateId, isoDate } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import { mySchedules } from "./ctx";

	let adding = $state<{ kitab: Row; group: Row } | null>(null);
	let form = $state({ chapter: "", from: 1, to: 4, note: "" });

	const query = createQuery(() => {
		const pairs: { kitab: Row; group: Row; progress: Row[] }[] = [];
		const seen = new Set<string>();
		for (const s of mySchedules()) {
			const title = /\(([^)]+)\)/.exec(String(s.subject))?.[1];
			const kitab = title ? db.first("pst_kitabs", (k) => k.title === title) : undefined;
			const group = db.get("edu_study_groups", s.study_group_id);
			if (!kitab || !group || seen.has(`${kitab.id}:${group.id}`)) continue;
			seen.add(`${kitab.id}:${group.id}`);
			pairs.push({ kitab, group, progress: db.where("pst_kitab_progress", (p) => p.kitab_id === kitab.id && p.study_group_id === group.id).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on))) });
		}
		return pairs;
	}, { isEmpty: (rows) => rows.length === 0 });

	async function save() {
		const a = adding;
		if (!a || !form.chapter.trim()) return;
		const res = await perform(() => db.insert("pst_kitab_progress", { scope_type: "INSTITUTION", scope_id: a.group.scope_id, kitab_id: a.kitab.id, study_group_id: a.group.id, student_id: null, recorded_on: isoDate(new Date()), chapter: form.chapter, page_from: form.from, page_to: form.to, teacher_employee_id: db.persona.teacherEmployeeId, note: form.note || null }), { success: "Progres kitab dicatat." });
		if (res.ok) adding = null;
	}
</script>

<PageHeader title="Progres kitab" description="Kitab yang Anda ajarkan di kelas diniyah beserta bab/halaman terakhir." icon="book-open" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Progres kitab" }]} />

<QueryView {query} skeleton="cards" emptyTitle="Belum ada kitab" emptyDescription="Jadwal diniyah Anda belum terhubung ke daftar kitab.">
	{#snippet children(rows)}
		<ul class="grid gap-3 md:grid-cols-2">
			{#each rows as r (`${r.kitab.id}:${r.group.id}`)}
				{@const last = r.progress[0]}
				<li class="rounded-lg border border-slate-200 bg-white p-4">
					<p class="font-semibold">{r.kitab.title} <span class="text-sm font-normal text-slate-500">· {r.kitab.author}</span></p>
					<p class="text-sm text-slate-600">{r.group.name} · {enumLabel(r.kitab.field)} · {enumLabel(r.kitab.method)}</p>
					<div class="mt-2"><Progress value={Number(/\d+/.exec(String(last?.chapter ?? "0"))?.[0] ?? 0)} max={Number(r.kitab.total_chapters ?? 10)} label="Bab" showValue /></div>
					<p class="mt-1 text-xs text-slate-500">{last ? `Terakhir ${dateId(last.recorded_on)}: ${String(last.chapter)}, hlm ${String(last.page_from)}–${String(last.page_to)}` : "Belum ada catatan"}</p>
					<div class="mt-3"><Button size="sm" icon="plus" onclick={() => { adding = { kitab: r.kitab, group: r.group }; form = { chapter: String(last?.chapter ?? "Bab 1"), from: Number(last?.page_to ?? 0) + 1, to: Number(last?.page_to ?? 0) + 4, note: "" }; }}>Catat pertemuan</Button></div>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<Dialog open={!!adding} title="Catat progres {adding?.kitab.title ?? ''}" description={String(adding?.group.name ?? "")} onClose={() => (adding = null)}>
	<div class="space-y-3">
		<label class="block text-sm"><span class="mb-1 block font-medium">Bab / fasal</span><input bind:value={form.chapter} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		<div class="grid grid-cols-2 gap-3"><label class="text-sm"><span class="mb-1 block font-medium">Halaman dari</span><input type="number" bind:value={form.from} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label><label class="text-sm"><span class="mb-1 block font-medium">sampai</span><input type="number" bind:value={form.to} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label></div>
		<label class="block text-sm"><span class="mb-1 block font-medium">Catatan</span><input bind:value={form.note} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
	</div>
	{#snippet footer()}<Button onclick={() => (adding = null)}>Batal</Button><Button variant="primary" onclick={save}>Simpan</Button>{/snippet}
</Dialog>
