<script lang="ts">
	// Nilai mata kuliah per kelas kuliah: tugas 25%, UTS 30%, UAS 35%, partisipasi 10% → nilai akhir →
	// huruf mutu & bobot (peraturan akademik STAI, kerangka SN-Dikti). Finalkan agar masuk KHS/PDDIKTI.
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { ptLetter } from "../data/seed/helpers";
	import { demo } from "../state/demo.svelte";
	import { perform } from "../state/query.svelte";
	import Button from "../ui/Button.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";

	interface Props {
		offeringId: string;
		area?: "admin" | "guru";
	}

	const { offeringId, area = "guru" }: Props = $props();
	const FIELDS: [string, string, number][] = [
		["assignment_score", "Tugas", 0.25],
		["midterm_score", "UTS", 0.3],
		["final_exam_score", "UAS", 0.35],
		["participation_score", "Partisipasi", 0.1],
	];
	let errors = $state<Record<string, string>>({});
	const rows = $derived(db.where("pt_grades", (g) => g.offering_id === offeringId).sort((a, b) => String(db.get("mod_students", a.student_id)?.full_name).localeCompare(String(db.get("mod_students", b.student_id)?.full_name))));
	const canWrite = $derived(demo.can("ACADEMIC_WRITE", area));

	function preview(g: Row): number | null {
		if (FIELDS.some(([f]) => g[f] === null || g[f] === undefined || g[f] === "")) return null;
		return Math.round(FIELDS.reduce((n, [f, , w]) => n + Number(g[f]) * w, 0) * 100) / 100;
	}

	function save(g: Row, field: string, text: string) {
		const key = `${g.id}:${field}`;
		const value = text.trim() === "" ? null : Number(text.replace(",", "."));
		if (value !== null && (Number.isNaN(value) || value < 0 || value > 100)) {
			errors = { ...errors, [key]: "0–100" };
			return;
		}
		const { [key]: _x, ...rest } = errors;
		errors = rest;
		db.update("pt_grades", g.id, { [field]: value });
	}

	async function finalizeAll() {
		const ready = rows.filter((g) => g.status === "DRAFT" && preview(g) !== null);
		const missing = rows.filter((g) => g.status === "DRAFT" && preview(g) === null).length;
		await perform(() => {
			for (const g of ready) {
				const final = preview(g) as number;
				const { letter, point } = ptLetter(final);
				db.update("pt_grades", g.id, { final_score: final, letter, grade_point: point, status: "FINAL" });
			}
		}, { success: `${ready.length} nilai difinalkan${missing ? `; ${missing} belum lengkap tetap draf` : ""}. KHS mahasiswa diperbarui.` });
	}
</script>

<div class="mb-2 flex flex-wrap items-center gap-2 text-xs text-slate-600">
	<span class="rounded bg-slate-100 px-2 py-1">Tugas 25% · UTS 30% · UAS 35% · Partisipasi 10%</span>
	<span class="rounded bg-slate-100 px-2 py-1">A ≥ 85 · A- ≥ 80 · B+ ≥ 75 · B ≥ 70 · B- ≥ 65 · C+ ≥ 60 · C ≥ 55 · D ≥ 40 · E</span>
	{#if canWrite}<span class="ml-auto"><Button size="sm" variant="primary" icon="lock" disabled={rows.every((g) => g.status !== "DRAFT")} onclick={finalizeAll}>Finalkan nilai lengkap</Button></span>{/if}
</div>
<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
	<table class="w-full min-w-[720px] text-sm">
		<thead class="bg-slate-50 text-xs text-slate-600"><tr><th class="sticky left-0 z-10 bg-slate-50 px-3 py-2 text-left">Mahasiswa</th>{#each FIELDS as [, label] (label)}<th class="px-1 py-2 text-center">{label}</th>{/each}<th class="px-2 py-2 text-center">Nilai akhir</th><th class="px-2 py-2 text-center">Huruf</th><th class="px-2 py-2 text-left">Status</th></tr></thead>
		<tbody>
			{#each rows as g (g.id)}
				{@const s = db.get("mod_students", g.student_id)}
				{@const value = g.status === "DRAFT" ? preview(g) : Number(g.final_score)}
				{@const letter = value === null ? null : g.status === "DRAFT" ? ptLetter(value).letter : g.letter}
				<tr class="border-t border-slate-100">
					<th scope="row" class="sticky left-0 z-10 max-w-48 bg-white px-3 py-2 text-left font-medium"><span class="block truncate">{s?.full_name}</span><span class="block text-[11px] font-normal text-slate-500">{s?.nis}</span></th>
					{#each FIELDS as [field, label] (field)}
						{@const key = `${g.id}:${field}`}
						<td class="px-1 py-1 text-center"><input type="text" inputmode="decimal" value={g[field] ?? ""} disabled={!canWrite || g.status !== "DRAFT"} aria-label="{s?.full_name} {label}" aria-invalid={!!errors[key]} onchange={(e) => save(g, field, (e.currentTarget as HTMLInputElement).value)} class="min-h-9 w-14 rounded border px-1 text-center tabular-nums {errors[key] ? 'border-rose-400 bg-rose-50' : 'border-slate-200'} disabled:bg-slate-50" /></td>
					{/each}
					<td class="px-2 py-2 text-center font-semibold tabular-nums">{value ?? "—"}</td>
					<td class="px-2 py-2 text-center text-base font-bold {letter === 'D' || letter === 'E' ? 'text-rose-700' : ''}">{letter ?? "—"}</td>
					<td class="px-2 py-2"><StatusBadge value={g.status} /></td>
				</tr>
			{:else}
				<tr><td colspan="8" class="px-3 py-4 text-sm text-slate-500">Belum ada mahasiswa (KRS belum disetujui).</td></tr>
			{/each}
		</tbody>
	</table>
</div>
<p class="mt-2 text-xs text-slate-500">Nilai D/E pada MK wajib harus diulang. Revisi nilai final memerlukan persetujuan Kaprodi (aksi Revisi nilai, tercatat di audit).</p>
