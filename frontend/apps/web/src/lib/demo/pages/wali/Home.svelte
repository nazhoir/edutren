<script lang="ts">
	// Beranda wali untuk pendaftaran anak terpilih. Sekolah: presensi, tagihan, nilai, info BK & panggilan.
	// Pondok: tahfidz, ibadah, uang saku, syahriah, sambang, izin pulang, dan pelanggaran yang diberitahukan.
	import { addDays, DEMO_TODAY, dateId, dayDateId, isoDate, relative, rupiah, timeId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { FOUNDATION, unitName } from "../../data/units";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { finalScore, walletOf } from "../siswa/ctx";
	import { wali } from "./ctx.svelte";

	const today = isoDate(DEMO_TODAY);
	const weekAgo = isoDate(addDays(DEMO_TODAY, -6));
	const guardian = $derived(db.get("core_persons", db.persona.guardianPersonId));
	const salutation = $derived(`${guardian?.gender === "P" ? "Ibu" : "Bapak"} ${String(guardian?.full_name ?? "Wali").split(" ")[0]}`);
	const news = $derived(db.where("core_announcements", (a) => (a.audience === "WALI" || a.audience === "SEMUA") && (a.scope_id === wali.unitId || a.scope_id === FOUNDATION.id || !a.scope_id)).sort((a, b) => String(b.published_at).localeCompare(String(a.published_at))).slice(0, 3));

	const query = createQuery(() => {
		const child = wali.current;
		if (!child) return null;
		const id = child.id;
		const invoices = db.where("mod_invoices", (i) => i.student_id === id && (i.status === "UNPAID" || i.status === "PARTIAL"));
		const wallet = walletOf(id);
		if (wali.category === "PESANTREN") {
			const logs = db.where("edu_tahfidz_logs", (l) => l.student_id === id).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on)));
			const exams = db.where("pst_tahfidz_exams", (e) => e.student_id === id);
			const prayers = db.where("pst_prayer_attendance", (a) => a.student_id === id && String(a.attendance_date) >= weekAgo && a.status !== "UDZUR");
			return {
				kind: "PESANTREN" as const,
				child,
				invoices,
				wallet,
				placement: db.first("edu_dorm_placements", (p) => p.student_id === id && p.status === "ACTIVE"),
				halaqah: db.get("pst_halaqahs", db.first("pst_halaqah_members", (m) => m.student_id === id)?.halaqah_id),
				lastLog: logs[0],
				passed: exams.filter((e) => e.status === "PASSED").length,
				nextExam: exams.filter((e) => e.status === "SCHEDULED").sort((a, b) => String(a.exam_on).localeCompare(String(b.exam_on)))[0],
				jamaah: prayers.length ? Math.round((prayers.filter((p) => p.status === "BERJAMAAH").length / prayers.length) * 100) : null,
				todayPrayers: db.where("pst_prayer_attendance", (a) => a.student_id === id && a.attendance_date === today),
				visit: db.where("pst_visits", (v) => v.student_id === id && v.status === "BOOKED" && String(v.visit_on) >= today).sort((a, b) => String(a.visit_on).localeCompare(String(b.visit_on)))[0],
				permits: db.where("edu_leave_permits", (p) => p.student_id === id && (p.status === "REQUESTED" || (p.status === "APPROVED" && String(p.ends_at).slice(0, 10) >= today))),
				violations: db.where("pst_violations", (v) => v.student_id === id && v.guardian_notified === true && v.status !== "CLOSED"),
			};
		}
		const subjects = [...new Set(db.where("grd_components", (c) => c.study_group_id === child.study_group_id).map((c) => String(c.subject)))];
		const grades = subjects.map((s) => ({ s, v: finalScore(id, String(child.study_group_id), s) })).filter((g) => g.v !== null);
		return {
			kind: "SCHOOL" as const,
			child,
			invoices,
			wallet,
			att: db.first("mod_attendance", (a) => a.person_id === id && a.attendance_date === today),
			grades,
			sessions: db.where("bk_sessions", (s) => s.student_id === id && !!s.share_with_guardian),
			summons: db.where("bk_parent_summons", (s) => s.student_id === id),
		};
	});
