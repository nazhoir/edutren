<script lang="ts">
	// Pusat notifikasi bersama (admin / ruang pengajar / portal peserta didik / portal wali)
	// — selaras dengan `lib/demo/pages/shared/Notifications.svelte`.
	import { onMount } from "svelte";
	import { goto } from "$app/navigation";
	import { relative } from "../demo/core/format";
	import Banner from "../demo/ui/Banner.svelte";
	import Button from "../demo/ui/Button.svelte";
	import EmptyState from "../demo/ui/EmptyState.svelte";
	import Icon from "../demo/ui/Icon.svelte";
	import PageHeader from "../demo/ui/PageHeader.svelte";
	import Tabs from "../demo/ui/Tabs.svelte";
	import { session } from "#lib";

	interface Props {
		home?: string;
	}

	const { home = "/" }: Props = $props();

	type Notification = {
		id: string;
		kind: string;
		title: string;
		body: string | null;
		link: string | null;
		read_at: string | null;
		created_at: string;
	};

	const ICON: Record<string, string> = { ACTION: "alert", WARNING: "alert", INFO: "info" };
	const CHANNEL_LABEL: Record<string, string> = {
		IN_APP: "Aplikasi & web",
		EMAIL: "E-mail",
		PUSH: "Push (seluler)",
	};

	let items = $state<Notification[]>([]);
	let tab = $state("unread");
	// T-113: preferensi kanal dari `/notifications/preferences` (bukan state lokal).
	let preferences = $state<{ channel: string; enabled: boolean }[]>([]);
	let loading = $state(true);
	let error = $state<string | null>(null);

	const unreadCount = $derived(items.filter((n) => !n.read_at).length);
	const visible = $derived(tab === "all" ? items : items.filter((n) => !n.read_at));

	async function load() {
		if (!session.hasSession()) {
			await goto("/login");
			return;
		}
		loading = true;
		error = null;
		try {
			const res = await fetch("/api/v1/notifications", { credentials: "same-origin" });
			const json = await res.json();
			if (!res.ok) throw new Error(json?.error?.message ?? "Gagal memuat notifikasi.");
			items = json.data ?? [];
		} catch (e) {
			error = e instanceof Error ? e.message : "Gagal memuat notifikasi.";
		} finally {
			loading = false;
		}
	}

	async function markOne(id: string) {
		await fetch(`/api/v1/notifications/${encodeURIComponent(id)}/read`, {
			method: "POST",
			credentials: "same-origin",
		});
		await load();
	}

	async function markAll() {
		await fetch("/api/v1/notifications/read-all", { method: "POST", credentials: "same-origin" });
		await load();
	}

	async function loadPreferences() {
		try {
			const res = await fetch("/api/v1/notifications/preferences", {
				credentials: "same-origin",
			});
			if (!res.ok) return;
			const json = (await res.json()) as { data?: { channel: string; enabled: boolean }[] };
			preferences = json.data ?? [];
		} catch {
			// luring: panel preferensi tetap kosong, notifikasi tetap tampil
		}
	}

	async function togglePreference(channel: string, enabled: boolean) {
		const res = await fetch("/api/v1/notifications/preferences", {
			method: "PUT",
			credentials: "same-origin",
			headers: { "content-type": "application/json" },
			body: JSON.stringify({ channel, enabled }),
		});
		if (!res.ok) return;
		preferences = preferences.map((pref) =>
			pref.channel === channel ? { ...pref, enabled } : pref,
		);
	}

	onMount(() => {
		void load();
		void loadPreferences();
	});
</script>

<PageHeader
	title="Notifikasi"
	description="Pemberitahuan dari semua modul yang relevan dengan peran Anda."
	icon="bell"
	crumbs={[{ label: "Beranda", href: home }, { label: "Notifikasi" }]}
>
	{#snippet actions()}
		<Button
			icon="check"
			reason={unreadCount ? null : "Semua sudah dibaca."}
			onclick={() => void markAll()}
		>
			Tandai semua dibaca
		</Button>
	{/snippet}
</PageHeader>

{#if error}
	<div class="mb-4"><Banner tone="danger">{error}</Banner></div>
{/if}

<div class="grid gap-4 lg:grid-cols-[1fr_18rem]">
	<div>
		<Tabs
			tabs={[
				{ key: "unread", label: "Belum dibaca", count: unreadCount },
				{ key: "all", label: "Semua", count: items.length },
			]}
			active={tab}
			onChange={(k) => (tab = k)}
		/>

		{#if loading}
			<p class="py-12 text-center text-sm text-slate-500">Memuat notifikasi…</p>
		{:else if visible.length === 0}
			<EmptyState
				icon="bell"
				title={tab === "unread" ? "Tidak ada notifikasi baru" : "Belum ada notifikasi"}
				description="Anda akan diberi tahu saat ada tugas, tagihan, atau keputusan yang memerlukan perhatian."
			/>
		{:else}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">
				{#each visible as n (n.id)}
					<li class="flex gap-3 p-3 sm:p-4 {n.read_at ? '' : 'bg-teal-50/40'}">
						<span
							class="grid size-9 shrink-0 place-items-center rounded-full {n.kind === 'WARNING'
								? 'bg-rose-50 text-rose-700'
								: n.kind === 'ACTION'
									? 'bg-amber-50 text-amber-800'
									: 'bg-sky-50 text-sky-700'}"
						>
							<Icon name={ICON[n.kind] ?? "info"} size={17} />
						</span>
						<div class="min-w-0 flex-1">
							{#if n.link}
								<a
									href={n.link}
									class="text-sm font-medium text-slate-900 hover:text-teal-800"
									onclick={() => !n.read_at && void markOne(n.id)}
								>
									{n.title}
								</a>
							{:else}
								<p class="text-sm font-medium text-slate-900">{n.title}</p>
							{/if}
							{#if n.body}
								<p class="mt-0.5 text-sm text-slate-600">{n.body}</p>
							{/if}
							<p class="mt-1 text-xs text-slate-500">
								{relative(n.created_at)}{n.read_at ? " · dibaca" : ""}
							</p>
						</div>
						{#if !n.read_at}
							<button
								type="button"
								class="self-start rounded px-2 py-1 text-xs font-medium text-teal-800 hover:bg-teal-50"
								onclick={() => void markOne(n.id)}
							>
								Tandai dibaca
							</button>
						{/if}
					</li>
				{/each}
			</ul>
		{/if}
	</div>

	<aside class="h-fit rounded-lg border border-slate-200 bg-white p-4 text-sm">
		<h2 class="font-semibold text-slate-900">Kanal pemberitahuan</h2>
		<ul class="mt-2 space-y-2">
			{#each preferences as pref (pref.channel)}
				<li>
					<label class="flex min-h-10 items-center justify-between">
						<span>{CHANNEL_LABEL[pref.channel] ?? pref.channel}</span>
						<input
							type="checkbox"
							class="size-4 accent-teal-700"
							checked={pref.enabled}
							onchange={(e) =>
								void togglePreference(pref.channel, (e.currentTarget as HTMLInputElement).checked)}
						/>
					</label>
				</li>
			{:else}
				<li class="text-xs text-slate-500">Preferensi kanal belum tersedia pada server ini.</li>
			{/each}
		</ul>
		<p class="mt-2 text-xs text-slate-500">
			Notifikasi keamanan (masuk dari perangkat baru, perubahan kata sandi) selalu dikirimkan.
		</p>
	</aside>
</div>
