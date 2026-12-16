<script lang="ts">
	// Buku nilai Kurikulum Merdeka per rombel × mapel: formatif per TP (tidak masuk rapor), sumatif lingkup
	// materi & SAS (0–100), nilai rapor berbobot kebijakan lembaga, interval KKTP, dan deskripsi capaian
	// otomatis (TP tertinggi & terendah) sesuai Panduan Pembelajaran dan Asesmen.
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import { demo } from "../state/demo.svelte";
	import { perform } from "../state/query.svelte";
	import Banner from "../ui/Banner.svelte";
	import Button from "../ui/Button.svelte";
	import Icon from "../ui/Icon.svelte";

	interface Props {
		groupId: string;
		subject: string;
		area?: "admin" | "guru";
	}

	const { groupId, subject, area = "admin" }: Props = $props();
	const MARKS = ["TERCAPAI", "PERLU_BIMBINGAN", "BELUM"] as const;
	let errors = $state<Record<string, string>>({});
	let showDescriptions = $state(true);

	const group = $derived(db.get("edu_study_groups", groupId));
	const config = $derived((db.get("cur_curricula", group?.curriculum_id)?.grading_scale_config as { bobot?: { sumatif_lm?: number; sas?: number }; kktp?: number } | undefined) ?? {});
	const wLm = $derived(Number(config.bobot?.sumatif_lm ?? 60));
	const wSas = $derived(Number(config.bobot?.sas ?? 40));
	const components = $derived(db.where("grd_components", (c) => c.study_group_id === groupId && c.subject === subject).sort((a, b) => String(a.assessed_on ?? "").localeCompare(String(b.assessed_on ?? ""))));
	const formative = $derived(components.filter((c) => c.kind === "FORMATIF"));
	const summative = $derived(components.filter((c) => c.kind === "SUMATIF_LM" || (!c.kind && !/Akhir/.test(String(c.name)))));
	const sas = $derived(components.find((c) => c.kind === "SAS" || c.kind === "SAT" || /Akhir/.test(String(c.name))));
	const objectives = $derived(db.where("grd_learning_objectives", (o) => o.subject === subject && o.grade_level_id === group?.grade_level_id).sort((a, b) => Number(a.sequence) - Number(b.sequence)));
	const allGroupStudents = $derived(db.where("mod_students", (s) => s.study_group_id === groupId && s.status === "ACTIVE").sort((a, b) => String(a.full_name).localeCompare(String(b.full_name))));
	const mySplitAssignment = $derived.by(() => {
		if (area !== "guru") return null;
		const me = db.persona.teacherEmployeeId;
		const subj = db.first("edu_subjects", (x) => x.scope_id === group?.scope_id && x.name === subject);
		if (!subj) return null;
		const mine = db.first("edu_teaching_assignments", (a) => a.study_group_id === groupId && a.subject_id === subj.id && a.employee_id === me && a.status === "ACTIVE");
		if (!mine) return null;
		const members = db.where("edu_teaching_group_members", (m) => m.assignment_id === mine.id);
		return members.length ? { assignment: mine, memberIds: new Set(members.map((m) => String(m.student_id))) } : null;
	});
	const students = $derived(mySplitAssignment ? allGroupStudents.filter((s) => mySplitAssignment.memberIds.has(s.id)) : allGroupStudents);
	const kktp = $derived(Number(components[0]?.kktp ?? config.kktp ?? 75));
	const canWrite = $derived(demo.can("ACADEMIC_WRITE", area));
	const allFinal = $derived(components.filter((c) => c.kind !== "FORMATIF").every((c) => db.where("grd_scores", (s) => s.component_id === c.id).every((s) => s.status === "FINAL")));

	function score(comp: Row | undefined, student: Row): Row | undefined {
		return comp ? db.first("grd_scores", (s) => s.component_id === comp.id && s.student_id === student.id) : undefined;
	}

	function reportScore(student: Row): number | null {
		const lm = summative.map((c) => score(c, student)).filter((s): s is Row => !!s).map((s) => Number(s.score));
		const final = score(sas, student);
		if (!lm.length || !final) return null;
		const avg = lm.reduce((a, b) => a + b, 0) / lm.length;
		return Math.round((avg * wLm + Number(final.score) * wSas) / (wLm + wSas));
	}

	function interval(value: number | null): { label: string; cls: string } {
		if (value === null) return { label: "Belum lengkap", cls: "text-slate-500" };
		if (value <= 60) return { label: "Remedial seluruhnya", cls: "text-rose-700" };
		if (value <= 70) return { label: "Remedial sebagian", cls: "text-amber-800" };
		if (value <= 80) return { label: "Tuntas", cls: "text-emerald-800" };
		return { label: "Pengayaan", cls: "text-teal-800" };
	}

	/** Teks TP dari kode "TP 1–2" (pakai deskripsi TP pertama dalam rentang). */
	function tpText(code: unknown): string {
		const n = Number(/(\d+)/.exec(String(code ?? ""))?.[1] ?? 0);
		const tp = objectives.find((o) => Number(o.sequence) === n) ?? objectives[0];
		return tp ? String(tp.description).charAt(0).toLowerCase() + String(tp.description).slice(1) : String(code ?? "materi");
	}

	function description(student: Row): string {
		const parts = summative.map((c) => ({ c, s: score(c, student) })).filter((x): x is { c: Row; s: Row } => !!x.s);
		if (!parts.length) return "Belum ada sumatif.";
		const best = parts.reduce((a, b) => (Number(b.s.score) > Number(a.s.score) ? b : a));
		const worst = parts.reduce((a, b) => (Number(b.s.score) < Number(a.s.score) ? b : a));
		const hi = `Menunjukkan penguasaan yang baik dalam ${tpText(best.c.objective_code)}.`;
		return Number(worst.s.score) < kktp + 5 && worst !== best ? `${hi} Perlu bantuan dalam ${tpText(worst.c.objective_code)}.` : `${hi} Pertahankan konsistensi pada seluruh tujuan pembelajaran.`;
	}

	function save(comp: Row, student: Row, text: string) {
		const key = `${comp.id}:${student.id}`;
		if (text.trim() === "") return;
		const value = Number(text.replace(",", "."));
		if (Number.isNaN(value) || value < 0 || value > 100) {
			errors = { ...errors, [key]: "Nilai 0–100" };
			return;
		}
		const { [key]: _drop, ...rest } = errors;
		errors = rest;
		const existing = score(comp, student);
		if (existing?.status === "FINAL") return;
		if (existing) db.update("grd_scores", existing.id, { score: value });
		else db.insert("grd_scores", { scope_type: "INSTITUTION", scope_id: comp.scope_id, component_id: comp.id, student_id: student.id, score: value, letter: null, narrative: null, status: "DRAFT" });
	}

	function cycle(comp: Row, student: Row) {
		if (!canWrite) return;
		const existing = score(comp, student);
		const current = MARKS.indexOf((existing?.mark as (typeof MARKS)[number]) ?? "BELUM");
		const next = MARKS[(current + 1) % MARKS.length];
		if (existing) db.update("grd_scores", existing.id, { mark: next });
		else db.insert("grd_scores", { scope_type: "INSTITUTION", scope_id: comp.scope_id, component_id: comp.id, student_id: student.id, score: next === "TERCAPAI" ? 80 : 65, letter: null, narrative: null, status: "FINAL", mark: next });
	}

	async function finalize() {
		const missing = students.filter((s) => reportScore(s) === null).length;
		if (missing) {
			demo.toast(`${missing} peserta didik belum lengkap`, "danger", "Lengkapi sumatif lingkup materi dan SAS sebelum mengunci (SCORES_INCOMPLETE).");
			return;
		}
		await perform(() => {
			for (const c of components) for (const s of db.where("grd_scores", (x) => x.component_id === c.id && x.status !== "FINAL")) db.update("grd_scores", s.id, { status: "FINAL" });
		}, { success: `Nilai ${subject} ${String(group?.name ?? "")} dikunci dan masuk rapor beserta deskripsi capaian.` });
	}

	const markIcon: Record<string, { icon: string; cls: string; label: string }> = {
		TERCAPAI: { icon: "check", cls: "bg-emerald-100 text-emerald-800", label: "Tercapai" },
		PERLU_BIMBINGAN: { icon: "alert", cls: "bg-amber-100 text-amber-900", label: "Perlu bimbingan" },
		BELUM: { icon: "x", cls: "bg-rose-100 text-rose-800", label: "Belum tercapai" },
	};
