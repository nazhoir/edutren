<script lang="ts">
	import { addDays, DEMO_TODAY, isoDate } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import Avatar from "../../ui/Avatar.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import AttendanceGrid from "../../widgets/AttendanceGrid.svelte";
	import GradebookGrid from "../../widgets/GradebookGrid.svelte";
	import TimetableGrid from "../../widgets/TimetableGrid.svelte";
	import { myCourses, myGroups, studentsOf, subject } from "./ctx";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	let tab = $state("siswa");
	const query = createQuery(() => {
		const group = db.get("edu_study_groups", id);
		if (!group) throw new ApiError(404, "NOT_FOUND", "Rombel tidak ditemukan.");
		if (!myGroups().some((g) => g.id === id)) throw new ApiError(403, "PERMISSION_DENIED", "Anda tidak mengajar di rombel ini; data siswanya tidak dapat dibuka.");
		return group;
	});
	const dates = $derived.by(() => {
		const out: string[] = [];
		for (let i = 0; out.length < 10; i--) {
			const d = addDays(DEMO_TODAY, i);
			if (d.getUTCDay() !== 0 && d.getUTCDay() !== 6) out.unshift(isoDate(d));
		}
		return out;
	});
	const isHomeroom = $derived(id === db.persona.homeroomGroupId);
	const course = $derived(myCourses().find((c) => c.study_group_id === id));
	const points = (sid: string) => db.where("saf_discipline_points", (p) => p.student_id === sid).reduce((s, p) => s + Number(p.points), 0);
	const attendancePct = (sid: string) => {
		const rows = db.where("mod_attendance", (a) => a.person_id === sid);
		return rows.length ? Math.round((rows.filter((a) => a.status === "PRESENT" || a.status === "LATE").length / rows.length) * 100) : 0;
	};
</script>

<QueryView {query} skeleton="detail">
	{#snippet children(group)}
		{@const students = studentsOf(group.id)}
		<PageHeader title={String(group.name)} description="{refLabel('edu_grade_levels', group.grade_level_id)} · wali kelas {refLabel('mod_employees', group.homeroom_employee_id)} · {students.length} {demo.terms.student.toLowerCase()}" icon="users" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: demo.terms.group, href: "/demo/teacher/kelas" }, { label: String(group.name) }]}>
			{#snippet actions()}
				<Button href="/demo/teacher/presensi" icon="clipboard-check">Ambil presensi</Button>
				{#if course}<Button href="/demo/teacher/lms/{course.id}" icon="monitor">Kelas daring</Button>{/if}
			{/snippet}
		</PageHeader>
		<Tabs tabs={[{ key: "siswa", label: demo.terms.student, count: students.length }, { key: "nilai", label: `Nilai ${subject()}` }, { key: "presensi", label: "Presensi" }, { key: "jadwal", label: "Jadwal" }]} active={tab} onChange={(k) => (tab = k)} />
		{#if tab === "siswa"}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
				{#each students as s (s.id)}
					{@const pct = attendancePct(s.id)}
					{@const pt = points(s.id)}
					<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm">
						<Avatar name={String(s.full_name)} size="sm" />
						<span class="min-w-0 flex-1"><span class="block font-medium">{s.full_name}</span><span class="text-xs text-slate-500">NIS {s.nis} · {s.gender === "L" ? "Laki-laki" : "Perempuan"}</span></span>
						<span class="text-xs {pct < 85 ? 'text-rose-700' : 'text-slate-600'}">Hadir {pct}%</span>
						<span class="text-xs {pt >= 25 ? 'text-amber-800' : 'text-slate-600'}">Poin {pt}</span>
						{#if isHomeroom}<Button size="sm" variant="ghost" href="/demo/teacher/kesiswaan?siswa={s.id}">Catat</Button>{/if}
					</li>
				{/each}
			</ul>
		{:else if tab === "nilai"}
			<GradebookGrid groupId={group.id} subject={subject()} area="guru" />
		{:else if tab === "presensi"}
			<AttendanceGrid people={students} personType="STUDENT" {dates} editable={isHomeroom} />
			{#if !isHomeroom}<p class="mt-2 text-xs text-slate-500">Koreksi presensi harian hanya oleh wali kelas.</p>{/if}
		{:else}
			<TimetableGrid schedules={db.where("edu_schedules", (s) => s.study_group_id === group.id)} show="teacher" highlightEmployee={db.persona.teacherEmployeeId} />
		{/if}
	{/snippet}
</QueryView>
