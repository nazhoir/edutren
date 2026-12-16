<script lang="ts">
	// Matriks peserta × unit kompetensi: nilai & hasil (K/BK), nilai akhir dan predikat; instruktur dapat
	// menginput nilai unit langsung (nilai ≥ 70 = Kompeten).
	import { isoDate } from "../core/format";
	import { enumLabel } from "../core/labels";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { demo } from "../state/demo.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";

	interface Props {
		batchId: string;
		area?: "admin" | "guru";
	}

	const { batchId, area = "admin" }: Props = $props();
	let errors = $state<Record<string, string>>({});
	const batch = $derived(db.get("crs_batches", batchId));
	const units = $derived(db.where("crs_competency_units", (u) => u.program_id === batch?.program_id).sort((a, b) => Number(a.sequence) - Number(b.sequence)));
	const enrollments = $derived(db.where("crs_enrollments", (e) => e.batch_id === batchId && e.status !== "WITHDRAWN"));
	const canWrite = $derived(demo.can("ACADEMIC_WRITE", area) && batch?.status !== "FINISHED");

	function assessment(e: Row, u: Row): Row | undefined {
		return db.first("crs_assessments", (a) => a.enrollment_id === e.id && a.unit_id === u.id);
	}

	function save(e: Row, u: Row, text: string) {
		const key = `${e.id}:${u.id}`;
		const value = Number(text);
		if (text === "" || Number.isNaN(value) || value < 0 || value > 100) {
			errors = { ...errors, [key]: "0–100" };
			return;
		}
		const { [key]: _x, ...rest } = errors;
		errors = rest;
		const existing = assessment(e, u);
		const result = value >= 70 ? "KOMPETEN" : "BELUM_KOMPETEN";
		if (existing) db.update("crs_assessments", existing.id, { score: value, result });
		else db.insert("crs_assessments", { scope_type: "INSTITUTION", scope_id: e.scope_id, enrollment_id: e.id, unit_id: u.id, kind: "PRAKTIK", score: value, result, assessor_name: String(db.get("mod_employees", batch?.instructor_employee_id)?.full_name ?? "Instruktur"), assessed_on: isoDate(new Date()) });
	}

	function summary(e: Row): { avg: number | null; competent: number } {
		const rows = units.map((u) => assessment(e, u)).filter((a): a is Row => !!a);
		return { avg: rows.length ? Math.round((rows.reduce((n, a) => n + Number(a.score), 0) / rows.length) * 10) / 10 : null, competent: rows.filter((a) => a.result === "KOMPETEN").length };
	}
</script>

<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
	<table class="w-full min-w-[720px] text-sm">
		<thead class="bg-slate-50 text-xs text-slate-600">
			<tr>
				<th class="sticky left-0 z-10 bg-slate-50 px-3 py-2 text-left">Peserta</th>
				{#each units as u (u.id)}<th class="border-l border-slate-200 px-1 py-2 text-center font-medium" title={String(u.title)}><span class="block font-mono text-[10px]">{u.code}</span><span class="block max-w-28 truncate">{u.title}</span></th>{/each}
				<th class="border-l border-slate-200 px-2 py-2 text-center">Kompeten</th>
				<th class="px-2 py-2 text-center">Nilai akhir</th>
				<th class="px-2 py-2 text-left">Status</th>
			</tr>
		</thead>
		<tbody>
			{#each enrollments as e (e.id)}
				{@const st = db.get("mod_students", e.student_id)}
				{@const sum = summary(e)}
				<tr class="border-t border-slate-100">
					<th scope="row" class="sticky left-0 z-10 max-w-44 bg-white px-3 py-2 text-left font-medium"><span class="block truncate">{st?.full_name}</span><span class="block text-[11px] font-normal text-slate-500">{st?.nis}</span></th>
					{#each units as u (u.id)}
						{@const a = assessment(e, u)}
						{@const key = `${e.id}:${u.id}`}
						<td class="border-l border-slate-100 px-1 py-1 text-center">
							{#if canWrite}<input type="text" inputmode="numeric" value={a ? String(a.score) : ""} aria-label="{st?.full_name} {u.title}" aria-invalid={!!errors[key]} onchange={(ev) => save(e, u, (ev.currentTarget as HTMLInputElement).value)} class="min-h-9 w-14 rounded border px-1 text-center tabular-nums {errors[key] ? 'border-rose-400 bg-rose-50' : a?.result === 'BELUM_KOMPETEN' ? 'border-amber-300 bg-amber-50' : 'border-slate-200'}" />{:else}<span class="tabular-nums {a?.result === 'BELUM_KOMPETEN' ? 'text-amber-800' : ''}">{a ? a.score : "—"}</span>{/if}
							<span class="block text-[10px] {a?.result === 'KOMPETEN' ? 'text-emerald-700' : 'text-amber-800'}">{a ? (a.result === "KOMPETEN" ? "K" : "BK") : ""}</span>
						</td>
					{/each}
					<td class="border-l border-slate-100 px-2 py-2 text-center tabular-nums">{sum.competent}/{units.length}</td>
					<td class="px-2 py-2 text-center font-semibold tabular-nums">{e.final_score ?? sum.avg ?? "—"}{#if e.predicate}<span class="block text-[10px] font-normal">{enumLabel(e.predicate)}</span>{/if}</td>
					<td class="px-2 py-2"><StatusBadge value={e.status} /></td>
				</tr>
			{/each}
		</tbody>
	</table>
</div>
<p class="mt-2 text-xs text-slate-500">K = kompeten (≥ 70), BK = belum kompeten → jadwalkan uji ulang. Sertifikat kursus terbit bila semua unit kompeten.</p>
