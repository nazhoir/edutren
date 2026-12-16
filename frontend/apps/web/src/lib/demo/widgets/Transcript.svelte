<script lang="ts">
	// KHS per semester & transkrip akademik mahasiswa: huruf mutu, bobot, SKS, mutu, IPS/IPK, predikat.
	import { enumLabel } from "../core/labels";
	import type { Row } from "../core/types";
	import { db } from "../data/db.svelte";
	import Button from "../ui/Button.svelte";
	import StatCard from "../ui/StatCard.svelte";
	import StatusBadge from "../ui/StatusBadge.svelte";
	import Tabs from "../ui/Tabs.svelte";

	interface Props {
		studentId: string;
	}

	const { studentId }: Props = $props();
	let tab = $state("khs");
	let semester = $state(0);

	const student = $derived(db.get("mod_students", studentId));
	const program = $derived(db.get("pt_study_programs", student?.study_program_id));
	const semesters = $derived(db.where("pt_student_semesters", (s) => s.student_id === studentId).sort((a, b) => Number(a.semester_no) - Number(b.semester_no)));
	const grades = $derived(
		db
			.where("pt_grades", (g) => g.student_id === studentId)
			.map((g) => {
				const offering = db.get("pt_class_offerings", g.offering_id);
				const course = db.get("pt_courses", offering?.course_id);
				return { g, offering, course, period: String(offering?.period_id ?? "") };
			})
			.filter((x) => !!x.course),
	);
	const shownSemester = $derived(semester || Number(semesters.filter((s) => s.ips !== null).at(-1)?.semester_no ?? semesters.at(-1)?.semester_no ?? 1));
	const semRow = $derived(semesters.find((s) => Number(s.semester_no) === shownSemester));
	const khs = $derived(grades.filter((x) => x.period === String(semRow?.period_id ?? "")));
	const finals = $derived(grades.filter((x) => x.g.status === "FINAL" || x.g.status === "REVISED").sort((a, b) => Number(a.course?.semester) - Number(b.course?.semester) || String(a.course?.code).localeCompare(String(b.course?.code))));
	const totalSks = $derived(finals.reduce((n, x) => n + Number(x.course?.sks ?? 0), 0));
	const totalMutu = $derived(finals.reduce((n, x) => n + Number(x.course?.sks ?? 0) * Number(x.g.grade_point ?? 0), 0));
	const ipk = $derived(totalSks ? Math.round((totalMutu / totalSks) * 100) / 100 : 0);
	const predicate = $derived(ipk > 3.5 ? "PUJIAN" : ipk > 3 ? "SANGAT_MEMUASKAN" : ipk >= 2.76 ? "MEMUASKAN" : null);

	function mutu(x: { g: Row; course: Row | undefined }): string {
		return x.g.grade_point === null || x.g.grade_point === undefined ? "—" : (Number(x.course?.sks ?? 0) * Number(x.g.grade_point)).toFixed(2);
	}
</script>

