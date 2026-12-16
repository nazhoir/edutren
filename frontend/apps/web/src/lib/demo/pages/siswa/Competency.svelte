<script lang="ts">
	// Peserta kursus: program & angkatan, progres sesi, kehadiran, hasil per unit kompetensi (K/BK),
	// sertifikat ber-QR, dan evaluasi instruktur.
	import { dateId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QrCode from "../../ui/QrCode.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	let rating = $state({ instructor: 5, material: 5, facility: 4, comment: "" });
	const query = createQuery(() => db.where("crs_enrollments", (e) => e.student_id === db.persona.studentId), { isEmpty: (rows) => rows.length === 0 });
</script>

<PageHeader title="Kompetensi & sertifikat" description="Hasil per unit kompetensi; sertifikat terbit bila semua unit kompeten dan kehadiran ≥ 80%." icon="award" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Kompetensi" }]} />

<QueryView {query} skeleton="cards" emptyTitle="Belum terdaftar di program" emptyDescription="Daftar program kursus di bagian administrasi LKP.">
	{#snippet children(enrollments)}
		{#each enrollments as e (e.id)}
			{@const batch = db.get("crs_batches", e.batch_id)}
			{@const program = db.get("crs_programs", batch?.program_id)}
			{@const units = db.where("crs_competency_units", (u) => u.program_id === program?.id).sort((a, b) => Number(a.sequence) - Number(b.sequence))}
			{@const sessions = db.where("crs_sessions", (s) => s.batch_id === batch?.id)}
			{@const done = sessions.filter((s) => s.status === "DONE")}
			{@const att = db.where("crs_session_attendance", (a) => a.enrollment_id === e.id)}
			{@const present = att.length ? Math.round((att.filter((a) => a.status === "HADIR").length / att.length) * 100) : 0}
			{@const certs = db.where("crs_certificates", (c) => c.enrollment_id === e.id)}
			<section class="mb-4 rounded-lg border border-slate-200 bg-white p-4">
				<div class="flex flex-wrap items-start gap-2"><div class="min-w-0 flex-1"><h2 class="text-base font-semibold">{program?.name}</h2><p class="text-sm text-slate-600">{batch?.name} · {batch?.schedule_note} · instruktur {db.get("mod_employees", batch?.instructor_employee_id)?.full_name}</p></div><StatusBadge value={e.status} size="md" /></div>
				<div class="mt-3 grid gap-3 sm:grid-cols-2"><div><p class="text-xs text-slate-500">Sesi {done.length}/{sessions.length}</p><Progress value={done.length} max={Math.max(1, sessions.length)} label="Progres sesi" /></div><div><p class="text-xs text-slate-500">Kehadiran {present}%</p><Progress value={present} label="Kehadiran" tone={present >= 80 ? "success" : "warning"} /></div></div>
				<ul class="mt-3 divide-y divide-slate-100">
					{#each units as u (u.id)}
						{@const a = db.first("crs_assessments", (x) => x.enrollment_id === e.id && x.unit_id === u.id)}
						<li class="flex flex-wrap items-center gap-2 py-2 text-sm"><span class="min-w-0 flex-1"><span class="font-medium">{u.title}</span><span class="block font-mono text-xs text-slate-500">{u.code} · {u.hours} JP</span></span>{#if a}<span class="tabular-nums">{a.score}</span><StatusBadge value={a.result} />{:else}<span class="text-xs text-slate-500">Belum dinilai</span>{/if}</li>
					{/each}
				</ul>
				{#if e.final_score}<p class="mt-2 text-sm">Nilai akhir <b>{e.final_score}</b> · predikat {enumLabel(e.predicate)}</p>{/if}
				{#each certs as c (c.id)}
					<div class="mt-3 flex flex-wrap items-center gap-3 rounded-md border border-emerald-200 bg-emerald-50 p-3"><QrCode value="CERT:{String(c.certificate_number)}" size={64} label="QR sertifikat" /><div class="min-w-0 flex-1 text-sm"><p class="font-semibold">{enumLabel(c.kind)}</p><p class="font-mono text-xs">{c.certificate_number}</p><p class="text-xs text-slate-600">Terbit {dateId(c.issued_on)}</p></div><Button size="sm" icon="download" onclick={() => window.print()}>Unduh</Button></div>
				{/each}
				{#if e.status === "COMPLETED" && !db.first("crs_ratings", (r) => r.enrollment_id === e.id)}
					<div class="mt-3"><Banner tone="info" title="Isi evaluasi instruktur">
						<div class="mt-2 grid gap-2 sm:grid-cols-3">{#each [["instructor", "Instruktur"], ["material", "Materi"], ["facility", "Fasilitas"]] as [k, l] (k)}<label class="text-xs">{l}<select bind:value={rating[k as "instructor"]} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 bg-white px-2 text-sm">{#each [5, 4, 3, 2, 1] as n (n)}<option value={n}>{n} ★</option>{/each}</select></label>{/each}</div>
						<div class="mt-2"><Button size="sm" variant="primary" onclick={() => perform(() => db.insert("crs_ratings", { scope_type: "INSTITUTION", scope_id: e.scope_id, enrollment_id: e.id, instructor_score: rating.instructor, material_score: rating.material, facility_score: rating.facility, comment: rating.comment || null }), { success: "Terima kasih atas evaluasinya." })}>Kirim evaluasi</Button></div>
					</Banner></div>
				{/if}
			</section>
		{/each}
	{/snippet}
</QueryView>
