<script lang="ts">
	import { DEMO_TODAY, dateTimeId, dayDateId, minutesToClock, relative, rupiah, timeId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { FOUNDATION } from "../../data/units";
	import { demo } from "../../state/demo.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { me, myGroupId, mySessions, myWallet } from "./ctx";

	const query = createQuery(() => {
		const today = db.where("edu_schedules", (s) => s.study_group_id === myGroupId() && Number(s.day_of_week) === 5).sort((a, b) => Number(a.starts_minute) - Number(b.starts_minute));
		const tasks = db.where("lms_submissions", (s) => s.student_id === db.persona.studentId && s.status === "ASSIGNED").map((s) => ({ s, a: db.get("lms_assignments", s.assignment_id) })).filter((x) => x.a).sort((x, y) => String(x.a?.due_at).localeCompare(String(y.a?.due_at)));
		const openExams = mySessions().filter((s) => s.status === "OPEN" && !db.first("cbt_student_attempts", (a) => a.session_id === s.id && a.student_id === db.persona.studentId && a.status !== "IN_PROGRESS"));
		const attendance = db.first("mod_attendance", (a) => a.person_id === db.persona.studentId && a.attendance_date === "2026-12-11");
		const unpaid = db.where("mod_invoices", (i) => i.student_id === db.persona.studentId && (i.status === "UNPAID" || i.status === "PARTIAL"));
		const election = db.first("saf_evote_elections", (e) => e.status === "OPEN");
		const voted = election ? db.first("saf_evote_voter_roll", (v) => v.election_id === election.id && v.student_id === db.persona.studentId)?.has_voted : true;
		return { today, tasks, openExams, attendance, unpaid, election, voted };
	});
</script>

<div class="mb-5">
	<p class="text-sm text-slate-500">{dayDateId(DEMO_TODAY)}</p>
	<h1 class="text-xl font-semibold">Hai, {String(me()?.full_name ?? "").split(" ")[0]}! 👋</h1>
</div>

<QueryView {query} skeleton="cards">
	{#snippet children(d)}
		<div class="space-y-3">
			{#each d.openExams as s (s.id)}
				<Banner tone="warning" title="Ujian dibuka sekarang" icon="clipboard">{refLabel("cbt_exams", s.exam_id)} · {s.room}{#snippet actions()}<Button size="sm" variant="primary" href="/demo/student/ujian/{s.id}">Masuk ruang ujian</Button>{/snippet}</Banner>
			{/each}
			{#if d.election && !d.voted}<Banner tone="info" title={String(d.election.title)} icon="vote">Pemungutan suara dibuka sampai pukul {timeId(d.election.ends_at)}.{#snippet actions()}<Button size="sm" href="/demo/student/evote/{d.election?.id}">Gunakan hak pilih</Button>{/snippet}</Banner>{/if}
		</div>
		<div class="mt-4 grid gap-3 sm:grid-cols-3">
			<a href="/demo/student/presensi" class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-xs text-slate-500">Presensi hari ini</p>{#if d.attendance}<p class="mt-1 flex items-center gap-2 text-lg font-semibold"><StatusBadge value={d.attendance.status} size="md" /><span class="text-sm font-normal text-slate-600">{timeId(d.attendance.check_in)}</span></p>{:else}<p class="mt-1 text-sm text-slate-600">Belum tercatat</p>{/if}</a>
			<a href="/demo/student/dompet" class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-xs text-slate-500">Saldo dompet</p><p class="mt-1 text-lg font-semibold">{rupiah(myWallet()?.balance_minor)}</p><p class="text-xs text-slate-500">Sisa batas hari ini {rupiah(Number(myWallet()?.daily_limit_minor ?? 0) - Number(myWallet()?.spent_today_minor ?? 0))}</p></a>
			<a href="/demo/student/tagihan" class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-xs text-slate-500">Tagihan belum lunas</p><p class="mt-1 text-lg font-semibold">{d.unpaid.length}</p><p class="text-xs text-slate-500">dibayar oleh wali</p></a>
		</div>
		<div class="mt-4 grid gap-4 lg:grid-cols-2">
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Jadwal hari ini</h2>
				<ol class="mt-2 divide-y divide-slate-100">{#each d.today as s (s.id)}<li class="flex items-center gap-3 py-2 text-sm"><span class="w-24 tabular-nums text-slate-600">{minutesToClock(s.starts_minute)}–{minutesToClock(s.ends_minute)}</span><span class="flex-1 font-medium">{s.subject}</span><span class="text-xs text-slate-500">{String(refLabel("mod_employees", s.employee_id)).split(",")[0]}</span></li>{:else}<li class="py-3 text-sm text-slate-500">Tidak ada pelajaran hari ini.</li>{/each}</ol>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Tugas yang belum dikumpulkan</h2>
				<ul class="mt-2 divide-y divide-slate-100">{#each d.tasks.slice(0, 5) as { s, a } (s.id)}{@const overdue = String(a?.due_at) < DEMO_TODAY.toISOString()}<li class="flex items-center gap-3 py-2 text-sm"><Icon name="clipboard" size={16} class="text-slate-400" /><a href="/demo/student/kelas/{a?.course_id}" class="min-w-0 flex-1 truncate hover:text-teal-800">{a?.title}</a><span class="text-xs {overdue ? 'font-medium text-rose-700' : 'text-slate-500'}">{overdue ? "Terlambat" : relative(a?.due_at)}</span></li>{:else}<li class="py-3 text-sm text-emerald-700">Semua tugas sudah dikumpulkan. 🎉</li>{/each}</ul>
			</section>
		</div>
		<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="text-sm font-semibold">Pengumuman</h2>
			<ul class="mt-2 space-y-2">{#each db.where("core_announcements", (a) => (a.audience === "SISWA" || a.audience === "SEMUA") && (a.scope_id === demo.activeUnitFor("siswa") || a.scope_id === FOUNDATION.id || !a.scope_id)) as a (a.id)}<li class="rounded-md bg-slate-50 p-3 text-sm"><p class="font-medium">{a.title}</p><p class="text-slate-600">{a.body}</p><p class="text-xs text-slate-500">{dateTimeId(a.published_at)}</p></li>{/each}</ul>
		</section>
		<p class="mt-4 text-xs text-slate-500">Istilah mengikuti jenis lembaga: {demo.terms.student} · {demo.terms.group}.</p>
	{/snippet}
</QueryView>
