<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import Progress from "../../ui/Progress.svelte";
	import TimetableGrid from "../../widgets/TimetableGrid.svelte";
	import type { PanelProps } from "./index";

	const { row }: PanelProps = $props();
	const members = $derived(db.where("edu_study_group_memberships", (m) => m.study_group_id === row.id));
	const schedules = $derived(db.where("edu_schedules", (s) => s.study_group_id === row.id));
	const male = $derived(members.filter((m) => db.get("mod_students", m.student_id)?.gender === "L").length);
</script>

<div class="space-y-4">
	<section class="grid gap-4 rounded-lg border border-slate-200 bg-white p-4 sm:grid-cols-3">
		<div><p class="text-xs text-slate-500">Wali kelas</p><p class="font-medium">{refLabel("mod_employees", row.homeroom_employee_id)}</p></div>
		<div><p class="text-xs text-slate-500">Komposisi</p><p class="font-medium">{male} L · {members.length - male} P</p></div>
		<div><Progress value={members.length} max={Number(row.quota)} label="Terisi {members.length}/{row.quota}" tone={members.length >= Number(row.quota) ? "danger" : "accent"} /></div>
	</section>
	<TimetableGrid {schedules} show="teacher" />
</div>
