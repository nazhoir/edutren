<script lang="ts">
	// Switch lembaga di bilah atas: menampilkan lembaga aktif + penugasan, daftar penugasan lain bila ada.
	import type { SwitchOption } from "../state/persona";
	import Icon from "../ui/Icon.svelte";

	interface Props {
		options: SwitchOption[];
		value: string;
		/** Baris kecil di atas nama lembaga (mis. nama yayasan). */
		caption: string;
		/** Teks kecil di bawah nama lembaga (mis. periode aktif). */
		detail?: string;
		onSelect: (value: string) => void;
		label?: string;
	}

	const { options, value, caption, detail, onSelect, label = "Ganti lembaga" }: Props = $props();
	let open = $state(false);
	let root = $state<HTMLDivElement | null>(null);
	const current = $derived(options.find((o) => o.value === value) ?? options[0]);
	const switchable = $derived(options.length > 1);
	const listId = $props.id();

	function choose(next: string) {
		open = false;
		if (next !== value) onSelect(next);
	}

	function onWindowClick(event: MouseEvent) {
		if (open && root && !root.contains(event.target as Node)) open = false;
	}

	function onKey(event: KeyboardEvent) {
		if (event.key === "Escape" && open) {
			open = false;
			root?.querySelector<HTMLButtonElement>("button")?.focus();
		}
	}
</script>

<svelte:window onclick={onWindowClick} onkeydown={onKey} />

<div class="relative min-w-0" bind:this={root}>
	{#if switchable}
		<button type="button" class="flex min-h-10 w-full max-w-full min-w-0 items-center gap-2 rounded-md px-1.5 py-0.5 text-left hover:bg-slate-100" aria-haspopup="true" aria-expanded={open} aria-controls={listId} aria-label="{label}: {current?.label ?? ''}" onclick={() => (open = !open)}>
			<span class="min-w-0 flex-1">
				<span class="block truncate text-xs text-slate-500">{caption}</span>
				<span class="flex min-w-0 items-center gap-1.5"><span class="truncate text-sm font-semibold text-slate-900">{current?.label ?? "—"}</span><Icon name="chevron-down" size={14} class="text-slate-500" /></span>
				{#if detail}<span class="block truncate text-[11px] text-slate-500">{detail}</span>{/if}
			</span>
		</button>
	{:else}
		<div class="min-w-0 px-1.5">
			<p class="truncate text-xs text-slate-500">{caption}</p>
			<p class="truncate text-sm font-semibold text-slate-900">{current?.label ?? "—"}</p>
			{#if detail}<p class="truncate text-[11px] text-slate-500">{detail}</p>{/if}
		</div>
	{/if}
	{#if open}
		<div id={listId} class="absolute top-full left-0 z-50 mt-1 w-[min(92vw,24rem)] overflow-hidden rounded-xl border border-slate-200 bg-white shadow-xl">
			<p class="border-b border-slate-100 px-3 py-2 text-xs font-semibold tracking-wide text-slate-500 uppercase">{label}</p>
			<ul class="max-h-[60svh] overflow-y-auto py-1">
				{#each options as option (option.value)}
					<li>
						<button type="button" class="flex w-full items-start gap-3 px-3 py-2.5 text-left hover:bg-slate-50 {option.value === value ? 'bg-teal-50' : ''}" aria-current={option.value === value ? "true" : undefined} onclick={() => choose(option.value)}>
							<span class="mt-0.5 grid size-8 shrink-0 place-items-center rounded-full {option.value === value ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-600'}"><Icon name={option.value === "all" ? "building" : "school"} size={16} /></span>
							<span class="min-w-0 flex-1">
								<span class="flex flex-wrap items-center gap-1.5"><span class="text-sm font-medium text-slate-900">{option.label}</span>{#if option.badge}<span class="rounded bg-slate-100 px-1.5 text-[10px] font-semibold text-slate-600">{option.badge}</span>{/if}</span>
								{#if option.sub}<span class="block text-xs break-words text-slate-500">{option.sub}</span>{/if}
							</span>
							{#if option.value === value}<Icon name="check" size={16} class="mt-1 text-teal-700" />{/if}
						</button>
					</li>
				{/each}
			</ul>
		</div>
	{/if}
</div>
