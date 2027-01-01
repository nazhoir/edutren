<script lang="ts">
import { onMount } from "svelte";
import { session } from "#lib";
import { goto } from "$app/navigation";
import { gotoLogin } from "../../lib/app/shell/navigation";
import { portalLinkAvailable } from "../../lib/app/shell/portalRoutes";
import { dayDateId } from "../../lib/shared/core/format";
import Banner from "../../lib/shared/ui/Banner.svelte";
import Button from "../../lib/shared/ui/Button.svelte";
import EmptyState from "../../lib/shared/ui/EmptyState.svelte";
import Icon from "../../lib/shared/ui/Icon.svelte";
import PageHeader from "../../lib/shared/ui/PageHeader.svelte";

type Announcement = { id: string; title: string; body: string };
type Notification = { id: string; title: string; body: string | null };

let loading = $state(true);
let error = $state<string | null>(null);
let announcements = $state<Announcement[]>([]);
let notifications = $state<Notification[]>([]);

const firstName = $derived(
	(session.userName ?? "Wali").split(/[\s,]+/)[0] ?? "Wali",
);
const todayLabel = $derived(dayDateId(new Date()));

async function load() {
	if (!session.hasSession()) {
		await gotoLogin();
		return;
	}
	loading = true;
	error = null;
	try {
		const [aList, nList] = await Promise.all([
			session.client.announcements().catch(() => []),
			session.client.listNotifications().catch(() => []),
		]);
		announcements = aList;
		notifications = nList as unknown as Notification[];
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat portal wali.";
	} finally {
		loading = false;
	}
}

onMount(() => {
	void load();
});
// Quick actions only for services whose module is active (same as the menu).
const can = (href: string) => portalLinkAvailable(href, session.enabledModules);
</script>

<svelte:head>
	<title>Portal wali · Edutren</title>
</svelte:head>

<PageHeader
	title="Assalamu'alaikum, {firstName}"
	description="{todayLabel} · Portal wali · {session.activeContext?.workspace_name ?? ''}"
	icon="users"
>
	{#snippet actions()}
		{#if can("/guardian/invoices")}<Button variant="primary" icon="receipt" href="/guardian/invoices">Tagihan</Button>{/if}
		{#if can("/guardian/wallet")}<Button icon="wallet" href="/guardian/wallet">Dompet</Button>{/if}
		{#if can("/guardian/dormitory")}<Button icon="home" href="/guardian/dormitory">Asrama / Sambang</Button>{/if}
		{#if can("/guardian/counseling")}<Button icon="heart" href="/guardian/counseling">BK</Button>{/if}
		{#if can("/guardian/letters")}<Button icon="file-signature" href="/guardian/letters">Surat</Button>{/if}
	{/snippet}
</PageHeader>

{#if error}
	<div class="mb-4">
		<Banner tone="danger" title="Gagal memuat">{error}</Banner>
	</div>
{:else if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat portal wali…</p>
{:else}
	<div class="grid gap-4 md:grid-cols-2">
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="mb-3 flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Notifikasi</h2>
				<a href="/guardian/notifications" class="-my-2 inline-flex min-h-10 items-center text-xs font-medium text-teal-800 hover:underline">Lihat semua</a>
			</div>
			{#if notifications.length === 0}
				<EmptyState icon="bell" title="Belum ada notifikasi" description="Info pembayaran, kehadiran, dan izin akan tampil di sini." />
			{:else}
				<ul class="divide-y divide-slate-100 text-sm">
					{#each notifications.slice(0, 6) as n (n.id)}
						<li class="flex items-start gap-2.5 py-2.5">
							<span class="mt-0.5 grid size-7 shrink-0 place-items-center rounded-full bg-teal-50 text-teal-800">
								<Icon name="bell" size={14} />
							</span>
							<div class="min-w-0 flex-1">
								<p class="font-medium text-slate-900">{n.title}</p>
								{#if n.body}<p class="text-xs text-slate-600">{n.body}</p>{/if}
							</div>
						</li>
					{/each}
				</ul>
			{/if}
		</section>

		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<h2 class="mb-3 text-sm font-semibold text-slate-900">Pengumuman lembaga</h2>
			{#if announcements.length === 0}
				<EmptyState icon="megaphone" title="Belum ada pengumuman" description="Pengumuman terbaru akan tampil di sini." />
			{:else}
				<div class="space-y-2.5">
					{#each announcements.slice(0, 5) as a (a.id)}
						<article class="rounded-lg border border-slate-200 bg-slate-50/50 p-3">
							<h3 class="text-sm font-semibold text-slate-900">{a.title}</h3>
							<p class="mt-1 text-sm text-slate-700">{a.body}</p>
						</article>
					{/each}
				</div>
			{/if}
		</section>
	</div>
{/if}
