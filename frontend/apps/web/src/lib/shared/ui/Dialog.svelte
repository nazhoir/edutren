<script lang="ts" module>
/** Open dialogs, topmost last. Only the topmost reacts to keys; the page stays unscrollable
 *  until the last one closes. */
const stack: string[] = [];
</script>

<script lang="ts">
import type { Snippet } from "svelte";
import { tick } from "svelte";
import Icon from "./Icon.svelte";

interface Props {
	open: boolean;
	title: string;
	description?: string;
	size?: "sm" | "md" | "lg" | "xl";
	role?: "dialog" | "alertdialog";
	onClose: () => void;
	children: Snippet;
	footer?: Snippet;
}

const {
	open,
	title,
	description,
	size = "md",
	role = "dialog",
	onClose,
	children,
	footer,
}: Props = $props();
let panel = $state<HTMLDivElement | null>(null);
let previous: Element | null = null;
const uid = $props.id();

$effect(() => {
	if (!open) return;
	previous = document.activeElement;
	stack.push(uid);
	document.documentElement.style.overflow = "hidden";
	void tick().then(() => {
		if (panel?.contains(document.activeElement)) return;
		const target =
			panel?.querySelector<HTMLElement>("[data-autofocus]") ??
			panel?.querySelector<HTMLElement>(
				"input:not([type=hidden]):not([disabled]), select:not([disabled]), textarea:not([disabled]), button:not([data-close]):not([disabled])",
			);
		(target ?? panel)?.focus();
	});
	return () => {
		stack.splice(stack.indexOf(uid), 1);
		if (stack.length === 0) document.documentElement.style.overflow = "";
		if (previous instanceof HTMLElement) previous.focus();
	};
});

// On the window, because focus falls back to the page when the focused control disappears.
function onKey(event: KeyboardEvent) {
	if (!open || stack.at(-1) !== uid || event.defaultPrevented) return;
	if (event.key === "Escape") {
		event.preventDefault();
		onClose();
	}
	if (event.key === "Tab" && panel) {
		const items = [
			...panel.querySelectorAll<HTMLElement>(
				"a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])",
			),
		];
		if (items.length === 0) return;
		const first = items[0] as HTMLElement;
		const last = items[items.length - 1] as HTMLElement;
		if (!panel.contains(document.activeElement)) {
			event.preventDefault();
			first.focus();
		} else if (event.shiftKey && document.activeElement === first) {
			event.preventDefault();
			last.focus();
		} else if (!event.shiftKey && document.activeElement === last) {
			event.preventDefault();
			first.focus();
		}
	}
}
</script>

<svelte:window onkeydown={onKey} />

{#if open}
	<div class="fixed inset-0 z-50 flex items-end justify-center bg-[#0b1611]/50 p-0 sm:items-center sm:p-4" role="presentation" onmousedown={(e) => e.target === e.currentTarget && onClose()}>
		<div
			bind:this={panel}
			{role}
			aria-modal="true"
			aria-labelledby="{uid}-title"
			aria-describedby={description ? `${uid}-desc` : undefined}
			tabindex="-1"
			class="flex max-h-[92svh] w-full flex-col rounded-t-xl bg-white shadow-xl outline-none sm:rounded-xl {size === 'sm' ? 'sm:max-w-md' : size === 'lg' ? 'sm:max-w-3xl' : size === 'xl' ? 'sm:max-w-5xl' : 'sm:max-w-xl'}"
		>
			<div class="flex {description ? 'items-start' : 'items-center'} gap-3 border-b border-slate-200 px-5 py-4">
				<div class="min-w-0 flex-1">
					<h2 id="{uid}-title" class="text-base font-semibold text-slate-900">{title}</h2>
					{#if description}<p id="{uid}-desc" class="mt-0.5 text-sm text-slate-600">{description}</p>{/if}
				</div>
				<button type="button" data-close class="-my-2.5 -mr-3 grid size-11 shrink-0 cursor-pointer place-items-center rounded-md text-slate-500 hover:bg-slate-100" aria-label="Tutup dialog" onclick={onClose}><Icon name="x" /></button>
			</div>
			<div class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 py-4">{@render children()}</div>
			{#if footer}<div class="flex flex-wrap items-center justify-end gap-2 border-t border-slate-200 bg-slate-50 px-5 py-3 sm:rounded-b-xl">{@render footer()}</div>{/if}
		</div>
	</div>
{/if}
