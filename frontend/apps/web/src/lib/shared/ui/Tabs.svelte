<script lang="ts">
interface Tab {
	key: string;
	label: string;
	count?: number;
}

interface Props {
	tabs: Tab[];
	active: string;
	onChange: (key: string) => void;
	label?: string;
}

const { tabs, active, onChange, label = "Tab" }: Props = $props();

function onKey(event: KeyboardEvent, index: number) {
	if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
	event.preventDefault();
	const next =
		tabs[
			(index + (event.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length
		];
	if (next) onChange(next.key);
	const el = (
		event.currentTarget as HTMLElement
	).parentElement?.querySelectorAll<HTMLButtonElement>("[role=tab]");
	el?.[
		(index + (event.key === "ArrowRight" ? 1 : tabs.length - 1)) % tabs.length
	]?.focus();
}
</script>

<div class="-mx-1 mb-4 overflow-x-auto overflow-y-hidden border-b border-slate-200 px-1">
	<div role="tablist" aria-label={label} class="flex min-w-max gap-1">
		{#each tabs as tab, i (tab.key)}
			<button
				type="button"
				role="tab"
				aria-selected={active === tab.key}
				tabindex={active === tab.key ? 0 : -1}
				onclick={() => onChange(tab.key)}
				onkeydown={(e) => onKey(e, i)}
				class="-mb-px flex min-h-11 items-center gap-2 border-b-2 px-3 text-sm font-medium transition-colors {active === tab.key ? 'border-teal-700 text-teal-800' : 'border-transparent text-slate-600 hover:border-slate-300 hover:text-slate-900'}"
			>
				{tab.label}
				{#if tab.count !== undefined}<span class="rounded-full px-1.5 py-0.5 text-xs {active === tab.key ? 'bg-teal-50 text-teal-800' : 'bg-slate-100 text-slate-600'}">{tab.count}</span>{/if}
			</button>
		{/each}
	</div>
</div>
