<script lang="ts">
import { initials } from "../core/format";
import { hashString } from "../core/rng";

interface Props {
	name: string;
	size?: "sm" | "md" | "lg";
	src?: string | null;
}

const { name, size = "md", src = null }: Props = $props();
const palettes = [
	"bg-teal-100 text-teal-900",
	"bg-sky-100 text-sky-900",
	"bg-amber-100 text-amber-900",
	"bg-rose-100 text-rose-900",
	"bg-violet-100 text-violet-900",
	"bg-emerald-100 text-emerald-900",
	"bg-slate-200 text-slate-800",
];
const palette = $derived(palettes[hashString(name) % palettes.length]);
</script>

{#if src}<img {src} alt="" class="shrink-0 rounded-full object-cover {size === 'sm' ? 'size-8' : size === 'lg' ? 'size-14' : 'size-10'}" />{:else}<span class="inline-grid shrink-0 place-items-center rounded-full font-semibold {palette} {size === 'sm' ? 'size-8 text-xs' : size === 'lg' ? 'size-14 text-lg' : 'size-10 text-sm'}" aria-hidden="true">{initials(name)}</span>{/if}