{#if student}
	<div class="mb-3 grid gap-3 sm:grid-cols-4">
		<StatCard label="IPK" value={ipk.toFixed(2)} icon="award" tone="success" hint={predicate ? enumLabel(predicate) : "Belum memenuhi predikat"} />
		<StatCard label="SKS lulus" value={String(totalSks)} icon="layers" hint="dari 144 SKS sarjana" />
		<StatCard label="Semester" value={String(semesters.length)} icon="calendar" hint={String(program?.name ?? "")} />
		<StatCard label="Status" value={enumLabel(semesters.at(-1)?.status ?? student.status)} icon="activity" />
	</div>
	<Tabs tabs={[{ key: "khs", label: "KHS per semester" }, { key: "transkrip", label: "Transkrip" }, { key: "riwayat", label: "Riwayat status" }]} active={tab} onChange={(k) => (tab = k)} />
	{#if tab === "khs"}
		<div class="mb-2 flex flex-wrap items-center gap-2">
			<label class="sr-only" for="khs-sem">Semester</label>
			<select id="khs-sem" class="min-h-10 rounded-md border border-slate-300 bg-white px-3 text-sm" value={String(shownSemester)} onchange={(e) => (semester = Number((e.currentTarget as HTMLSelectElement).value))}>{#each semesters as s (s.id)}<option value={String(s.semester_no)}>Semester {s.semester_no}</option>{/each}</select>
			<span class="text-sm text-slate-700">IPS <b>{semRow?.ips ?? "—"}</b> · IPK <b>{semRow?.ipk ?? "—"}</b> · {semRow?.sks_taken ?? 0} SKS</span>
			<span class="ml-auto"><Button size="sm" icon="printer" onclick={() => window.print()}>Cetak KHS</Button></span>
		</div>
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[620px] text-sm">
				<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Kode</th><th class="px-2 py-2">Mata kuliah</th><th class="px-2 py-2 text-right">SKS</th><th class="px-2 py-2 text-right">Nilai</th><th class="px-2 py-2 text-center">Huruf</th><th class="px-2 py-2 text-right">Bobot</th><th class="px-2 py-2 text-right">Mutu</th></tr></thead>
				<tbody>
					{#each khs as x (x.g.id)}
						<tr class="border-t border-slate-100"><td class="px-3 py-2 font-mono text-xs">{x.course?.code}</td><td class="px-2 py-2">{x.course?.name}{#if x.g.status === "DRAFT"}<span class="ml-1"><StatusBadge value="DRAFT" label="Belum final" /></span>{/if}</td><td class="px-2 py-2 text-right">{x.course?.sks}</td><td class="px-2 py-2 text-right tabular-nums">{x.g.final_score ?? "—"}</td><td class="px-2 py-2 text-center font-semibold">{x.g.letter ?? "—"}</td><td class="px-2 py-2 text-right tabular-nums">{x.g.grade_point ?? "—"}</td><td class="px-2 py-2 text-right tabular-nums">{mutu(x)}</td></tr>
					{:else}
						<tr><td colspan="7" class="px-3 py-3 text-sm text-slate-500">Belum ada nilai pada semester ini.</td></tr>
					{/each}
				</tbody>
			</table>
		</div>
	{:else if tab === "transkrip"}
		<div class="mb-2 flex justify-end"><Button size="sm" icon="printer" onclick={() => window.print()}>Cetak transkrip</Button></div>
		<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
			<table class="w-full min-w-[620px] text-sm">
				<thead class="bg-slate-50 text-left text-xs text-slate-600"><tr><th class="px-3 py-2">Smt</th><th class="px-2 py-2">Kode</th><th class="px-2 py-2">Mata kuliah</th><th class="px-2 py-2 text-right">SKS</th><th class="px-2 py-2 text-center">Huruf</th><th class="px-2 py-2 text-right">Mutu</th></tr></thead>
				<tbody>{#each finals as x (x.g.id)}<tr class="border-t border-slate-100"><td class="px-3 py-1.5">{x.course?.semester}</td><td class="px-2 py-1.5 font-mono text-xs">{x.course?.code}</td><td class="px-2 py-1.5">{x.course?.name}</td><td class="px-2 py-1.5 text-right">{x.course?.sks}</td><td class="px-2 py-1.5 text-center font-semibold">{x.g.letter}</td><td class="px-2 py-1.5 text-right tabular-nums">{mutu(x)}</td></tr>{/each}</tbody>
				<tfoot class="border-t-2 border-slate-200 bg-slate-50 font-semibold"><tr><td colspan="3" class="px-3 py-2 text-right">Jumlah</td><td class="px-2 py-2 text-right">{totalSks}</td><td class="px-2 py-2 text-center">IPK {ipk.toFixed(2)}</td><td class="px-2 py-2 text-right tabular-nums">{totalMutu.toFixed(2)}</td></tr></tfoot>
			</table>
		</div>
	{:else}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each semesters as s (s.id)}<li class="flex flex-wrap items-center gap-3 px-3 py-2.5 text-sm"><span class="w-24 font-medium">Semester {s.semester_no}</span><span class="min-w-0 flex-1 text-slate-600">{db.get("edu_academic_periods", s.period_id)?.name} · {s.sks_taken ?? 0} SKS · IPS {s.ips ?? "—"} · IPK {s.ipk ?? "—"}</span><StatusBadge value={s.status} /></li>{/each}
		</ul>
	{/if}
{/if}
