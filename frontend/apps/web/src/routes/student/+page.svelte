<script lang="ts">
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { dayDateId } from "../../lib/demo/core/format";
	import Banner from "../../lib/demo/ui/Banner.svelte";
	import Button from "../../lib/demo/ui/Button.svelte";
	import EmptyState from "../../lib/demo/ui/EmptyState.svelte";
	import Icon from "../../lib/demo/ui/Icon.svelte";
	import PageHeader from "../../lib/demo/ui/PageHeader.svelte";
	import { session } from "#lib";

	type Announcement = { id: string; title: string; body: string };
	type Notification = { id: string; title: string; body: string | null };

	let loading = $state(true);
	let error = $state<string | null>(null);
	let announcements = $state<Announcement[]>([]);
	let notifications = $state<Notification[]>([]);

	const firstName = $derived((session.userName ?? session.terms.student).split(/[\s,]+/)[0] ?? session.terms.student);
	const todayLabel = $derived(dayDateId(new Date()));

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		error = null;
		try {
			const [aRes, nRes] = await Promise.all([
				fetch("/api/v1/announcements", { credentials: "same-origin" }),
				fetch("/api/v1/notifications", { credentials: "same-origin" }),
			]);
			if (aRes.ok) announcements = (await aRes.json()).data ?? [];
			if (nRes.ok) notifications = (await nRes.json()).data ?? [];
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal memuat portal peserta didik.";
		} finally {
			loading = false;
		}
	}

	onMount(() => {
		void load();
	});
</script>

<svelte:head>
	<title>Portal {session.terms.student.toLowerCase()} · Edutren</title>
</svelte:head>

<PageHeader
	title="Halo, {firstName}"
	description="{todayLabel} · Portal {session.terms.student.toLowerCase()} · {session.activeContext?.workspace_name ?? ''}"
	icon="graduation"
>
	{#snippet actions()}
		<Button variant="primary" icon="monitor" href="/student/kelas">Kelas / LMS</Button>
		<Button icon="clipboard" href="/student/ujian">Ujian CBT</Button>
		<Button icon="receipt" href="/student/tagihan">Tagihan</Button>
		<Button icon="library" href="/student/perpustakaan">Perpustakaan</Button>
		<Button icon="heart" href="/student/bk">BK</Button>
		<Button icon="file-signature" href="/student/surat">Surat</Button>
	{/snippet}
</PageHeader>

{#if error}
	<div class="mb-4">
		<Banner tone="danger" title="Gagal memuat">{error}</Banner>
	</div>
{:else if loading}
	<p class="py-12 text-center text-sm text-slate-500">Memuat portal…</p>
{:else}
	<div class="grid gap-4 md:grid-cols-2">
		<section class="rounded-lg border border-slate-200 bg-white p-4">
			<div class="mb-3 flex items-center justify-between gap-2">
				<h2 class="text-sm font-semibold text-slate-900">Notifikasi</h2>
				<a href="/student/notifikasi" class="text-xs font-medium text-teal-800 hover:underline">Lihat semua</a>
			</div>
			{#if notifications.length === 0}
				<EmptyState icon="bell" title="Belum ada notifikasi" description="Info tugas, ujian, dan tagihan akan tampil di sini." />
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
			<h2 class="mb-3 text-sm font-semibold text-slate-900">Pengumuman</h2>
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
