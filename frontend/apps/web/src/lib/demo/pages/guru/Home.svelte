<script lang="ts">
	// Beranda guru menurut penugasan aktif: sekolah (jadwal, presensi, nilai, LMS), pondok (ngaji, halaqah tahfidz,
	// progres kitab, ujian juz), perguruan tinggi (kelas kuliah, perwalian KRS, nilai), kursus (angkatan, sesi, unit).
	import { DEMO_TODAY, dateId, dayDateId, isoDate, minutesToClock, relative } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { FOUNDATION } from "../../data/units";
	import { demo } from "../../state/demo.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import { homeroom, myCourses, myGroups, mySchedules, subject, teacher, TODAY_DOW } from "./ctx";

	const today = isoDate(DEMO_TODAY);
	const unit = $derived(demo.activeUnitFor("guru"));
	const category = $derived(demo.institution);
	const me = $derived(db.persona.teacherEmployeeId);
	const role = $derived(category === "FORMAL" && homeroom() ? `wali kelas ${String(homeroom()?.name)}` : String(teacher()?.position ?? demo.terms.teacher));

	const query = createQuery(() => {
		const schedule = mySchedules().filter((s) => Number(s.day_of_week) === TODAY_DOW).sort((a, b) => Number(a.starts_minute) - Number(b.starts_minute));
		const recorded = new Set(db.where("mod_attendance", (a) => a.attendance_date === today && !!a.schedule_id).map((a) => String(a.schedule_id)));
		if (category === "PESANTREN") {
			const halaqahs = db.where("pst_halaqahs", (h) => h.mentor_employee_id === me);
			const ids = new Set(halaqahs.map((h) => h.id));
			const members = db.where("pst_halaqah_members", (m) => ids.has(String(m.halaqah_id)));
			const deposited = new Set(db.where("edu_tahfidz_logs", (l) => ids.has(String(l.halaqah_id)) && l.recorded_on === today).map((l) => String(l.student_id)));
			return {
				kind: "PESANTREN" as const,
				schedule,
				recorded,
				halaqahs,
				members: members.length,
				deposited: members.filter((m) => deposited.has(String(m.student_id))).length,
				exams: db.where("pst_tahfidz_exams", (e) => e.examiner_employee_id === me && e.status === "SCHEDULED").sort((a, b) => String(a.exam_on).localeCompare(String(b.exam_on))),
				kitab: db.where("pst_kitab_progress", (p) => p.teacher_employee_id === me).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on))).slice(0, 4),
			};
		}
		if (category === "HIGHER_ED") {
			const offerings = db.where("pt_class_offerings", (o) => o.lecturer_employee_id === me && o.period_id === db.persona.activePeriodId);
			const offeringIds = new Set(offerings.map((o) => o.id));
			const advisees = db.where("mod_students", (s) => s.advisor_employee_id === me && s.status === "ACTIVE");
			const adviseeIds = new Set(advisees.map((s) => s.id));
			return {
				kind: "HIGHER_ED" as const,
				schedule,
				recorded,
				offerings,
				lectures: offerings.filter((o) => Number(o.day_of_week) === TODAY_DOW).sort((a, b) => Number(a.starts_minute) - Number(b.starts_minute)),
				advisees: advisees.length,
				krsPending: db.count("pt_krs_entries", (k) => k.status === "SUBMITTED" && adviseeIds.has(String(k.student_id))),
				draftGrades: db.count("pt_grades", (g) => g.status === "DRAFT" && offeringIds.has(String(g.offering_id))),
			};
		}
		if (category === "NON_FORMAL") {
			const batches = db.where("crs_batches", (b) => b.instructor_employee_id === me && b.status !== "CANCELLED");
			const batchIds = new Set(batches.map((b) => b.id));
			const sessions = db.where("crs_sessions", (s) => batchIds.has(String(s.batch_id)) && s.status === "PLANNED").sort((a, b) => String(a.held_on).localeCompare(String(b.held_on)));
			const enrollments = db.where("crs_enrollments", (e) => batchIds.has(String(e.batch_id)) && e.status === "ACTIVE");
			let pendingUnits = 0;
			for (const e of enrollments) {
				const program = db.get("crs_batches", e.batch_id)?.program_id;
				const units = db.where("crs_competency_units", (u) => u.program_id === program);
				pendingUnits += units.filter((u) => !db.first("crs_assessments", (a) => a.enrollment_id === e.id && a.unit_id === u.id)).length;
			}
			return { kind: "NON_FORMAL" as const, schedule, recorded, batches, participants: enrollments.length, sessions, todaySessions: sessions.filter((s) => s.held_on === today), pendingUnits };
		}
		const courseIds = new Set(myCourses().map((c) => c.id));
		const assignmentIds = new Set(db.where("lms_assignments", (a) => courseIds.has(String(a.course_id))).map((a) => a.id));
		const groupIds = new Set(myGroups().map((g) => g.id));
		return {
			kind: "FORMAL" as const,
			schedule,
			recorded,
			toGrade: db.count("lms_submissions", (s) => assignmentIds.has(String(s.assignment_id)) && (s.status === "SUBMITTED" || s.status === "LATE")),
			draftScores: db.count("grd_scores", (s) => {
				if (s.status !== "DRAFT") return false;
				const c = db.get("grd_components", s.component_id);
				return c?.subject === subject() && groupIds.has(String(c.study_group_id));
			}),
			students: myGroups().reduce((n, g) => n + db.count("mod_students", (s) => s.study_group_id === g.id && s.status === "ACTIVE"), 0),
		};
	});
	const announcements = $derived(db.where("core_announcements", (a) => (a.audience === "GURU" || a.audience === "SEMUA") && (a.scope_id === unit || a.scope_id === FOUNDATION.id || !a.scope_id)).slice(0, 4));
	const myLeave = $derived(db.where("mod_leave_requests", (r) => r.employee_id === me).slice(0, 3));
