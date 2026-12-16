<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery } from "../../state/query.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { myCourses } from "./ctx";

	const query = createQuery(() =>
		myCourses().map((c) => {
			const assignments = db.where("lms_assignments", (a) => a.course_id === c.id).map((a) => a.id);
			return { course: c, toGrade: db.count("lms_submissions", (s) => assignments.includes(String(s.assignment_id)) && (s.status === "SUBMITTED" || s.status === "LATE")), lessons: db.count("lms_lessons", (l) => l.course_id === c.id) };
		}),
	);
</script>

<PageHeader title="Kelas daring" description="Materi, tugas, kuis, dan pengumuman per rombel." icon="monitor" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Kelas daring" }]} />

<QueryView {query} skeleton="cards" emptyTitle="Belum ada kelas daring" emptyDescription="Kelas daring dibuat otomatis untuk setiap rombel dan mapel yang Anda ajar.">
	{#snippet children(items)}
		<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
			{#each items as { course, toGrade, lessons } (course.id)}
				<li><a href="/demo/teacher/lms/{course.id}" class="block rounded-lg border border-slate-200 bg-white p-4 hover:border-teal-400">
					<div class="flex items-start justify-between gap-2"><p class="font-semibold">{course.title}</p><StatusBadge value={course.status} /></div>
					<p class="text-sm text-slate-600">{refLabel("edu_study_groups", course.study_group_id)} · {lessons} materi</p>
					{#if toGrade}<p class="mt-2 inline-flex items-center gap-1 rounded-full bg-amber-50 px-2 py-0.5 text-xs text-amber-900"><Icon name="clipboard" size={13} />{toGrade} tugas menunggu dinilai</p>{:else}<p class="mt-2 text-xs text-emerald-700">Semua tugas sudah dinilai</p>{/if}
				</a></li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
