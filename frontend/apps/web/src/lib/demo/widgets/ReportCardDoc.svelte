<script lang="ts">
	// Rapor (format akademik Kurikulum Merdeka): nilai akhir per mapel + capaian, kehadiran, catatan wali.
	import { dateId } from "../core/format";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { refLabel } from "../data/titles";

	interface Props {
		card: Row;
	}

	const { card }: Props = $props();
	const student = $derived(db.get("mod_students", card.student_id));
	const group = $derived(student ? db.get("edu_study_groups", student.study_group_id) : undefined);
	const subjects = $derived([...new Set(db.where("grd_components", (c) => c.study_group_id === student?.study_group_id).map((c) => String(c.subject)))]);
	const payload = $derived((card.payload ?? {}) as Record<string, unknown>);

	function final(subject: string): { score: number | null; narrative: string } {
		const comps = db.where("grd_components", (c) => c.study_group_id === student?.study_group_id && c.subject === subject);
		let total = 0;
		let weight = 0;
		let narrative = "";
		for (const c of comps) {
			const s = db.first("grd_scores", (x) => x.component_id === c.id && x.student_id === card.student_id);
			if (s) {
				total += Number(s.score) * Number(c.weight_pct);
				weight += Number(c.weight_pct);
				narrative = String(s.narrative ?? narrative);
			}
		}
		return { score: weight ? Math.round(total / weight) : null, narrative };
	}
</script>

<article class="relative mx-auto max-w-3xl rounded-lg border border-slate-300 bg-white p-6 text-sm print:border-0">
	{#if card.status !== "PUBLISHED"}<div class="pointer-events-none absolute inset-0 grid place-items-center"><span class="-rotate-12 text-5xl font-bold text-slate-200">DRAF</span></div>{/if}
	<header class="text-center"><p class="text-xs tracking-wide uppercase">Laporan Hasil Belajar</p><p class="text-lg font-semibold">SMA Al-Hikmah Bandung</p></header>
	<dl class="mt-4 grid grid-cols-2 gap-x-6 gap-y-1">
		<div class="flex gap-2"><dt class="w-24 text-slate-500">Nama</dt><dd class="font-medium">{student?.full_name}</dd></div>
		<div class="flex gap-2"><dt class="w-24 text-slate-500">Kelas</dt><dd>{group?.name ?? student?.grade}</dd></div>
		<div class="flex gap-2"><dt class="w-24 text-slate-500">NIS/NISN</dt><dd>{student?.nis} / {student?.nisn}</dd></div>
		<div class="flex gap-2"><dt class="w-24 text-slate-500">Semester</dt><dd>{refLabel("edu_academic_periods", card.period_id)}</dd></div>
	</dl>
	<table class="mt-4 w-full border-collapse">
		<thead><tr class="bg-slate-100 text-left text-xs"><th class="border border-slate-300 px-2 py-1.5">No</th><th class="border border-slate-300 px-2 py-1.5">Mata pelajaran</th><th class="border border-slate-300 px-2 py-1.5 text-center">Nilai akhir</th><th class="border border-slate-300 px-2 py-1.5">Capaian kompetensi</th></tr></thead>
		<tbody>
			{#each subjects as subject, i (subject)}
				{@const f = final(subject)}
				<tr><td class="border border-slate-300 px-2 py-1.5 text-center">{i + 1}</td><td class="border border-slate-300 px-2 py-1.5">{subject}</td><td class="border border-slate-300 px-2 py-1.5 text-center font-semibold tabular-nums {f.score !== null && f.score < 75 ? 'text-rose-700' : ''}">{f.score ?? "—"}</td><td class="border border-slate-300 px-2 py-1.5 text-xs">{f.narrative || "—"}</td></tr>
			{/each}
		</tbody>
	</table>
	<div class="mt-4 grid gap-4 sm:grid-cols-2">
		<table class="w-full border-collapse text-xs"><caption class="mb-1 text-left text-sm font-semibold">Ketidakhadiran</caption><tbody>{#each [["Sakit", payload.sakit], ["Izin", payload.izin], ["Tanpa keterangan", payload.alpa]] as [k, v]}<tr><td class="border border-slate-300 px-2 py-1">{k}</td><td class="border border-slate-300 px-2 py-1 text-right">{v ?? 0} hari</td></tr>{/each}</tbody></table>
		<div><p class="text-sm font-semibold">Catatan wali kelas</p><p class="mt-1 rounded border border-slate-300 p-2 text-xs">{payload.catatan_wali ?? "—"}</p></div>
	</div>
	<footer class="mt-6 flex justify-between text-center text-xs"><div><p>Orang tua/wali</p><div class="h-12"></div><p>(.................)</p></div><div><p>Bandung, {dateId(card.published_at ?? "2026-12-19", "long")}</p><p>Wali kelas</p><div class="h-12"></div><p class="font-semibold underline">{refLabel("mod_employees", group?.homeroom_employee_id)}</p></div></footer>
</article>
