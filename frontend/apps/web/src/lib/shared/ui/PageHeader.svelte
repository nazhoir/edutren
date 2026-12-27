<script lang="ts">
import { getContext, type Snippet } from "svelte";
import Icon from "./Icon.svelte";
import { PAGE_GUIDE } from "./pageGuide";

interface Crumb {
	label: string;
	href?: string;
}

interface Props {
	title: string;
	description?: string;
	crumbs?: Crumb[];
	icon?: string;
	actions?: Snippet;
	meta?: Snippet;
}

const {
	title,
	description,
	crumbs = [],
	icon,
	actions,
	meta,
}: Props = $props();

/** Help the route provides for this screen, shown under the title. */
const guide = getContext<Snippet | undefined>(PAGE_GUIDE);
</script>

<header class="mb-5">
	{#if crumbs.length}
		<nav aria-label="Jejak halaman" class="mb-2 overflow-x-auto overflow-y-hidden">
			<ol class="flex items-center gap-1 whitespace-nowrap text-xs text-slate-500">
				{#each crumbs as crumb, i}
					{#if i > 0}<li aria-hidden="true"><Icon name="chevron-right" size={13} /></li>{/if}
					<li>
						{#if crumb.href}<a href={crumb.href} class="rounded py-0.5 hover:text-slate-800 hover:underline">{crumb.label}</a>{:else}<span aria-current="page" class="text-slate-700">{crumb.label}</span>{/if}
					</li>
				{/each}
			</ol>
		</nav>
	{/if}
	<!-- Buttons that do not fit beside the title move below it as a group. -->
	<div class="flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:items-center sm:justify-between">
		<div class="flex min-w-0 items-center gap-3 sm:min-w-72 sm:flex-1">
			{#if icon}<span class="hidden size-11 shrink-0 place-items-center rounded-lg bg-teal-50 text-teal-800 sm:grid"><Icon name={icon} size={20} /></span>{/if}
			<div class="min-w-0">
				<h1 class="text-xl font-semibold tracking-tight text-slate-900">{title}</h1>
				{#if description}<p class="mt-0.5 max-w-2xl text-sm text-slate-600">{description}</p>{/if}
				{#if meta}<div class="mt-2 flex flex-wrap items-center gap-2">{@render meta()}</div>{/if}
			</div>
		</div>
		{#if actions}<div class="flex min-w-0 flex-wrap gap-2">{@render actions()}</div>{/if}
	</div>
	{@render guide?.()}
</header>
