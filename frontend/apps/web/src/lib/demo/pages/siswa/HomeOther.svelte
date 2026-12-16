<script lang="ts">
	// Beranda portal untuk santri, mahasiswa, dan peserta kursus (siswa sekolah memakai Home.svelte).
	import { DEMO_TODAY, dateId, dayDateId, isoDate, minutesToClock, rupiah } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { me, myGroupId, myWallet } from "./ctx";

	const id = $derived(db.persona.studentId);
	const category = $derived(demo.institution);
	const today = isoDate(DEMO_TODAY);
	const unpaid = $derived(db.where("mod_invoices", (i) => i.student_id === id && (i.status === "UNPAID" || i.status === "PARTIAL")));
	const due = $derived(unpaid.reduce((n, i) => n + Number(i.total_minor) - Number(i.paid_minor ?? 0), 0));
	// santri
	const lastLog = $derived(db.where("edu_tahfidz_logs", (l) => l.student_id === id).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on)))[0]);
	const nextExam = $derived(db.first("pst_tahfidz_exams", (e) => e.student_id === id && e.status === "SCHEDULED"));
	const prayers = $derived(db.where("pst_prayer_attendance", (a) => a.student_id === id && a.attendance_date === today));
	const visit = $derived(db.where("pst_visits", (v) => v.student_id === id && v.status === "BOOKED").sort((a, b) => String(a.visit_on).localeCompare(String(b.visit_on)))[0]);
	const permit = $derived(db.first("edu_leave_permits", (p) => p.student_id === id && (p.status === "REQUESTED" || p.status === "APPROVED")));
	// mahasiswa
	const krs = $derived(db.first("pt_krs_entries", (k) => k.student_id === id && k.period_id === db.persona.activePeriodId));
	const sem = $derived(db.where("pt_student_semesters", (s) => s.student_id === id).sort((a, b) => Number(b.semester_no) - Number(a.semester_no)));
	const ipk = $derived(sem.find((s) => s.ipk !== null)?.ipk ?? "—");
	const classesToday = $derived(db.where("edu_schedules", (s) => s.study_group_id === myGroupId() && Number(s.day_of_week) === 5).sort((a, b) => Number(a.starts_minute) - Number(b.starts_minute)));
	// peserta kursus
	const enrollment = $derived(db.first("crs_enrollments", (e) => e.student_id === id && (e.status === "ACTIVE" || e.status === "REGISTERED")) ?? db.first("crs_enrollments", (e) => e.student_id === id));
	const nextSession = $derived(enrollment ? db.where("crs_sessions", (s) => s.batch_id === enrollment.batch_id && s.status === "PLANNED").sort((a, b) => String(a.held_on).localeCompare(String(b.held_on)))[0] : undefined);
	const competent = $derived(enrollment ? db.count("crs_assessments", (a) => a.enrollment_id === enrollment.id && a.result === "KOMPETEN") : 0);
	const unitsTotal = $derived(enrollment ? db.count("crs_competency_units", (u) => u.program_id === db.get("crs_batches", enrollment.batch_id)?.program_id) : 0);
</script>

<div class="mb-5">
	<p class="text-sm text-slate-500">{dayDateId(DEMO_TODAY)}</p>
	<h1 class="text-xl font-semibold">Assalamu'alaikum, {String(me()?.full_name ?? "").split(" ")[0]}!</h1>
	<p class="text-sm text-slate-600">{demo.unitName} · {me()?.grade} · {me()?.nis}</p>
</div>

