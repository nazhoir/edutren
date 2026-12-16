<script lang="ts">
	// Rekap hafalan per santri: juz lulus ujian, juz berjalan, setoran 30 hari, nilai rata-rata, target
	// halaqah, ujian berikutnya. Data dari setoran (edu_tahfidz_logs) dan ujian tahfidz.
	import { dateId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let halaqahId = $state("");
	const halaqahs = $derived(scoped("pst_halaqahs", (h) => h.status === "ACTIVE" && h.kind === "TAHFIDZ"));
	const GRADE: Record<string, number> = { A: 95, B: 82, C: 68, D: 50 };

	interface Recap {
		s: Row;
		halaqah: Row | undefined;
		passed: number[];
		current: number | null;
		recent: number;
		avg: number | null;
		last: Row | undefined;
		next: Row | undefined;
	}

	const query = createQuery((): Recap[] => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		const members = scoped("pst_halaqah_members", (m) => !halaqahId || m.halaqah_id === halaqahId);
		return members
			.map((m) => {
				const s = db.get("mod_students", m.student_id) as Row;
				const logs = db.where("edu_tahfidz_logs", (l) => l.student_id === s?.id).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on)));
				const exams = db.where("pst_tahfidz_exams", (e) => e.student_id === s?.id);
				const recentLogs = logs.filter((l) => String(l.recorded_on) >= "2026-11-11");
				const grades = recentLogs.map((l) => GRADE[String(l.grade)] ?? 70);
				return {
					s,
					halaqah: db.get("pst_halaqahs", m.halaqah_id),
					passed: exams.filter((e) => e.status === "PASSED").map((e) => Number(e.juz)).sort((a, b) => b - a),
					current: logs.find((l) => l.kind === "ZIYADAH")?.juz ? Number(logs.find((l) => l.kind === "ZIYADAH")?.juz) : null,
					recent: recentLogs.length,
					avg: grades.length ? Math.round(grades.reduce((a, b) => a + b, 0) / grades.length) : null,
					last: logs[0],
					next: exams.find((e) => e.status === "SCHEDULED"),
				};
			})
			.filter((r) => !!r.s)
			.sort((a, b) => b.passed.length - a.passed.length || b.recent - a.recent);
	}, { isEmpty: (rows) => rows.length === 0 });
</script>

<PageHeader title={view.label} description="Progres hafalan per santri: juz lulus ujian (syahadah), juz berjalan, keaktifan setoran, dan kualitas bacaan." icon="bar-chart" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button href="/demo/admin/modules/{module.code}/ujian-tahfidz">Ujian tahfidz</Button>{#if demo.can("ACADEMIC_WRITE")}<Button variant="primary" icon="plus" href="/demo/admin/modules/{module.code}/setoran/baru">Catat setoran</Button>{/if}{/snippet}
</PageHeader>

<div class="mb-3"><label class="sr-only" for="th-h">Halaqah</label><select id="th-h" bind:value={halaqahId} class="min-h-11 w-full max-w-full rounded-md border border-slate-300 bg-white px-3 text-sm sm:w-auto"><option value="">Semua halaqah</option>{#each halaqahs as h (h.id)}<option value={h.id}>{h.name} · {db.get("mod_employees", h.mentor_employee_id)?.full_name ?? "—"}</option>{/each}</select></div>

<QueryView {query} skeleton="table" emptyTitle="Belum ada anggota halaqah" emptyDescription="Tambahkan santri ke halaqah untuk mulai mencatat setoran.">
	{#snippet children(rows)}
		<div class="mb-3 grid gap-3 sm:grid-cols-3">
			<StatCard label="Santri dipantau" value={String(rows.length)} icon="users" />
			<StatCard label="Setoran 30 hari" value={String(rows.reduce((n, r) => n + r.recent, 0))} icon="book-open" />
			<StatCard label="Tidak setor 30 hari" value={String(rows.filter((r) => r.recent === 0).length)} icon="alert" tone={rows.some((r) => r.recent === 0) ? "warning" : "success"} />
		</div>
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each rows as r (r.s.id)}
				{@const target = Number(r.halaqah?.target_juz ?? 3)}
				<li class="grid gap-2 px-3 py-3 sm:grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_minmax(0,1fr)] sm:items-center sm:px-4">
					<div class="min-w-0"><a href="/demo/admin/modules/students/siswa/{r.s.id}" class="block truncate text-sm font-medium hover:text-teal-800">{r.s.full_name}</a><span class="block truncate text-xs text-slate-500">{r.halaqah?.name ?? "—"} · {r.s.grade}</span></div>
					<div class="min-w-0"><p class="text-xs text-slate-600">Juz lulus: <b>{r.passed.length ? r.passed.join(", ") : "—"}</b>{r.current ? ` · sedang juz ${r.current}` : ""}</p><Progress value={r.passed.length} max={Math.max(1, target)} label="Target {target} juz" tone={r.passed.length >= target ? "success" : "accent"} /></div>
					<div class="min-w-0 text-xs text-slate-600"><p>{r.recent} setoran/30 hari · mutu {r.avg ?? "—"}</p><p class="truncate">{r.last ? `Terakhir ${dateId(r.last.recorded_on)}: ${String(r.last.surah)} ${String(r.last.ayah_from)}–${String(r.last.ayah_to)} (${enumLabel(r.last.kind)})` : "Belum ada setoran"}</p>{#if r.next}<p class="text-teal-800">Ujian juz {r.next.juz} {dateId(r.next.exam_on)}</p>{/if}</div>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
