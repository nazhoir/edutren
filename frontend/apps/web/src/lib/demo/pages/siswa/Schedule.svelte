<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery } from "../../state/query.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import TimetableGrid from "../../widgets/TimetableGrid.svelte";
	import { dateId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import { demo } from "../../state/demo.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import { myGroupId } from "./ctx";

	const course = $derived(demo.institution === "NON_FORMAL");
	const query = createQuery(() => db.where("edu_schedules", (s) => s.study_group_id === myGroupId()));
	const enrollment = $derived(db.first("crs_enrollments", (e) => e.student_id === db.persona.studentId && e.status !== "WITHDRAWN"));
	const sessions = $derived(enrollment ? db.where("crs_sessions", (s) => s.batch_id === enrollment.batch_id).sort((a, b) => String(a.held_on).localeCompare(String(b.held_on))) : []);
	const title = $derived(demo.institution === "PESANTREN" ? "Jadwal ngaji" : demo.institution === "HIGHER_ED" ? "Jadwal kuliah" : course ? "Jadwal sesi" : "Jadwal pelajaran");
</script>

<PageHeader {title} description="{refLabel('edu_study_groups', myGroupId())} · {demo.unitName}" icon="calendar" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: title }]} />
{#if course}
	<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
		{#each sessions as s (s.id)}<li class="flex flex-wrap items-center gap-2 px-3 py-2.5 text-sm"><span class="w-28 font-medium">{dateId(s.held_on)}</span><span class="min-w-0 flex-1">Sesi {s.session_no} · {s.topic}<span class="block text-xs text-slate-500">{db.get("crs_batches", s.batch_id)?.schedule_note} · {db.get("crs_batches", s.batch_id)?.room}</span></span><StatusBadge value={s.status} label={enumLabel(s.status)} /></li>{:else}<li class="px-3 py-4 text-sm text-slate-500">Belum ada sesi.</li>{/each}
	</ul>
{:else}
	<QueryView {query} skeleton="table" emptyTitle="Jadwal belum tersedia" emptyDescription="Jadwal akan tampil setelah ditetapkan lembaga.">
		{#snippet children(rows)}<TimetableGrid schedules={rows} show="teacher" />{/snippet}
	</QueryView>
{/if}
