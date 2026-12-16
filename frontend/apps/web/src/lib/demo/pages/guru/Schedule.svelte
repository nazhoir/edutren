<script lang="ts">
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel, titleOf } from "../../data/titles";
	import { createQuery } from "../../state/query.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import TimetableGrid from "../../widgets/TimetableGrid.svelte";
	import { demo } from "../../state/demo.svelte";
	import { mySchedules, subject } from "./ctx";

	const query = createQuery(() => mySchedules());
	const replacing = $derived(db.where("edu_schedule_substitutions", (s) => s.substitute_employee_id === db.persona.teacherEmployeeId));
	const replaced = $derived(db.where("edu_schedule_substitutions", (s) => mySchedules().some((m) => m.id === s.schedule_id)));
</script>

<PageHeader title={demo.institution === "PESANTREN" ? "Jadwal ngaji" : demo.institution === "HIGHER_ED" ? "Jadwal kuliah" : "Jadwal mengajar"} description="{mySchedules().length} pertemuan per minggu · {subject()} · {demo.unitName}" icon="calendar" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: "Jadwal" }]} />

<QueryView {query} skeleton="table" emptyTitle="Belum ada jadwal" emptyDescription="Wakasek kurikulum belum menetapkan jadwal Anda.">
	{#snippet children(rows)}
		<TimetableGrid schedules={rows} show="group" href={(s) => `/demo/teacher/kelas/${s.study_group_id}`} />
		<div class="mt-4 grid gap-4 md:grid-cols-2">
			<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Saya menggantikan</h2><ul class="mt-2 divide-y divide-slate-100 text-sm">{#each replacing as s (s.id)}<li class="py-2"><span class="font-medium">{dateId(s.substitute_date)}</span> · {titleOf("edu_schedules", db.get("edu_schedules", s.schedule_id))}<span class="block text-xs text-slate-500">{s.reason}</span></li>{:else}<li class="py-2 text-slate-500">Tidak ada.</li>{/each}</ul></section>
			<section class="rounded-lg border border-slate-200 bg-white p-4"><h2 class="text-sm font-semibold">Jam saya digantikan</h2><ul class="mt-2 divide-y divide-slate-100 text-sm">{#each replaced as s (s.id)}<li class="py-2"><span class="font-medium">{dateId(s.substitute_date)}</span> · oleh {refLabel("mod_employees", s.substitute_employee_id)}<span class="block text-xs text-slate-500">{s.reason}</span></li>{:else}<li class="py-2 text-slate-500">Tidak ada.</li>{/each}</ul></section>
		</div>
	{/snippet}
</QueryView>
