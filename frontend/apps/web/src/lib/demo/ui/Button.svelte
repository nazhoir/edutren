<script lang="ts">
	import type { Snippet } from "svelte";
	import Icon from "./Icon.svelte";

	interface Props {
		variant?: "primary" | "secondary" | "danger" | "ghost" | "subtle";
		size?: "sm" | "md";
		icon?: string;
		iconRight?: string;
		href?: string;
		type?: "button" | "submit";
		disabled?: boolean;
		/** Alasan tombol nonaktif; tampil sebagai tooltip + teks pembaca layar. */
		reason?: string | null;
		loading?: boolean;
		full?: boolean;
		label?: string;
		onclick?: (event: MouseEvent) => void;
		children?: Snippet;
		class?: string;
	}

	const {
		variant = "secondary",
		size = "md",
		icon,
		iconRight,
		href,
		type = "button",
		disabled = false,
		reason = null,
		loading = false,
		full = false,
		label,
		onclick,
		children,
		class: extra = "",
	}: Props = $props();

	const off = $derived(disabled || !!reason || loading);
	const base = $derived(
		[
			"inline-flex items-center justify-center gap-2 rounded-md font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-teal-700",
			size === "sm" ? "min-h-9 px-3 text-xs" : "min-h-11 px-4 text-sm",
			full ? "w-full" : "",
			variant === "primary" && "bg-teal-700 text-white hover:bg-teal-800 disabled:bg-teal-700/50",
			variant === "secondary" && "border border-slate-300 bg-white text-slate-800 hover:bg-slate-50 disabled:text-slate-400",
			variant === "danger" && "border border-rose-300 bg-white text-rose-700 hover:bg-rose-50 disabled:text-rose-300",
			variant === "ghost" && "text-slate-700 hover:bg-slate-100 disabled:text-slate-400",
			variant === "subtle" && "bg-slate-100 text-slate-800 hover:bg-slate-200 disabled:text-slate-400",
			off ? "cursor-not-allowed" : "cursor-pointer",
			extra,
		]
			.filter(Boolean)
			.join(" "),
	);
	const uid = $props.id();
	const reasonId = `${uid}-reason`;
</script>

{#if href && !off}
	<a {href} class={base} aria-label={label}>
		{#if icon}<Icon name={icon} size={size === "sm" ? 15 : 17} />{/if}
		{#if children}{@render children()}{/if}
		{#if iconRight}<Icon name={iconRight} size={size === "sm" ? 15 : 17} />{/if}
	</a>
{:else}
	<button
		{type}
		class={base}
		disabled={off}
		aria-disabled={off ? "true" : undefined}
		aria-label={label}
		aria-describedby={reason ? reasonId : undefined}
		title={reason ?? undefined}
		aria-busy={loading ? "true" : undefined}
		{onclick}
	>
		{#if loading}
			<span class="size-4 animate-spin rounded-full border-2 border-current border-t-transparent" aria-hidden="true"></span>
		{:else if icon}
			<Icon name={icon} size={size === "sm" ? 15 : 17} />
		{/if}
		{#if children}{@render children()}{/if}
		{#if iconRight}<Icon name={iconRight} size={size === "sm" ? 15 : 17} />{/if}
		{#if reason}<span id={reasonId} class="sr-only">({reason})</span>{/if}
	</button>
{/if}
