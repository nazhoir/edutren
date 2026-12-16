<script lang="ts">
	import type { Row } from "../core/types";
	import { refLabel } from "../data/titles";
	import StatusBadge from "../ui/StatusBadge.svelte";

	interface Props {
		module: Row;
	}

	const { module }: Props = $props();
	const content = $derived((module.content ?? {}) as Record<string, unknown>);
</script>

<article class="mx-auto max-w-3xl space-y-4 rounded-lg border border-slate-300 bg-white p-6 text-sm">
	<header class="flex flex-wrap items-start justify-between gap-2 border-b border-slate-200 pb-3">
		<div><p class="text-xs text-slate-500">Modul ajar · {module.subject} · {refLabel("edu_study_groups", module.study_group_id)}</p><h3 class="text-lg font-semibold">{module.title}</h3></div>
		<StatusBadge value={module.status} size="md" />
	</header>
	{#each Object.entries(content) as [key, value]}
		<section>
			<h4 class="font-semibold text-slate-900 capitalize">{key.replace(/_/g, " ")}</h4>
			{#if Array.isArray(value)}<ul class="mt-1 list-inside list-disc text-slate-700">{#each value as v}<li>{v}</li>{/each}</ul>{:else}<p class="mt-1 text-slate-700">{value}</p>{/if}
		</section>
	{:else}
		<p class="text-slate-500">Isi modul masih kosong.</p>
	{/each}
	{#if module.published_lesson_id}<p class="rounded bg-emerald-50 p-2 text-xs text-emerald-800">Sudah diterbitkan sebagai materi: {refLabel("lms_lessons", module.published_lesson_id)}.</p>{/if}
</article>