</script>

<p class="text-sm text-slate-500">{dayDateId(DEMO_TODAY)}</p>
<h1 class="mb-4 text-xl font-semibold">Assalamu'alaikum, {salutation}</h1>

<QueryView {query} skeleton="cards" emptyTitle="Belum ada anak terhubung" emptyDescription="Minta sekolah menautkan NIK Anda sebagai wali.">
	{#snippet children(d)}
		{#if d}
			{@const due = d.invoices.reduce((s, i) => s + Number(i.total_minor) - Number(i.paid_minor ?? 0), 0)}
			{#if d.kind === "PESANTREN"}
				<section class="rounded-xl border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-center justify-between gap-2">
						<div class="min-w-0"><p class="text-lg font-semibold">{d.child.full_name}</p><p class="text-sm text-slate-600">{unitName(wali.unitId)} · {d.child.grade}{d.placement ? ` · ${refLabel("edu_dormitories", d.placement.dormitory_id)} ${String(d.placement.room)}` : " · santri kalong"}</p>{#if d.halaqah}<p class="text-xs text-slate-500">{d.halaqah.name} · muhaffizh {db.get("mod_employees", d.halaqah.mentor_employee_id)?.full_name ?? "—"}</p>{/if}</div>
						<div class="text-right"><p class="text-xs text-slate-500">Sholat hari ini</p><p class="font-semibold tabular-nums">{d.todayPrayers.filter((p) => p.status === "BERJAMAAH").length}/{d.todayPrayers.length || 5} berjamaah</p></div>
					</div>
				</section>
				{#if due}<div class="mt-3"><Banner tone="warning" title="Syahriah {rupiah(due)} belum lunas" icon="receipt">{d.invoices.length} tagihan; jatuh tempo terdekat {dateId(d.invoices.map((i) => String(i.due_on)).sort()[0])}.{#snippet actions()}<Button size="sm" variant="primary" href="/demo/guardian/tagihan">Bayar</Button>{/snippet}</Banner></div>{/if}
				{#each d.violations.slice(0, 1) as v (v.id)}<div class="mt-3"><Banner tone="danger" title="Pelanggaran {enumLabel(v.category).toLowerCase()}: {v.violation}" icon="flag">{dateId(v.occurred_on)} · {v.points} poin{v.sanction ? ` · takzir: ${String(v.sanction)}` : ""}.{#snippet actions()}<Button size="sm" href="/demo/guardian/kesiswaan">Lihat</Button>{/snippet}</Banner></div>{/each}
				{#each d.permits.slice(0, 1) as p (p.id)}<div class="mt-3"><Banner tone={p.status === "APPROVED" ? "success" : "info"} title="{enumLabel(p.kind ?? 'KELUAR')} {p.status === 'APPROVED' ? 'disetujui' : 'menunggu persetujuan'}" icon="door">{p.purpose} · {dateId(p.starts_at)}–{dateId(p.ends_at)}.{#snippet actions()}<Button size="sm" href="/demo/guardian/izin">{p.status === "APPROVED" ? "QR penjemputan" : "Detail"}</Button>{/snippet}</Banner></div>{/each}
				<div class="mt-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
					<StatCard label="Setoran terakhir" value={d.lastLog ? `${String(d.lastLog.surah)} ${String(d.lastLog.ayah_from)}–${String(d.lastLog.ayah_to)}` : "—"} icon="book" href="/demo/guardian/tahfidz" hint={d.lastLog ? `${dateId(d.lastLog.recorded_on)} · nilai ${String(d.lastLog.grade)}` : "Belum ada setoran"} />
					<StatCard label="Juz lulus ujian" value={String(d.passed)} icon="award" href="/demo/guardian/tahfidz" hint={d.nextExam ? `Ujian juz ${String(d.nextExam.juz)} · ${dateId(d.nextExam.exam_on)}` : "Belum ada jadwal ujian"} />
					<StatCard label="Berjamaah 7 hari" value={d.jamaah === null ? "—" : `${d.jamaah}%`} icon="clipboard-check" href="/demo/guardian/ibadah" tone={d.jamaah !== null && d.jamaah < 80 ? "warning" : "success"} />
					<StatCard label="Uang saku" value={rupiah(d.wallet?.balance_minor)} icon="wallet" href="/demo/guardian/dompet" hint="batas harian {rupiah(d.wallet?.daily_limit_minor)}" />
				</div>
				<section class="mt-4 flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
					<div class="min-w-0 flex-1"><h2 class="text-sm font-semibold">Sambang</h2><p class="text-sm text-slate-600">{d.visit ? `${dayDateId(d.visit.visit_on)} · sesi ${enumLabel(d.visit.slot).toLowerCase()} (${enumLabel(d.visit.purpose).toLowerCase()})` : "Belum ada jadwal kunjungan. Sambang dibuka setiap Jumat & Ahad."}</p></div>
					<Button size="sm" variant={d.visit ? "secondary" : "primary"} icon="calendar" href="/demo/guardian/sambang">{d.visit ? "QR sambang" : "Pesan jadwal"}</Button>
				</section>
			{:else}
				<section class="rounded-xl border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-center justify-between gap-2"><div class="min-w-0"><p class="text-lg font-semibold">{d.child.full_name}</p><p class="text-sm text-slate-600">{unitName(wali.unitId)} · {refLabel("edu_study_groups", d.child.study_group_id)} · wali kelas {String(refLabel("mod_employees", db.get("edu_study_groups", d.child.study_group_id)?.homeroom_employee_id)).split(",")[0]}</p></div>{#if d.att}<div class="text-right"><StatusBadge value={d.att.status} size="md" /><p class="mt-1 text-xs text-slate-500">masuk {timeId(d.att.check_in)}</p></div>{:else}<span class="text-sm text-slate-500">Belum presensi hari ini</span>{/if}</div>
				</section>
				{#if due}
					<div class="mt-3"><Banner tone="warning" title="Tagihan {rupiah(due)} belum lunas" icon="receipt">{d.invoices.length} tagihan; jatuh tempo terdekat {dateId(d.invoices.map((i) => String(i.due_on)).sort()[0])}.{#snippet actions()}<Button size="sm" variant="primary" href="/demo/guardian/tagihan">Bayar sekarang</Button>{/snippet}</Banner></div>
				{/if}
				{#each d.summons.slice(0, 1) as s (s.id)}<div class="mt-3"><Banner tone="danger" title="Undangan ke sekolah ({s.level})" icon="megaphone">{s.reason} · {relative(s.issued_on)}.{#snippet actions()}<Button size="sm" href="/demo/guardian/bk">Lihat & konfirmasi</Button>{/snippet}</Banner></div>{/each}
				<div class="mt-4 grid gap-3 sm:grid-cols-3">
					<StatCard label="Saldo dompet" value={rupiah(d.wallet?.balance_minor)} icon="wallet" href="/demo/guardian/dompet" hint="belanja hari ini {rupiah(d.wallet?.spent_today_minor)}" />
					<StatCard label="Rata-rata nilai rapor" value={d.grades.length ? String(Math.round(d.grades.reduce((s, g) => s + Number(g.v), 0) / d.grades.length)) : "—"} icon="award" href="/demo/guardian/nilai" hint="{d.grades.length} mapel sudah final" />
					<StatCard label="Info konseling dibagikan" value={String(d.sessions.length)} icon="heart" href="/demo/guardian/bk" hint="hanya yang dibagikan guru BK" />
				</div>
			{/if}
			<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4">
				<div class="flex items-center justify-between gap-2"><h2 class="text-sm font-semibold">Pengumuman {wali.category === "PESANTREN" ? "pondok" : "sekolah"}</h2><a href="/demo/guardian/pengumuman" class="text-sm font-medium text-teal-800 underline">Semua</a></div>
				<ul class="mt-2 space-y-2">{#each news as a (a.id)}<li class="rounded-md bg-slate-50 p-3 text-sm"><p class="font-medium">{a.title}</p><p class="text-slate-600">{a.body}</p></li>{:else}<li class="text-sm text-slate-500">Belum ada pengumuman.</li>{/each}</ul>
			</section>
		{/if}
	{/snippet}
</QueryView>
