<script lang="ts">
	// Riwayat presensi milik sendiri / anak (dipakai ulang portal wali).
	import { dateId, timeId } from "../../core/format";
	import { DAY_NAMES } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Banner from "../../ui/Banner.svelte";
	import { unitCategory } from "../../data/units";
	import { enumLabel } from "../../core/labels";

	interface Props {
		studentId?: string;
		home?: string;
		title?: string;
	}

	const { studentId = db.persona.studentId, home = "/demo/student", title = "Presensi saya" }: Props = $props();
	const student = $derived(db.get("mod_students", studentId));
	const category = $derived(unitCategory(String(student?.scope_id ?? "")));
	const query = createQuery(() => db.where("mod_attendance", (a) => a.person_id === studentId).sort((a, b) => String(b.attendance_date).localeCompare(String(a.attendance_date))), { isEmpty: (rows) => rows.length === 0 && category === "FORMAL" });
	const lectures = $derived(db.where("pt_grades", (g) => g.student_id === studentId && g.status === "DRAFT").map((g) => ({ g, course: db.get("pt_courses", db.get("pt_class_offerings", g.offering_id)?.course_id), held: 12, present: Math.min(12, Math.round((Number(g.participation_score ?? 80) / 100) * 12)) })));
	const sessions = $derived(db.where("crs_session_attendance", (a) => db.get("crs_enrollments", a.enrollment_id)?.student_id === studentId).map((a) => ({ a, s: db.get("crs_sessions", a.session_id) })).sort((x, y) => String(y.s?.held_on).localeCompare(String(x.s?.held_on))));
	const count = (rows: Row[], s: string) => rows.filter((r) => r.status === s).length;
</script>

<PageHeader {title} description="Tercatat dari kartu/QR di gerbang dan presensi kelas oleh guru." icon="clock" crumbs={[{ label: "Beranda", href: home }, { label: "Presensi" }]} />

{#if category === "PESANTREN"}
	<Banner tone="info" title="Presensi santri">Kehadiran sekolah formal tercatat di lembaga sekolah; di pondok dipantau lewat absensi ibadah dan diniyah.{#snippet actions()}<a class="text-sm font-medium text-teal-800 underline" href="{home}/ibadah">Lihat absensi ibadah</a>{/snippet}</Banner>
{:else if category === "HIGHER_ED"}
	<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
		{#each lectures as l (l.g.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm"><span class="min-w-0 flex-1"><span class="font-medium">{l.course?.name}</span><span class="block text-xs text-slate-500">{l.present}/{l.held} pertemuan · minimal 75% untuk ikut UAS</span></span><StatusBadge value={l.present / l.held >= 0.75 ? "ACTIVE" : "WARNING"} label="{Math.round((l.present / l.held) * 100)}%" /></li>{:else}<li class="px-4 py-3 text-sm text-slate-500">Belum ada pertemuan.</li>{/each}
	</ul>
{:else if category === "NON_FORMAL"}
	<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
		{#each sessions as x (x.a.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm"><span class="w-28">{x.s ? dateId(x.s.held_on) : "—"}</span><span class="min-w-0 flex-1">Sesi {x.s?.session_no} · {x.s?.topic}</span><StatusBadge value={x.a.status} label={enumLabel(x.a.status)} /></li>{:else}<li class="px-4 py-3 text-sm text-slate-500">Belum ada sesi berjalan.</li>{/each}
	</ul>
{:else}
<QueryView {query} skeleton="list" emptyTitle="Belum ada catatan presensi" emptyDescription="Catatan muncul setelah hari sekolah pertama.">
	{#snippet children(rows)}
		{@const present = count(rows, "PRESENT") + count(rows, "LATE")}
		<div class="mb-4 grid grid-cols-2 gap-3 sm:grid-cols-5">
			<StatCard label="Kehadiran" value="{rows.length ? Math.round((present / rows.length) * 100) : 0}%" tone="success" />
			<StatCard label="Terlambat" value={String(count(rows, "LATE"))} tone="warning" />
			<StatCard label="Izin" value={String(count(rows, "PERMIT"))} tone="info" />
			<StatCard label="Sakit" value={String(count(rows, "SICK"))} tone="info" />
			<StatCard label="Alpa" value={String(count(rows, "ABSENT"))} tone="danger" />
		</div>
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each rows as a (a.id)}
				{@const d = new Date(`${a.attendance_date}T00:00:00Z`)}
				<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm">
					<span class="w-40">{DAY_NAMES[d.getUTCDay()]}, {dateId(a.attendance_date)}</span>
					<span class="flex-1 text-slate-600">{a.status === "PRESENT" || a.status === "LATE" ? `Masuk ${timeId(a.check_in)}${a.check_out ? ` · pulang ${timeId(a.check_out)}` : ""} · ${a.method}` : (a.note ?? "—")}</span>
					<StatusBadge value={a.status} />
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
{/if}
