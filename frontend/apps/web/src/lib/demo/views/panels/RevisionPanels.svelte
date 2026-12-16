<script lang="ts">
	// Panel detail untuk tabel revisi: angkatan kursus, presensi sesi, sertifikat, penugasan pegawai lintas
	// lembaga, dan pratinjau templat surat. Jenis panel = ViewConfig.detailPanel.
	import { dateId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { unitName } from "../../data/units";
	import { mergeLetter } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QrCode from "../../ui/QrCode.svelte";
	import StatCard from "../../ui/StatCard.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import CompetencyMatrix from "../../widgets/CompetencyMatrix.svelte";
	import type { PanelProps } from "./index";

	const { row, view }: PanelProps = $props();
	const kind = $derived(String(view.detailPanel ?? ""));
	const STATUSES = ["HADIR", "IZIN", "SAKIT", "ALPA"];
</script>

{#if kind === "courses/batch"}
	{@const sessions = db.where("crs_sessions", (s) => s.batch_id === row.id)}
	{@const done = sessions.filter((s) => s.status === "DONE")}
	{@const enrolled = db.where("crs_enrollments", (e) => e.batch_id === row.id && e.status !== "WITHDRAWN")}
	<div class="mb-3 grid gap-3 sm:grid-cols-3">
		<StatCard label="Peserta" value="{enrolled.length}/{String(row.quota)}" icon="users" />
		<StatCard label="Sesi terlaksana" value="{done.length}/{sessions.length}" icon="calendar" />
		<StatCard label="Lunas" value={String(enrolled.filter((e) => e.payment_status === "PAID").length)} icon="wallet" />
	</div>
	<Progress value={done.length} max={Math.max(1, sessions.length)} label="Progres sesi" showValue />
	<h3 class="mt-4 mb-2 text-sm font-semibold">Kompetensi peserta</h3>
	<CompetencyMatrix batchId={row.id} />
{:else if kind === "courses/session-attendance"}
	{@const marks = db.where("crs_session_attendance", (a) => a.session_id === row.id)}
	<p class="mb-2 text-sm text-slate-600">Sesi {row.session_no} · {dateId(row.held_on)} · {row.topic}</p>
	<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
		{#each db.where("crs_enrollments", (e) => e.batch_id === row.batch_id && e.status !== "WITHDRAWN") as e (e.id)}
			{@const mark = marks.find((m) => m.enrollment_id === e.id)}
			<li class="flex flex-wrap items-center gap-2 px-3 py-2">
				<span class="min-w-0 flex-1 truncate text-sm">{db.get("mod_students", e.student_id)?.full_name}</span>
				<div class="flex flex-wrap gap-1" role="radiogroup" aria-label="Kehadiran">{#each STATUSES as st (st)}<button type="button" role="radio" aria-checked={mark?.status === st} disabled={!demo.can("ACADEMIC_WRITE")} class="min-h-8 rounded-full px-2.5 text-xs ring-1 ring-inset {mark?.status === st ? 'bg-teal-700 text-white ring-teal-700' : 'bg-white ring-slate-300'}" onclick={() => (mark ? db.update("crs_session_attendance", mark.id, { status: st }) : db.insert("crs_session_attendance", { session_id: row.id, enrollment_id: e.id, status: st }))}>{enumLabel(st)}</button>{/each}</div>
			</li>
		{/each}
	</ul>
{:else if kind === "courses/certificate"}
	{@const enrollment = db.get("crs_enrollments", row.enrollment_id)}
	{@const batch = db.get("crs_batches", enrollment?.batch_id)}
	{@const program = db.get("crs_programs", batch?.program_id)}
	<div class="mx-auto max-w-2xl rounded-lg border-4 border-double border-teal-800 bg-white p-6 text-center">
		<p class="text-xs tracking-[0.3em] text-teal-800 uppercase">{row.kind === "KOMPETENSI" ? "Sertifikat kompetensi" : "Sertifikat kursus"}</p>
		<p class="mt-1 font-mono text-xs">{row.certificate_number}</p>
		<p class="mt-4 text-sm">diberikan kepada</p>
		<p class="text-2xl font-semibold">{db.get("mod_students", enrollment?.student_id)?.full_name}</p>
		<p class="mt-2 text-sm">telah menyelesaikan program <b>{program?.name}</b> ({program?.duration_hours} JP) {batch?.name}</p>
		<p class="text-sm">dengan predikat <b>{enumLabel(enrollment?.predicate ?? "BAIK")}</b> · nilai {enrollment?.final_score ?? "—"}</p>
		<div class="mt-4 flex items-end justify-between gap-4 text-left text-xs"><div><p>{unitName(row.scope_id)}</p><p>Terbit {dateId(row.issued_on)}</p><StatusBadge value={row.status} /></div><QrCode value="CERT:{String(row.certificate_number)}" size={84} label="QR verifikasi sertifikat" /></div>
	</div>
{:else if kind === "employees/assignments"}
	{@const rows = db.where("mod_employees", (e) => e.person_id === row.person_id)}
	<p class="mb-2 text-sm">NIY <span class="font-mono font-semibold">{db.get("core_persons", row.person_id)?.foundation_number ?? "belum terbit"}</span> · bertugas di {rows.length} lembaga</p>
	<ul class="grid gap-2 sm:grid-cols-2">
		{#each rows as r (r.id)}
			{@const jp = db.where("edu_teaching_assignments", (a) => a.employee_id === r.id && a.status === "ACTIVE").reduce((n, a) => n + Number(a.weekly_hours), 0)}
			<li class="rounded-md border border-slate-200 bg-white p-3"><p class="text-sm font-semibold">{unitName(r.scope_id)}</p><p class="text-xs text-slate-600">{r.position}</p><p class="font-mono text-xs text-slate-500">{r.member_number ?? "—"}</p><p class="mt-1 text-xs">{jp} JP mengajar · {db.where("hr_position_assignments", (p) => p.employee_id === r.id && p.status === "ACTIVE").map((p) => db.get("hr_positions", p.position_id)?.name).join(", ") || "tanpa jabatan tambahan"}</p></li>
		{/each}
	</ul>
{:else if kind === "letters/template-preview"}
	<div class="rounded-lg border border-slate-200 bg-white p-4 text-sm leading-relaxed whitespace-pre-line">{mergeLetter(String(row.body ?? ""), { nama: "Rizky Ramadhan", nomor_induk: "20260001", kelas: "X-1", tahun_ajaran: "2026/2027", keperluan: "pengajuan beasiswa", tanggal: "11 Desember 2026", nama_lembaga: unitName(row.scope_id), jabatan_penandatangan: String(row.signer_role ?? "") })}</div>
	<p class="mt-2 text-xs text-slate-500">Pratinjau memakai data contoh; kolom yang tidak dikenal ditampilkan “…”.</p>
{/if}