</script>

<div class="mb-2 flex flex-wrap items-center gap-2 text-xs text-slate-600">
	<span class="rounded bg-slate-100 px-2 py-1">Nilai rapor = sumatif lingkup materi {wLm}% + SAS {wSas}%</span>
	<span class="rounded bg-slate-100 px-2 py-1">KKTP {kktp}</span>
	<span class="rounded bg-slate-100 px-2 py-1">Formatif tidak masuk nilai rapor</span>
	<label class="ml-auto flex items-center gap-1.5"><input type="checkbox" bind:checked={showDescriptions} class="size-4 accent-teal-700" />Deskripsi capaian</label>
	{#if canWrite}<Button size="sm" variant="primary" icon="lock" disabled={allFinal} onclick={finalize}>{allFinal ? "Sudah dikunci" : "Kunci nilai"}</Button>{/if}
</div>

{#if components.length === 0}
	<Banner tone="info">Belum ada asesmen untuk {subject} di rombel ini. Tambahkan di menu Asesmen & komponen (formatif per TP, sumatif lingkup materi, SAS).</Banner>
{:else}
	<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
		<table class="w-full min-w-[760px] text-sm">
			<thead class="bg-slate-50 text-xs text-slate-600">
				<tr>
					<th rowspan="2" class="sticky left-0 z-10 bg-slate-50 px-3 py-2 text-left">Peserta didik</th>
					{#if formative.length}<th colspan={formative.length} class="border-l border-slate-200 px-2 py-1 text-center">Formatif (per TP)</th>{/if}
					<th colspan={summative.length + (sas ? 1 : 0)} class="border-l border-slate-200 px-2 py-1 text-center">Sumatif</th>
					<th rowspan="2" class="border-l border-slate-200 px-2 py-2 text-center">Nilai rapor</th>
					<th rowspan="2" class="px-2 py-2 text-left">Ketuntasan</th>
					{#if showDescriptions}<th rowspan="2" class="min-w-64 px-2 py-2 text-left">Deskripsi capaian kompetensi</th>{/if}
				</tr>
				<tr>
					{#each formative as c (c.id)}<th class="border-l border-slate-200 px-1 py-1 text-center font-medium" title={tpText(c.objective_code)}>{c.objective_code}</th>{/each}
					{#each summative as c, i (c.id)}<th class="border-l border-slate-200 px-1 py-1 text-center font-medium" title={String(c.name)}>LM {i + 1}<span class="block text-[10px] font-normal text-slate-500">{c.objective_code ?? ""}</span></th>{/each}
					{#if sas}<th class="border-l border-slate-200 px-1 py-1 text-center font-medium">SAS</th>{/if}
				</tr>
			</thead>
			<tbody>
				{#each students as st (st.id)}
					{@const value = reportScore(st)}
					{@const iv = interval(value)}
					<tr class="border-t border-slate-100 align-top">
						<th scope="row" class="sticky left-0 z-10 max-w-48 bg-white px-3 py-2 text-left font-medium"><span class="block truncate">{st.full_name}</span><span class="block text-[11px] font-normal text-slate-500">{st.nis}</span></th>
						{#each formative as c (c.id)}
							{@const m = markIcon[String(score(c, st)?.mark ?? "")]}
							<td class="border-l border-slate-100 px-1 py-1.5 text-center"><button type="button" class="mx-auto grid size-8 place-items-center rounded-full {m ? m.cls : 'bg-slate-100 text-slate-400'}" aria-label="{st.full_name} {c.objective_code}: {m?.label ?? 'belum dinilai'}" disabled={!canWrite} onclick={() => cycle(c, st)}><Icon name={m?.icon ?? "minus"} size={14} /></button></td>
						{/each}
						{#each [...summative, ...(sas ? [sas] : [])] as c (c.id)}
							{@const s = score(c, st)}
							{@const key = `${c.id}:${st.id}`}
							<td class="border-l border-slate-100 px-1 py-1 text-center">
								<input type="text" inputmode="decimal" value={s ? String(s.score) : ""} disabled={!canWrite || s?.status === "FINAL"} aria-label="{st.full_name} {c.name}" aria-invalid={!!errors[key]} onchange={(e) => save(c, st, (e.currentTarget as HTMLInputElement).value)} class="min-h-9 w-14 rounded border px-1 text-center tabular-nums {errors[key] ? 'border-rose-400 bg-rose-50' : s && Number(s.score) < kktp ? 'border-amber-300 bg-amber-50' : 'border-slate-200'} disabled:bg-slate-50 disabled:text-slate-700" />
								{#if errors[key]}<span class="block text-[10px] text-rose-700">{errors[key]}</span>{/if}
							</td>
						{/each}
						<td class="border-l border-slate-100 px-2 py-2 text-center text-base font-semibold tabular-nums">{value ?? "—"}</td>
						<td class="px-2 py-2 text-xs font-medium {iv.cls}">{iv.label}</td>
						{#if showDescriptions}<td class="px-2 py-2 text-xs text-slate-700">{value === null ? "—" : description(st)}</td>{/if}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
	<p class="mt-2 text-xs text-slate-500">Klik ikon formatif untuk berganti: tercapai → perlu bimbingan → belum. Nilai di bawah KKTP disorot; ketuntasan memakai interval KKTP (0–60 remedial seluruhnya, 61–70 sebagian, 71–80 tuntas, 81–100 pengayaan).</p>
{/if}
