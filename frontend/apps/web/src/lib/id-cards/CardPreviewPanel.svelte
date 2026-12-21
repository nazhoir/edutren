<script lang="ts">
// Front and back of one issued card, using its design, under the card's details.
import { onMount } from "svelte";
import { session } from "#lib";
import { viewHref } from "../app/viewSlugs";
import { loadPrintProfile } from "../print/loadProfile";
import type { Row } from "../shared/core/index";
import { Banner, Button } from "../shared/ui/index";
import CardFace from "./CardFace.svelte";
import { type CardData, cardSize, defaultBack, defaultFront, normalizeSide } from "./design";

const { code, row }: { code: string; viewKey: string; row: Row } = $props();

interface Template {
	id: string;
	size_code: string;
	front_json: unknown;
	back_json: unknown;
}

const MM = 96 / 25.4;
let card = $state<(CardData & { template_id: string | null }) | null>(null);
let template = $state<Template | null>(null);
let logo = $state<string | null>(null);
let error = $state<string | null>(null);
let width = $state(0);

const front = $derived(normalizeSide(template?.front_json, defaultFront()));
const back = $derived(normalizeSide(template?.back_json, defaultBack()));
const size = $derived(cardSize(template?.size_code, front.orientation ?? "landscape"));
const scale = $derived(width > 0 ? Math.min(3, (width / (width >= 640 ? 2 : 1) - 24) / (size.width * MM)) : 2);

onMount(async () => {
	try {
		const [profile, cards, templates] = await Promise.all([
			loadPrintProfile(),
			session.client.api<(CardData & { template_id: string | null })[]>(
				`/id_cards/print-data?ids=${encodeURIComponent(String(row.id))}`,
			),
			session.client
				.apiList<{ data: Template[] }>("/id_cards/templates", "limit=100")
				.then((res) => res.data ?? []),
		]);
		logo = profile.letterhead.logo ?? null;
		card = cards[0] ?? null;
		template = templates.find((t) => t.id === card?.template_id) ?? templates[0] ?? null;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat pratinjau kartu.";
	}
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4" bind:clientWidth={width}>
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Pratinjau kartu</h2>
			<p class="text-sm text-slate-600">Tampilan kartu sesuai desain{template ? "" : " contoh bawaan"}.</p>
		</div>
		<Button href={viewHref(code, "cetak-massal")} icon="printer">Cetak kartu</Button>
	</div>
	{#if error}
		<Banner tone="danger">{error}</Banner>
	{:else if card}
		<div class="grid gap-4 sm:grid-cols-2">
			{#each [["Depan", front], ["Belakang", back]] as const as [title, side] (title)}
				<figure class="space-y-1">
					<figcaption class="text-xs font-medium text-slate-600">{title}</figcaption>
					<div style:width="{size.width * MM * scale}px" style:height="{size.height * MM * scale}px">
						<div class="origin-top-left overflow-hidden rounded-[3mm] shadow-md" style:transform="scale({scale})" style:width="{size.width}mm">
							<CardFace {side} width={size.width} height={size.height} data={card} institution={session.activeContext?.workspace_name ?? ""} {logo} />
						</div>
					</div>
				</figure>
			{/each}
		</div>
	{:else}
		<p class="text-sm text-slate-600">Memuat pratinjau…</p>
	{/if}
</section>
