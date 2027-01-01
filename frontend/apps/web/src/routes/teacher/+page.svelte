<script lang="ts">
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
import StatusBadge from "../../lib/shared/ui/StatusBadge.svelte";

type Announcement = {
	id: string;
	title: string;
	body: string;
	audience: string;
	published_at: string | null;
};
type Notification = {
	id: string;
	title: string;
	body: string | null;
	link: string | null;
	read_at: string | null;
};
type ReportPeriod = {
	id: string;
	name: string;
	report_type: string;
	semester: string;
	status: string;
};

let loading = $state(true);
let error = $state<string | null>(null);
let announcements = $state<Announcement[]>([]);
let notifications = $state<Notification[]>([]);
let periods = $state<ReportPeriod[]>([]);

const firstName = $derived(
	(session.userName ?? "Pengajar").split(/[\s,]+/)[0] ?? "Pengajar",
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
		// Report periods belong to the Academic module; do not call the API of a disabled module.
		const academic = session.enabledModules.includes("academic");
		const [aList, nList, pList] = await Promise.all([
			session.client.announcements().catch(() => []),
			session.client.listNotifications().catch(() => []),
			academic ? session.client.reportPeriods().catch(() => []) : [],
		]);
		announcements = aList;
		notifications = nList as unknown as Notification[];
		periods = pList;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat ruang pengajar.";
	} finally {
		loading = false;
	}
}

// Load after the session is hydrated: the active module list decides which APIs are called.
let loaded = false;
$effect(() => {
	if (session.hydrated && !loaded) {
		loaded = true;
		void load();
	}
});
// Quick actions only for services whose module is active (same as the menu).
const can = (href: string) => portalLinkAvailable(href, session.enabledModules);
</script>

<svelte:head>
	<title>Ruang {session.terms.teacher.toLowerCase()} · Edutren</title>
</svelte:head>

<PageHeader
	title="Assalamu'alaikum, {firstName}"
	description="{todayLabel} · Ruang {session.terms.teacher.toLowerCase()} · {session.activeContext?.workspace_name ?? ''}"
	icon="school"
>
	{#snippet actions()}
		{#if can("/teacher/report-cards")}<Button variant="primary" icon="file-text" href="/teacher/report-cards">Rapor</Button>{/if}
		{#if can("/teacher/attendance")}<Button icon="clipboard-check" href="/teacher/attendance">Presensi</Button>{/if}
		{#if can("/teacher/lms")}<Button icon="monitor" href="/teacher/lms">LMS</Button>{/if}
		{#if can("/teacher/exams")}<Button icon="clipboard" href="/teacher/exams">CBT</Button>{/if}
		{#if can("/teacher/leave")}<Button icon="calendar-off" href="/teacher/leave">Cuti</Button>{/if}
		{#if can("/teacher/claims")}<Button icon="wallet-card" href="/teacher/claims">Klaim</Button>{/if}
	{/snippet}
</PageHeader>

{#if error}
	<div class="mb-4">
		<Banner tone="danger" title="Gagal memuat">{error}</Banner>
	</div>
{:else if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat ruang pengajar…</p>
{:else}
	<div class="grid gap-4 lg:grid-cols-2">
		{#if can("/teacher/report-cards")}
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="mb-3 flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Periode rapor aktif</h2>
				<a href="/teacher/report-cards" class="-my-2 inline-flex min-h-10 items-center text-xs font-medium text-teal-800 hover:underline">Lihat semua</a>
			</div>
			{#if periods.length === 0}
				<EmptyState icon="file-text" title="Belum ada periode rapor" description="Admin dapat membuat periode rapor dari menu Periode rapor." />
			{:else}
				<ul class="divide-y divide-slate-100 text-sm">
					{#each periods.slice(0, 6) as p (p.id)}
						<li class="flex items-center justify-between gap-2 py-2.5">
							<span class="min-w-0 truncate text-slate-900">
								{p.name}
								<span class="text-xs text-slate-500">({p.semester})</span>
							</span>
							<StatusBadge value={p.status} />
						</li>
					{/each}
				</ul>
			{/if}
		</section>
		{/if}

		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="mb-3 flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Notifikasi terbaru</h2>
				<a href="/teacher/notifications" class="-my-2 inline-flex min-h-10 items-center text-xs font-medium text-teal-800 hover:underline">Lihat semua</a>
			</div>
			{#if notifications.length === 0}
				<EmptyState icon="bell" title="Tidak ada notifikasi" description="Semua pemberitahuan akan muncul di sini." />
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
	</div>

	<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4">
		<h2 class="mb-3 text-sm font-semibold text-slate-900">Pengumuman lembaga</h2>
		{#if announcements.length === 0}
			<EmptyState icon="megaphone" title="Belum ada pengumuman" description="Pengumuman resmi akan tampil di sini." />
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
{/if}
