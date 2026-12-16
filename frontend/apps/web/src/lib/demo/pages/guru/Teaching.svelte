<script lang="ts">
	// Halaman mengajar untuk dosen (kelas kuliah, jadwal, presensi & BAP) dan instruktur LKP (angkatan,
	// sesi, presensi & jurnal). Dipilih lewat `kind`.
	import { dateId, minutesToClock } from "../../core/format";
	import { DAY_NAMES, enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { actionsFor, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	interface Props {
		kind: "classes" | "schedule" | "attendance";
	}

	const { kind }: Props = $props();
	const me = $derived(db.persona.teacherEmployeeId);
	const pt = $derived(demo.institution === "HIGHER_ED");
	const STATUSES = ["HADIR", "IZIN", "SAKIT", "ALPA"];
	let sessionId = $state("");
	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);

	const offerings = createQuery(() => db.where("pt_class_offerings", (o) => o.lecturer_employee_id === me && o.status === "OPEN").sort((a, b) => Number(a.day_of_week) - Number(b.day_of_week) || Number(a.starts_minute) - Number(b.starts_minute)), { isEmpty: (r) => r.length === 0 });
	const batches = createQuery(() => db.where("crs_batches", (b) => b.instructor_employee_id === me && b.status !== "CANCELLED").sort((a, b) => String(a.status).localeCompare(String(b.status))), { isEmpty: (r) => r.length === 0 });
	const sessions = $derived(db.where("crs_sessions", (s) => db.get("crs_batches", s.batch_id)?.instructor_employee_id === me && db.get("crs_batches", s.batch_id)?.status === "RUNNING").sort((a, b) => String(a.held_on).localeCompare(String(b.held_on))));
	const session = $derived(db.get("crs_sessions", sessionId) ?? sessions.find((s) => s.status === "PLANNED") ?? sessions.at(-1));
	const roster = $derived(session ? db.where("crs_enrollments", (e) => e.batch_id === session.batch_id && e.status === "ACTIVE") : []);

	function mark(e: Row, status: string) {
		if (!session) return;
		const existing = db.first("crs_session_attendance", (a) => a.session_id === session.id && a.enrollment_id === e.id);
		if (existing) db.update("crs_session_attendance", existing.id, { status });
		else db.insert("crs_session_attendance", { session_id: session.id, enrollment_id: e.id, status });
	}

	async function allPresent() {
		await perform(() => {
			for (const e of roster) if (!db.first("crs_session_attendance", (a) => a.session_id === session?.id && a.enrollment_id === e.id)) mark(e, "HADIR");
		}, { success: "Semua peserta yang belum diisi ditandai hadir." });
	}

	function finishSession() {
		if (!session) return;
		target = [session];
		action = actionsFor("crs_sessions").find((a) => a.key === "done") ?? null;
	}
</script>

{#if pt}
	<PageHeader title={kind === "classes" ? "Kelas kuliah" : kind === "schedule" ? "Jadwal kuliah" : "Presensi & BAP"} description={kind === "attendance" ? "Isi presensi mahasiswa per pertemuan dan berita acara perkuliahan (BAP) — wajib untuk BKD dan PDDIKTI." : "Kelas kuliah semester aktif yang Anda ampu."} icon={kind === "attendance" ? "clipboard-check" : "users"} crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: kind === "classes" ? "Kelas kuliah" : kind === "schedule" ? "Jadwal" : "Presensi & BAP" }]} />
	<QueryView query={offerings} skeleton="cards" emptyTitle="Belum ada kelas kuliah" emptyDescription="Kaprodi belum menugaskan Anda pada kelas semester ini.">
		{#snippet children(rows)}
			<ul class="grid gap-3 md:grid-cols-2">
				{#each rows as o (o.id)}
					{@const c = db.get("pt_courses", o.course_id)}
					{@const grades = db.where("pt_grades", (g) => g.offering_id === o.id)}
					{@const sched = db.first("edu_schedules", (s) => s.employee_id === me && s.subject === c?.name)}
					<li class="rounded-lg border border-slate-200 bg-white p-4">
						<p class="text-base font-semibold">{c?.name} <span class="text-sm font-normal text-slate-500">kelas {o.class_name}</span></p>
						<p class="text-sm text-slate-600">{c?.code} · {c?.sks} SKS · semester {c?.semester} · {db.get("pt_study_programs", c?.study_program_id)?.code}</p>
						<p class="text-sm text-slate-600">{DAY_NAMES[Number(o.day_of_week) % 7]} {minutesToClock(o.starts_minute)}–{minutesToClock(o.ends_minute)} · {o.room}</p>
						<p class="mt-1 text-xs text-slate-500">{grades.length} mahasiswa · {grades.filter((g) => g.status === "FINAL").length} nilai final · {db.count("pt_bap_logs", (b) => b.schedule_id === sched?.id)} BAP</p>
						<div class="mt-3 flex flex-wrap gap-2"><Button size="sm" href="/demo/teacher/nilai">Input nilai</Button>{#if sched}<Button size="sm" href="/demo/teacher/presensi?jadwal={sched.id}">Presensi pertemuan</Button><Button size="sm" variant="ghost" href="/demo/admin/modules/academic/jadwal/{sched.id}?tab=child:pt_bap_logs:schedule_id">BAP</Button>{/if}</div>
					</li>
				{/each}
			</ul>
		{/snippet}
	</QueryView>
{:else if kind === "attendance"}
	<PageHeader title="Presensi & jurnal sesi" description="Tandai kehadiran peserta per sesi lalu catat jurnal instruktur; kehadiran ≥ 80% syarat uji kompetensi." icon="clipboard-check" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Presensi sesi" }]} />
	{#if sessions.length}
		<div class="mb-3 flex flex-wrap items-center gap-2">
			<label class="sr-only" for="ses-pick">Sesi</label>
			<select id="ses-pick" value={session?.id ?? ""} onchange={(e) => (sessionId = (e.currentTarget as HTMLSelectElement).value)} class="min-h-11 min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-3 text-sm">{#each sessions as s (s.id)}<option value={s.id}>{db.get("crs_programs", db.get("crs_batches", s.batch_id)?.program_id)?.code} · sesi {s.session_no} · {dateId(s.held_on)} · {enumLabel(s.status)}</option>{/each}</select>
			{#if session?.status === "PLANNED"}<Button size="sm" onclick={allPresent}>Semua hadir</Button><Button size="sm" variant="primary" onclick={finishSession}>Selesaikan sesi & jurnal</Button>{/if}
		</div>
		{#if session}<p class="mb-2 text-sm text-slate-700">{session.topic}</p>{/if}
		<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
			{#each roster as e (e.id)}
				{@const m = db.first("crs_session_attendance", (a) => a.session_id === session?.id && a.enrollment_id === e.id)}
				<li class="flex flex-wrap items-center gap-2 px-3 py-2.5"><span class="min-w-0 flex-1 truncate text-sm">{db.get("mod_students", e.student_id)?.full_name}</span><div class="flex flex-wrap gap-1" role="radiogroup" aria-label="Kehadiran">{#each STATUSES as st (st)}<button type="button" role="radio" aria-checked={m?.status === st} class="min-h-9 rounded-full px-3 text-xs ring-1 ring-inset {m?.status === st ? 'bg-teal-700 text-white ring-teal-700' : 'bg-white ring-slate-300'}" onclick={() => mark(e, st)}>{enumLabel(st)}</button>{/each}</div></li>
			{/each}
		</ul>
	{:else}
		<p class="rounded-lg border border-dashed border-slate-300 bg-white p-6 text-center text-sm text-slate-600">Tidak ada angkatan berjalan yang Anda latih.</p>
	{/if}
{:else}
	<PageHeader title={kind === "classes" ? "Angkatan saya" : "Jadwal sesi"} description="Angkatan kursus yang Anda latih beserta progres sesi dan kompetensi." icon="users" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: kind === "classes" ? "Angkatan" : "Jadwal sesi" }]} />
	<QueryView query={batches} skeleton="cards" emptyTitle="Belum ada angkatan" emptyDescription="Kepala program belum menugaskan Anda.">
		{#snippet children(rows)}
			{#if kind === "schedule"}
				<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
					{#each sessions.filter((s) => s.status === "PLANNED").slice(0, 12) as s (s.id)}<li class="flex flex-wrap items-center gap-2 px-3 py-2.5 text-sm"><span class="w-28 font-medium">{dateId(s.held_on)}</span><span class="min-w-0 flex-1">{db.get("crs_programs", db.get("crs_batches", s.batch_id)?.program_id)?.name} · sesi {s.session_no}<span class="block text-xs text-slate-500">{s.topic} · {db.get("crs_batches", s.batch_id)?.schedule_note}</span></span><StatusBadge value={s.status} /></li>{:else}<li class="px-3 py-4 text-sm text-slate-500">Tidak ada sesi terjadwal.</li>{/each}
				</ul>
			{:else}
				<ul class="grid gap-3 md:grid-cols-2">
					{#each rows as b (b.id)}
						{@const all = db.where("crs_sessions", (s) => s.batch_id === b.id)}
						{@const done = all.filter((s) => s.status === "DONE").length}
						<li class="rounded-lg border border-slate-200 bg-white p-4"><div class="flex items-start justify-between gap-2"><p class="font-semibold">{db.get("crs_programs", b.program_id)?.name}</p><StatusBadge value={b.status} /></div><p class="text-sm text-slate-600">{b.name} · {b.schedule_note} · {b.room}</p><p class="text-xs text-slate-500">{db.count("crs_enrollments", (e) => e.batch_id === b.id && e.status !== "WITHDRAWN")} peserta</p><div class="mt-2"><Progress value={done} max={Math.max(1, all.length)} label="Sesi {done}/{all.length}" showValue /></div><div class="mt-3 flex flex-wrap gap-2"><Button size="sm" href="/demo/teacher/presensi">Presensi sesi</Button><Button size="sm" href="/demo/teacher/nilai">Penilaian kompetensi</Button></div></li>
					{/each}
				</ul>
			{/if}
		{/snippet}
	</QueryView>
{/if}
<ActionDialog table="crs_sessions" rows={target} {action} onClose={() => (action = null)} />
