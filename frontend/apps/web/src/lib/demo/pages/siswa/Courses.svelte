<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery } from "../../state/query.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import { myCourses } from "./ctx";

	const query = createQuery(() =>
		myCourses().map((c) => {
			const assignments = db.where("lms_assignments", (a) => a.course_id === c.id).map((a) => a.id);
			const subs = db.where("lms_submissions", (s) => s.student_id === "" + db.persona.studentId && assignments.includes(String(s.assignment_id)));
			return { course: c, done: subs.filter((s) => s.status !== "ASSIGNED").length, total: subs.length, teacher: db.first("edu_schedules", (s) => s.study_group_id === c.study_group_id && s.subject === c.subject)?.employee_id };
		}),
	);
</script>

<PageHeader title="Kelas daring" description="Materi, tugas, dan kuis dari guru." icon="monitor" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "Kelas" }]} />
<QueryView {query} skeleton="cards" emptyTitle="Belum terdaftar di kelas daring" emptyDescription="Guru akan menambahkan Anda ke kelas daring mapel.">
	{#snippet children(items)}
		<ul class="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
			{#each items as { course, done, total, teacher } (course.id)}
				<li><a href="/demo/student/kelas/{course.id}" class="block rounded-lg border border-slate-200 bg-white p-4 hover:border-teal-400">
					<p class="font-semibold">{course.subject}</p>
					<p class="text-sm text-slate-600">{String(refLabel("mod_employees", teacher)).split(",")[0]}</p>
					<div class="mt-3"><Progress value={done} max={total || 1} label="Tugas {done}/{total}" /></div>
					{#if course.status === "ARCHIVED"}<p class="mt-2 inline-flex items-center gap-1 text-xs text-slate-500"><Icon name="archive" size={13} />Diarsipkan (baca saja)</p>{/if}
				</a></li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
