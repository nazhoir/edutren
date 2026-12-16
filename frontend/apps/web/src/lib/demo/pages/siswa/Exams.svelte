<script lang="ts">
	import { dateTimeId, relative } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { mySessions } from "./ctx";

	const query = createQuery(() =>
		mySessions()
			.map((s) => ({ s, exam: db.get("cbt_exams", s.exam_id), attempt: db.first("cbt_student_attempts", (a) => a.session_id === s.id && a.student_id === db.persona.studentId) }))
			.sort((x, y) => String(y.exam?.starts_at).localeCompare(String(x.exam?.starts_at))),
	);
	function state(s: Row, attempt: Row | undefined): { value: string; label: string } {
		if (attempt) return { value: String(attempt.status), label: attempt.status === "IN_PROGRESS" ? "Sedang dikerjakan" : attempt.status === "SUBMITTED" ? "Terkirim, menunggu nilai esai" : "Dinilai" };
		if (s.status === "OPEN") return { value: "OPEN", label: "Dibuka — silakan mulai" };
		if (s.status === "SCHEDULED") return { value: "SCHEDULED", label: "Terjadwal" };
		return { value: "ABSENT", label: "Tidak mengikuti" };
	}
</script>

<PageHeader title="Ujian" description="Masuk dengan token dari pengawas. Jawaban tersimpan otomatis; penilaian dilakukan server." icon="clipboard" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Ujian" }]} />
<QueryView {query} skeleton="list" emptyTitle="Belum ada ujian" emptyDescription="Ujian yang dijadwalkan untuk rombel Anda akan tampil di sini.">
	{#snippet children(rows)}
		<ul class="space-y-2">
			{#each rows as { s, exam, attempt } (s.id)}
				{@const st = state(s, attempt)}
				<li class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4">
					<div class="min-w-0 flex-1"><p class="font-semibold">{exam?.title}</p><p class="text-sm text-slate-600">{dateTimeId(exam?.starts_at)} ({relative(exam?.starts_at)}) · {exam?.duration_minutes} menit · {s.room}</p></div>
					<StatusBadge value={st.value} label={st.label} />
					{#if attempt?.status === "GRADED"}<span class="text-lg font-semibold tabular-nums">{attempt.score}</span>{/if}
					{#if s.status === "OPEN" && (!attempt || attempt.status === "IN_PROGRESS")}<Button variant="primary" href="/demo/student/ujian/{s.id}">{attempt ? "Lanjutkan" : "Mulai"}</Button>{:else}<Button href="/demo/student/ujian/{s.id}">Detail</Button>{/if}
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
