<script lang="ts">
	import type { Snippet } from "svelte";
	import { tick } from "svelte";
	import Icon from "./Icon.svelte";

	interface Props {
		open: boolean;
		title: string;
		description?: string;
		size?: "sm" | "md" | "lg" | "xl";
		onClose: () => void;
		children: Snippet;
		footer?: Snippet;
	}

	const { open, title, description, size = "md", onClose, children, footer }: Props = $props();
	let panel = $state<HTMLDivElement | null>(null);
	let previous: Element | null = null;
	const uid = $props.id();

	$effect(() => {
		if (!open) return;
		previous = document.activeElement;
		void tick().then(() => {
			const target = panel?.querySelector<HTMLElement>("[autofocus], input:not([type=hidden]), select, textarea, button:not([data-close])");
			(target ?? panel)?.focus();
		});
		return () => {
			if (previous instanceof HTMLElement) previous.focus();
		};
	});

	function onKey(event: KeyboardEvent) {
		if (event.key === "Escape") {
			event.stopPropagation();
			onClose();
		}
		if (event.key === "Tab" && panel) {
			const items = [...panel.querySelectorAll<HTMLElement>("a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])")];
			if (items.length === 0) return;
			const first = items[0] as HTMLElement;
			const last = items[items.length - 1] as HTMLElement;
			if (event.shiftKey && document.activeElement === first) {
				event.preventDefault();
				last.focus();
			} else if (!event.shiftKey && document.activeElement === last) {
				event.preventDefault();
				first.focus();
			}
		}
	}
</script>

{#if open}
	<div class="fixed inset-0 z-50 flex items-end justify-center bg-slate-900/40 p-0 sm:items-center sm:p-4" role="presentation" onmousedown={(e) => e.target === e.currentTarget && onClose()}>
		<div
			bind:this={panel}
			role="dialog"
			aria-modal="true"
			aria-labelledby="{uid}-title"
			aria-describedby={description ? `${uid}-desc` : undefined}
			tabindex="-1"
			onkeydown={onKey}
			class="flex max-h-[92svh] w-full flex-col rounded-t-xl bg-white shadow-xl outline-none sm:rounded-xl {size === 'sm' ? 'sm:max-w-md' : size === 'lg' ? 'sm:max-w-3xl' : size === 'xl' ? 'sm:max-w-5xl' : 'sm:max-w-xl'}"
		>
			<div class="flex items-start gap-3 border-b border-slate-200 px-5 py-4">
				<div class="min-w-0 flex-1">
					<h2 id="{uid}-title" class="text-base font-semibold text-slate-900">{title}</h2>
					{#if description}<p id="{uid}-desc" class="mt-0.5 text-sm text-slate-600">{description}</p>{/if}
				</div>
				<button type="button" data-close class="grid size-9 place-items-center rounded-md text-slate-500 hover:bg-slate-100" aria-label="Tutup dialog" onclick={onClose}><Icon name="x" /></button>
			</div>
			<div class="min-h-0 flex-1 overflow-y-auto px-5 py-4">{@render children()}</div>
			{#if footer}<div class="flex flex-wrap justify-end gap-2 border-t border-slate-200 bg-slate-50 px-5 py-3">{@render footer()}</div>{/if}
		</div>
	</div>
{/if}
