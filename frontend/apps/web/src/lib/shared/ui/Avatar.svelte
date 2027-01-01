<script lang="ts">
import { initials } from "../core/format";
import { hashString } from "../core/rng";

interface Props {
	name: string;
	size?: "sm" | "md" | "lg" | "xl";
	src?: string | null;
}

const { name, size = "md", src = null }: Props = $props();
/** A link that no longer works: show the initials instead of a broken picture. */
let broken = $state<string | null>(null);
const sizes = { sm: "size-8 text-xs", md: "size-10 text-sm", lg: "size-14 text-lg", xl: "size-20 text-2xl" };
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

{#if src && src !== broken}
	<img {src} alt="" draggable="false" onerror={() => (broken = src)} class="shrink-0 rounded-full bg-slate-100 object-cover {sizes[size]}" />
{:else}
	<span class="inline-grid shrink-0 place-items-center rounded-full font-semibold {palette} {sizes[size]}" aria-hidden="true">{initials(name)}</span>
{/if}
