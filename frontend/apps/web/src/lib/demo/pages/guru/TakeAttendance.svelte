<script lang="ts">
	// Presensi per pertemuan: pilih jadwal hari ini → semua hadir bawaan → ubah pengecualian → simpan (bisa diedit ulang hari itu).
	import { page } from "$app/state";
	import { minutesToClock } from "../../core/format";
	import { scheduleMatchesDate, schedulePatternLabel } from "../../core/schedule";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import { mySchedules, studentsOfSchedule } from "./ctx";

	const OPTIONS: [string, string, string][] = [["PRESENT", "H", "Hadir"], ["LATE", "T", "Terlambat"], ["PERMIT", "I", "Izin"], ["SICK", "S", "Sakit"], ["ABSENT", "A", "Alpa"]];
	const DATE = "2026-12-11";
	let scheduleId = $state(page.url.searchParams.get("jadwal") ?? "");
	let marks = $state<Record<string, string>>({});
	let notes = $state<Record<string, string>>({});
	let saving = $state(false);

	const query = createQuery(() =>
		mySchedules()
			.filter((s) => scheduleMatchesDate(s, DATE, String(db.get("edu_academic_periods", s.period_id)?.starts_on ?? "")))
			.sort((a, b) => Number(a.starts_minute) - Number(b.starts_minute)),
	);
	const schedule = $derived(scheduleId ? db.get("edu_schedules", scheduleId) : undefined);
	const students = $derived(studentsOfSchedule(schedule));
	const existing = $derived(schedule ? db.where("mod_attendance", (a) => a.schedule_id === schedule.id && a.attendance_date === DATE) : []);

	$effect(() => {
		if (!schedule) return;
		const init: Record<string, string> = {};
		for (const s of students) init[s.id] = String(existing.find((a) => a.person_id === s.id)?.status ?? "PRESENT");
		marks = init;
	});

	async function save() {
		const missingNote = students.filter((s) => (marks[s.id] === "PERMIT" || marks[s.id] === "SICK") && !notes[s.id]?.trim());
		if (missingNote.length) return demo.toast("Keterangan izin/sakit wajib diisi", "danger", missingNote.map((s) => String(s.full_name)).join(", "));
		saving = true;
		await perform(() => {
			for (const s of students) {
				const row = existing.find((a) => a.person_id === s.id);
				const values = { status: marks[s.id], note: notes[s.id] || null };
				if (row) db.update("mod_attendance", row.id, values);
				else db.insert("mod_attendance", { person_id: s.id, person_type: "STUDENT", attendance_date: DATE, method: "MANUAL", check_in: new Date().toISOString(), schedule_id: (schedule as Row).id, ...values });
			}
			return true;
		}, { success: `Presensi ${refLabel("edu_study_groups", schedule?.study_group_id)} tersimpan; wali menerima notifikasi untuk yang tidak hadir.` });
		saving = false;
	}
</script>

<PageHeader title="Presensi kelas" description="Jumat, 11 Desember 2026 · semua siswa bawaan Hadir; ubah yang berhalangan." icon="clipboard-check" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Presensi kelas" }]} />

<QueryView {query} skeleton="list">
	{#snippet empty()}<EmptyState icon="calendar" title="Tidak ada jadwal mengajar hari ini" description="Presensi kelas hanya dapat diambil pada jam mengajar Anda." />{/snippet}
	{#snippet children(today)}
		<div class="mb-4 flex flex-wrap gap-2">
			{#each today as s (s.id)}
				{@const done = db.count("mod_attendance", (a) => a.schedule_id === s.id && a.attendance_date === DATE) > 0}
				{@const grpLabel = s.assignment_id ? db.get("edu_teaching_assignments", s.assignment_id)?.group_label : null}
				{@const patLabel = schedulePatternLabel(s)}
				<button type="button" class="rounded-lg border px-3 py-2 text-left text-sm {scheduleId === s.id ? 'border-teal-600 bg-teal-50' : 'border-slate-300 bg-white'}" aria-pressed={scheduleId === s.id} onclick={() => (scheduleId = s.id)}>
					<span class="block font-semibold">{refLabel("edu_study_groups", s.study_group_id)}{grpLabel ? ` · ${grpLabel}` : ""}</span>
					<span class="text-xs text-slate-600">{s.subject} · {minutesToClock(s.starts_minute)}–{minutesToClock(s.ends_minute)}{patLabel ? ` · ${patLabel}` : ""} · {done ? "sudah tercatat" : "belum"}</span>
				</button>
			{/each}
		</div>
		{#if !schedule}
			<Banner tone="info">Pilih jam pelajaran di atas.</Banner>
		{:else}
			{#if existing.length}<div class="mb-3"><Banner tone="success">Presensi pertemuan ini sudah tercatat; Anda masih dapat memperbaikinya hari ini.</Banner></div>{/if}
			<div class="mb-3 flex flex-wrap items-center gap-2 text-sm">
				<span class="text-slate-600">Rekap: {OPTIONS.map(([v, c]) => `${c} ${Object.values(marks).filter((m) => m === v).length}`).join(" · ")}</span>
				<Button size="sm" variant="subtle" onclick={() => (marks = Object.fromEntries(students.map((s) => [s.id, "PRESENT"])))}>Semua hadir</Button>
			</div>
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
				{#each students as s (s.id)}
					<li class="px-3 py-2.5 sm:px-4">
						<fieldset class="flex flex-wrap items-center gap-2">
							<legend class="w-full text-sm font-medium sm:mr-auto sm:w-auto">{s.full_name}</legend>
							{#each OPTIONS as [value, code, label]}
								<label class="grid size-10 cursor-pointer place-items-center rounded-md border text-sm font-semibold {marks[s.id] === value ? (value === 'PRESENT' ? 'border-emerald-500 bg-emerald-50 text-emerald-800' : value === 'ABSENT' ? 'border-rose-500 bg-rose-50 text-rose-800' : 'border-amber-500 bg-amber-50 text-amber-900') : 'border-slate-300 text-slate-500'}" title={label}>
									<input type="radio" name="att-{s.id}" class="sr-only" checked={marks[s.id] === value} onchange={() => (marks = { ...marks, [s.id]: value })} aria-label="{label} — {s.full_name}" />{code}
								</label>
							{/each}
						</fieldset>
						{#if marks[s.id] === "PERMIT" || marks[s.id] === "SICK"}
							<input class="mt-2 min-h-10 w-full rounded-md border border-slate-300 px-3 text-sm" placeholder="Keterangan (wajib), mis. surat dokter" value={notes[s.id] ?? ""} oninput={(e) => (notes = { ...notes, [s.id]: (e.currentTarget as HTMLInputElement).value })} aria-label="Keterangan {s.full_name}" />
						{/if}
					</li>
				{/each}
			</ul>
			<div class="mt-4 flex justify-end"><Button variant="primary" icon="check" loading={saving} onclick={save}>Simpan presensi</Button></div>
		{/if}
	{/snippet}
</QueryView>
