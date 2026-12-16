<script lang="ts">
	import { dateTimeId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { FOUNDATION, unitName } from "../../data/units";
	import { createQuery } from "../../state/query.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import { wali } from "./ctx.svelte";

	// Pengumuman lembaga anak terpilih ditambah pengumuman yayasan.
	const query = createQuery(() => db.where("core_announcements", (a) => (a.audience === "WALI" || a.audience === "SEMUA") && (a.scope_id === wali.unitId || a.scope_id === FOUNDATION.id || !a.scope_id)).sort((a, b) => Number(b.pinned) - Number(a.pinned) || String(b.published_at).localeCompare(String(a.published_at))));
</script>

<PageHeader title="Pengumuman" description="Informasi resmi {unitName(wali.unitId)} dan yayasan untuk orang tua/wali." icon="megaphone" crumbs={[{ label: "Beranda", href: "/demo/guardian" }, { label: "Pengumuman" }]} />
<QueryView {query} skeleton="list" emptyTitle="Belum ada pengumuman" emptyDescription="Pengumuman sekolah akan tampil di sini.">
	{#snippet children(rows)}
		<ul class="space-y-3">{#each rows as a (a.id)}<li class="rounded-lg border bg-white p-4 {a.pinned ? 'border-teal-300' : 'border-slate-200'}">{#if a.pinned}<p class="mb-1 inline-flex items-center gap-1 text-xs font-medium text-teal-800"><Icon name="flag" size={13} />Disematkan</p>{/if}<h2 class="font-semibold">{a.title}</h2><p class="mt-1 text-sm text-slate-700">{a.body}</p><p class="mt-2 text-xs text-slate-500">{dateTimeId(a.published_at)} · {unitName(a.scope_id ?? wali.unitId)}</p></li>{/each}</ul>
	{/snippet}
</QueryView>