{#if unpaid.length}<div class="mb-3"><Banner tone="warning" title="{unpaid.length} tagihan belum lunas">Sisa {rupiah(due)} — dibayar wali/mandiri lewat VA, QRIS, atau dompet.{#snippet actions()}<Button size="sm" href="/demo/student/tagihan">Lihat</Button>{/snippet}</Banner></div>{/if}

{#if category === "PESANTREN"}
	<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<StatCard label="Setoran terakhir" value={lastLog ? `${String(lastLog.surah)} ${String(lastLog.ayah_from)}–${String(lastLog.ayah_to)}` : "—"} icon="book" href="/demo/student/tahfidz" hint={lastLog ? `${dateId(lastLog.recorded_on)} · nilai ${String(lastLog.grade)}` : ""} />
		<StatCard label="Ujian tahfidz" value={nextExam ? `Juz ${String(nextExam.juz)}` : "—"} icon="award" hint={nextExam ? dateId(nextExam.exam_on) : "Belum dijadwalkan"} href="/demo/student/tahfidz" />
		<StatCard label="Sholat hari ini" value="{prayers.filter((p) => p.status === 'BERJAMAAH').length}/5" icon="clipboard-check" href="/demo/student/ibadah" hint="berjamaah" />
		<StatCard label="Uang saku" value={rupiah(myWallet()?.balance_minor)} icon="wallet" href="/demo/student/dompet" hint="sisa batas {rupiah(Number(myWallet()?.daily_limit_minor ?? 0) - Number(myWallet()?.spent_today_minor ?? 0))}" />
	</div>
	<div class="mt-4 grid gap-4 lg:grid-cols-2">
		<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Jadwal ngaji</h2><p class="mt-1 text-sm text-slate-600">Hari ini Jumat — libur diniyah. Halaqah tahfidz ba'da Subuh tetap berjalan.</p><Button size="sm" href="/demo/student/jadwal">Jadwal pekan ini</Button></section>
		<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Asrama</h2><ul class="mt-2 space-y-1 text-sm"><li>{permit ? `${enumLabel(permit.kind ?? "KELUAR")} · ${enumLabel(permit.status).toLowerCase()}` : "Tidak ada izin aktif"}</li><li>{visit ? `Sambang wali ${dateId(visit.visit_on)} (${enumLabel(visit.slot).toLowerCase()})` : "Belum ada jadwal sambang"}</li></ul><Button size="sm" href="/demo/student/asrama">Asrama & izin</Button></section>
	</div>
{:else if category === "HIGHER_ED"}
	<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<StatCard label="Status KRS" value={krs ? enumLabel(krs.status) : "Belum diisi"} icon="clipboard-check" href="/demo/student/krs" hint={krs ? `${String(krs.total_sks)} SKS` : "Isi sebelum batas"} />
		<StatCard label="IPK" value={String(ipk)} icon="award" href="/demo/student/khs" hint="{sem.length} semester" />
		<StatCard label="Status semester" value={enumLabel(sem[0]?.status ?? "AKTIF")} icon="activity" />
		<StatCard label="UKT" value={due ? rupiah(due) : "Lunas"} icon="receipt" href="/demo/student/tagihan" tone={due ? "warning" : "success"} />
	</div>
	<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Kuliah hari ini</h2><ol class="mt-2 divide-y divide-slate-100">{#each classesToday as s (s.id)}<li class="flex items-center gap-3 py-2 text-sm"><span class="w-24 tabular-nums text-slate-600">{minutesToClock(s.starts_minute)}–{minutesToClock(s.ends_minute)}</span><span class="flex-1 font-medium">{s.subject}</span><span class="text-xs text-slate-500">{s.room}</span></li>{:else}<li class="py-2 text-sm text-slate-500">Tidak ada kuliah hari ini.</li>{/each}</ol></section>
	{#if krs?.status === "SUBMITTED"}<div class="mt-3"><Banner tone="info">KRS menunggu persetujuan dosen PA.</Banner></div>{/if}
{:else}
	<div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
		<StatCard label="Program" value={String(db.get("crs_programs", db.get("crs_batches", enrollment?.batch_id)?.program_id)?.name ?? "—")} icon="award" hint={String(db.get("crs_batches", enrollment?.batch_id)?.name ?? "")} />
		<StatCard label="Sesi berikutnya" value={nextSession ? dateId(nextSession.held_on) : "—"} icon="calendar" hint={nextSession ? String(nextSession.topic) : "Tidak ada"} href="/demo/student/jadwal" />
		<StatCard label="Unit kompeten" value="{competent}/{unitsTotal}" icon="check-circle" href="/demo/student/kompetensi" />
		<StatCard label="Status" value={enumLabel(enrollment?.status ?? "REGISTERED")} icon="activity" />
	</div>
	{#if enrollment}<div class="mt-3"><StatusBadge value={enrollment.payment_status} label="Pembayaran: {enumLabel(enrollment.payment_status)}" /></div>{/if}
{/if}