</script>

<PageHeader title="Selamat pagi, {String(teacher()?.full_name ?? '').split(',')[0]}" description="{dayDateId(DEMO_TODAY)} · {demo.unitName} · {role}" />

<QueryView {query} skeleton="stats">
	{#snippet children(d)}
		<div class="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
			{#if d.kind === "PESANTREN"}
				<StatCard label="Jam ngaji hari ini" value={String(d.schedule.length)} icon="calendar" tone="accent" href="/demo/teacher/jadwal" hint={d.schedule.length ? "" : "Jumat libur diniyah"} />
				<StatCard label="Santri halaqah" value={String(d.members)} icon="users" href="/demo/teacher/halaqah" hint="{d.halaqahs.length} halaqah dibina" />
				<StatCard label="Setoran hari ini" value="{d.deposited}/{d.members}" icon="book" tone={d.members && d.deposited < d.members ? "warning" : "success"} href="/demo/teacher/halaqah" />
				<StatCard label="Ujian juz (penguji)" value={String(d.exams.length)} icon="award" href="/demo/teacher/halaqah" hint={d.exams[0] ? `terdekat ${dateId(d.exams[0].exam_on)}` : "Tidak ada jadwal"} />
			{:else if d.kind === "HIGHER_ED"}
				<StatCard label="Kelas kuliah semester ini" value={String(d.offerings.length)} icon="calendar" tone="accent" href="/demo/teacher/kelas" />
				<StatCard label="Mahasiswa bimbingan PA" value={String(d.advisees)} icon="users" href="/demo/teacher/perwalian" />
				<StatCard label="KRS menunggu persetujuan" value={String(d.krsPending)} icon="clipboard-check" tone={d.krsPending ? "warning" : "success"} href="/demo/teacher/perwalian" />
				<StatCard label="Nilai belum final" value={String(d.draftGrades)} icon="table" tone={d.draftGrades ? "warning" : "success"} href="/demo/teacher/nilai" />
			{:else if d.kind === "NON_FORMAL"}
				<StatCard label="Angkatan diampu" value={String(d.batches.length)} icon="users" tone="accent" href="/demo/teacher/kelas" />
				<StatCard label="Peserta aktif" value={String(d.participants)} icon="graduation" href="/demo/teacher/kelas" />
				<StatCard label="Sesi hari ini" value={String(d.todaySessions.length)} icon="calendar" href="/demo/teacher/jadwal" hint={d.sessions[0] ? `berikutnya ${dateId(d.sessions[0].held_on)}` : "Tidak ada sesi terjadwal"} />
				<StatCard label="Unit belum dinilai" value={String(d.pendingUnits)} icon="table" tone={d.pendingUnits ? "warning" : "success"} href="/demo/teacher/nilai" />
			{:else}
				<StatCard label="Jam mengajar hari ini" value={String(d.schedule.length)} icon="calendar" tone="accent" href="/demo/teacher/jadwal" />
				<StatCard label="Tugas menunggu dinilai" value={String(d.toGrade)} icon="clipboard" tone={d.toGrade ? "warning" : "success"} href="/demo/teacher/lms" />
				<StatCard label="Nilai {subject()} masih draf" value={String(d.draftScores)} icon="table" tone={d.draftScores ? "warning" : "success"} href="/demo/teacher/nilai" />
				<StatCard label="{demo.terms.student} diajar" value={String(d.students)} icon="users" href="/demo/teacher/kelas" />
			{/if}
		</div>
		<div class="mt-5 grid gap-4 lg:grid-cols-[1fr_22rem]">
			<div class="min-w-0 space-y-4">
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">{d.kind === "HIGHER_ED" ? "Kuliah hari ini" : d.kind === "NON_FORMAL" ? "Sesi berikutnya" : "Jadwal hari ini"}</h2>
					{#if d.kind === "HIGHER_ED"}
						<ol class="mt-3 space-y-2">{#each d.lectures as o (o.id)}<li class="flex flex-wrap items-center gap-3 rounded-md border border-slate-200 p-3"><span class="w-24 text-sm font-semibold tabular-nums text-slate-700">{minutesToClock(o.starts_minute)}–{minutesToClock(o.ends_minute)}</span><span class="min-w-0 flex-1"><span class="block font-medium">{db.get("pt_courses", o.course_id)?.name} {o.class_name}</span><span class="text-xs text-slate-500">{o.room}</span></span><Button size="sm" variant="primary" href="/demo/teacher/presensi">Presensi & BAP</Button></li>{:else}<li class="text-sm text-slate-600">Tidak ada kuliah hari ini.</li>{/each}</ol>
					{:else if d.kind === "NON_FORMAL"}
						<ol class="mt-3 space-y-2">{#each d.sessions.slice(0, 4) as s (s.id)}<li class="flex flex-wrap items-center gap-3 rounded-md border border-slate-200 p-3"><span class="w-24 text-sm font-semibold text-slate-700">{dateId(s.held_on)}</span><span class="min-w-0 flex-1"><span class="block font-medium">Sesi {s.session_no} · {s.topic}</span><span class="text-xs text-slate-500">{refLabel("crs_batches", s.batch_id)}</span></span>{#if s.held_on === today}<Button size="sm" variant="primary" href="/demo/teacher/presensi">Presensi & jurnal</Button>{/if}</li>{:else}<li class="text-sm text-slate-600">Tidak ada sesi terjadwal.</li>{/each}</ol>
					{:else if d.schedule.length}
						<ol class="mt-3 space-y-2">
							{#each d.schedule as s (s.id)}
								{@const done = d.recorded.has(s.id)}
								<li class="flex flex-wrap items-center gap-3 rounded-md border border-slate-200 p-3">
									<span class="w-24 text-sm font-semibold tabular-nums text-slate-700">{minutesToClock(s.starts_minute)}–{minutesToClock(s.ends_minute)}</span>
									<span class="min-w-0 flex-1"><span class="block font-medium">{s.subject} · {refLabel("edu_study_groups", s.study_group_id)}</span><span class="text-xs text-slate-500">{s.room}</span></span>
									{#if done}<span class="inline-flex items-center gap-1 text-xs text-emerald-700"><Icon name="check" size={14} />Presensi tercatat</span>{:else}<Button size="sm" variant="primary" href="/demo/teacher/presensi?jadwal={s.id}">Ambil presensi</Button>{/if}
								</li>
							{/each}
						</ol>
					{:else}
						<p class="mt-3 text-sm text-slate-600">{d.kind === "PESANTREN" ? "Hari ini Jumat — libur diniyah. Halaqah tahfidz ba'da Subuh tetap berjalan." : "Tidak ada jadwal mengajar hari ini."}</p>
					{/if}
				</section>
				{#if d.kind === "PESANTREN"}
					<section class="rounded-lg border border-slate-200 bg-white p-4">
						<div class="flex items-center justify-between gap-2"><h2 class="text-sm font-semibold">Progres kitab terakhir</h2><a href="/demo/teacher/kitab" class="text-sm text-teal-800 hover:underline">Catat progres</a></div>
						<ul class="mt-2 divide-y divide-slate-100 text-sm">{#each d.kitab as p (p.id)}<li class="flex flex-wrap gap-2 py-2"><span class="w-24 text-slate-500">{dateId(p.recorded_on)}</span><span class="min-w-0 flex-1"><span class="font-medium">{refLabel("pst_kitabs", p.kitab_id)}</span><span class="block text-xs text-slate-500">{p.chapter}{p.page_from ? ` · hlm. ${String(p.page_from)}–${String(p.page_to)}` : ""}</span></span></li>{:else}<li class="py-2 text-slate-500">Belum ada catatan progres kitab.</li>{/each}</ul>
					</section>
				{/if}
			</div>
			<aside class="space-y-4">
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Pengumuman {demo.unitName}</h2>
					<ul class="mt-2 space-y-2">{#each announcements as a (a.id)}<li class="rounded-md bg-slate-50 p-2.5 text-sm">{#if a.pinned}<Icon name="flag" size={13} class="mr-1 inline text-teal-700" />{/if}<span class="font-medium">{a.title}</span><span class="block text-xs text-slate-600">{a.body}</span><span class="text-[11px] text-slate-500">{relative(a.published_at)}</span></li>{:else}<li class="text-sm text-slate-500">Belum ada pengumuman.</li>{/each}</ul>
				</section>
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Pengajuan saya</h2>
					<ul class="mt-2 divide-y divide-slate-100 text-sm">{#each myLeave as r (r.id)}<li class="flex justify-between gap-2 py-2"><span>{r.leave_type}</span><span class="text-xs">{r.status === "PENDING" ? "Menunggu" : r.status === "APPROVED" ? "Disetujui" : "Ditolak"}</span></li>{:else}<li class="py-2 text-slate-500">Belum ada pengajuan.</li>{/each}</ul>
					<a href="/demo/teacher/cuti" class="mt-2 inline-block text-sm text-teal-800 hover:underline">Semua pengajuan</a>
				</section>
			</aside>
		</div>
		{#if d.kind === "FORMAL" && d.draftScores}<div class="mt-4"><Banner tone="warning" title="Batas pengumpulan nilai 15 Desember">Masih ada {d.draftScores} nilai berstatus draf. Lengkapi lalu kunci di Buku nilai.</Banner></div>{/if}
		{#if d.kind === "HIGHER_ED" && d.krsPending}<div class="mt-4"><Banner tone="info" title="Perwalian KRS">{d.krsPending} KRS mahasiswa bimbingan menunggu persetujuan sebelum batas perubahan KRS.{#snippet actions()}<Button size="sm" href="/demo/teacher/perwalian">Buka perwalian</Button>{/snippet}</Banner></div>{/if}
	{/snippet}
</QueryView>
