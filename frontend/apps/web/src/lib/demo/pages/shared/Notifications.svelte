<script lang="ts">
	// Pusat notifikasi per area (admin/guru/siswa/wali): belum dibaca, tandai dibaca, preferensi kanal.
	import { relative } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Button from "../../ui/Button.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	interface Props {
		audience: "admin" | "guru" | "siswa" | "wali";
		home: string;
	}

	const { audience, home }: Props = $props();
	let tab = $state("unread");
	let prefs = $state({ app: true, email: true, wa: true, digest: false });
	const roleCode = $derived(audience === "admin" ? demo.adminRole : "");
	const mine = (n: Row) => !n.role_code || !roleCode || n.role_code === roleCode;
	const query = createQuery(() => db.where("core_notifications", (n) => n.audience === audience && mine(n) && (tab === "all" || !n.read_at)).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))));
	const unread = $derived(db.count("core_notifications", (n) => n.audience === audience && mine(n) && !n.read_at));
	const ICON: Record<string, string> = { ACTION: "alert", WARNING: "alert", INFO: "info" };

	function markAll() {
		for (const n of db.where("core_notifications", (x) => x.audience === audience && mine(x) && !x.read_at)) db.update("core_notifications", n.id, { read_at: new Date().toISOString() });
	}
</script>

<PageHeader title="Notifikasi" description="Pemberitahuan dari semua modul yang relevan dengan Anda." icon="bell" crumbs={[{ label: "Beranda", href: home }, { label: "Notifikasi" }]}>
	{#snippet actions()}<Button icon="check" reason={unread ? null : "Semua sudah dibaca."} onclick={markAll}>Tandai semua dibaca</Button>{/snippet}
</PageHeader>

<div class="grid gap-4 lg:grid-cols-[1fr_18rem]">
	<div>
		<Tabs tabs={[{ key: "unread", label: "Belum dibaca", count: unread }, { key: "all", label: "Semua" }]} active={tab} onChange={(k) => (tab = k)} />
		<QueryView {query} skeleton="list">
			{#snippet empty()}<EmptyState icon="bell" title={tab === "unread" ? "Tidak ada notifikasi baru" : "Belum ada notifikasi"} description="Anda akan diberi tahu saat ada tugas, tagihan, atau keputusan yang perlu perhatian." />{/snippet}
			{#snippet children(rows)}
				<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
					{#each rows as n (n.id)}
						<li class="flex gap-3 p-3 sm:p-4 {n.read_at ? '' : 'bg-teal-50/40'}">
							<span class="grid size-9 shrink-0 place-items-center rounded-full {n.kind === 'WARNING' ? 'bg-rose-50 text-rose-700' : n.kind === 'ACTION' ? 'bg-amber-50 text-amber-800' : 'bg-sky-50 text-sky-700'}"><Icon name={ICON[String(n.kind)] ?? "info"} size={17} /></span>
							<div class="min-w-0 flex-1">
								<a href={String(n.link ?? home)} class="text-sm font-medium text-slate-900 hover:text-teal-800" onclick={() => db.update("core_notifications", n.id, { read_at: new Date().toISOString() })}>{n.title}</a>
								<p class="text-xs text-slate-500">{relative(n.created_at)}{n.read_at ? " · dibaca" : ""}</p>
							</div>
							{#if !n.read_at}<button type="button" class="self-start rounded px-2 py-1 text-xs text-teal-800 hover:bg-teal-50" onclick={() => db.update("core_notifications", n.id, { read_at: new Date().toISOString() })}>Tandai dibaca</button>{/if}
						</li>
					{/each}
				</ul>
			{/snippet}
		</QueryView>
	</div>
	<aside class="h-fit rounded-lg border border-slate-200 bg-white p-4 text-sm">
		<h2 class="font-semibold">Kanal pemberitahuan</h2>
		<ul class="mt-2 space-y-2">
			{#each [["app", "Aplikasi & web"], ["email", "E-mail"], ["wa", "WhatsApp"], ["digest", "Ringkasan harian"]] as [k, l]}
				<li><label class="flex min-h-10 items-center justify-between"><span>{l}</span><input type="checkbox" class="size-4 accent-teal-700" checked={prefs[k as keyof typeof prefs]} onchange={(e) => (prefs = { ...prefs, [k]: (e.currentTarget as HTMLInputElement).checked })} /></label></li>
			{/each}
		</ul>
		<p class="mt-2 text-xs text-slate-500">Notifikasi keamanan (masuk dari perangkat baru, reset sandi) selalu dikirim.</p>
	</aside>
</div>
