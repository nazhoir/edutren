<script lang="ts">
import Icon from "../../../lib/shared/ui/Icon.svelte";

const { data } = $props();
const TYPE: Record<string, string> = {
	SKRIPSI: "Skripsi",
	TESIS: "Tesis",
	DISERTASI: "Disertasi",
	RISALAH: "Risalah",
	KKN: "Laporan KKN",
};
</script>

<svelte:head>
	<title>Repositori · {data.site.workspace_name ?? "Edutren"}</title>
</svelte:head>

<section class="mx-auto max-w-4xl px-4 py-10">
	<h1 class="text-2xl font-semibold tracking-tight text-slate-900">Repositori</h1>
	<p class="mt-1 text-sm text-slate-600">Karya ilmiah yang telah diterbitkan lembaga.</p>
	<form method="GET" class="mt-6 flex gap-2" role="search">
		<label class="sr-only" for="repo-q">Cari judul, penulis, atau kata kunci</label>
		<input
			id="repo-q"
			name="q"
			value={data.q}
			placeholder="Cari judul, penulis, atau kata kunci"
			class="min-w-0 flex-1 rounded-md border border-slate-300 px-3 py-2 text-sm focus:border-teal-600 focus:outline-none"
		/>
		<button type="submit" class="inline-flex items-center gap-1.5 rounded-md bg-teal-700 px-4 py-2 text-sm font-medium text-white hover:bg-teal-800">
			<Icon name="search" size={16} /> Cari
		</button>
	</form>
	{#if data.items.length === 0}
		<p class="mt-8 rounded-xl border border-dashed border-slate-300 bg-white p-6 text-sm text-slate-600">
			{data.q ? `Tidak ada karya yang cocok dengan “${data.q}”.` : "Belum ada karya yang diterbitkan."}
		</p>
	{:else}
		<ul class="mt-6 space-y-3">
			{#each data.items as item (item.id)}
				<li class="rounded-xl border border-slate-200 bg-white p-5">
					<p class="text-xs font-medium uppercase tracking-wide text-teal-800">{TYPE[item.item_type] ?? item.item_type}</p>
					<h2 class="mt-1 font-semibold text-slate-900">{item.title}</h2>
					<p class="mt-0.5 text-sm text-slate-600">{item.authors}</p>
					{#if item.abstract_text}
						<p class="mt-2 line-clamp-3 text-sm text-slate-600">{item.abstract_text}</p>
					{/if}
					{#if item.keywords}
						<p class="mt-2 text-xs text-slate-500">Kata kunci: {item.keywords}</p>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</section>
