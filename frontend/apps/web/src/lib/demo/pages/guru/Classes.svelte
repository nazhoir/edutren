<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import { myGroups, studentsOf } from "./ctx";

	const query = createQuery(() => myGroups());
</script>

<PageHeader title="{demo.terms.group} saya" description="Rombel tempat Anda mengajar dan menjadi wali kelas." icon="users" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: demo.terms.group }]} />

<QueryView {query} skeleton="cards" emptyTitle="Belum ada rombel" emptyDescription="Anda belum dijadwalkan mengajar di rombel mana pun.">
	{#snippet children(groups)}
		<ul class="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
			{#each groups as g (g.id)}
				{@const students = studentsOf(g.id)}
				{@const isHomeroom = g.id === db.persona.homeroomGroupId}
				<li>
					<a href="/demo/teacher/kelas/{g.id}" class="block rounded-lg border border-slate-200 bg-white p-4 hover:border-teal-400">
						<div class="flex items-start justify-between gap-2"><p class="text-lg font-semibold">{g.name}</p>{#if isHomeroom}<span class="rounded-full bg-teal-50 px-2 py-0.5 text-xs font-medium text-teal-800">Wali kelas</span>{/if}</div>
						<p class="text-sm text-slate-600">{refLabel("edu_grade_levels", g.grade_level_id)} · {students.length} {demo.terms.student.toLowerCase()} · {refLabel("cur_curricula", g.curriculum_id)}</p>
						<p class="mt-2 inline-flex items-center gap-1 text-sm text-teal-800">Buka kelas <Icon name="arrow-right" size={14} /></p>
					</a>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>
