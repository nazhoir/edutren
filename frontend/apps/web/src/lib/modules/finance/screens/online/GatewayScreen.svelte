<script lang="ts">
// Connecting Midtrans, Xendit, and DOKU, and choosing the ways to pay. All three may be connected
// at once.
import { onMount } from "svelte";
import { session } from "#lib";
import { dateTimeId } from "../../../../shared/core/format";
import { Banner, Button, confirmDialog, PageHeader, StatusBadge } from "../../../../shared/ui/index";
import { errorCode, errorText } from "../../../services/google-workspace/api";
import { type GatewaySettings, PROVIDER_GUIDE, type ProviderStatus } from "../../online";
import ChannelSettings from "./ChannelSettings.svelte";
import ConnectProvider from "./ConnectProvider.svelte";
import CopyText from "./CopyText.svelte";

const { code }: { code: string; viewKey: string } = $props();
const canWrite = $derived(
	!session.viewOnly(code) &&
		(session.isSuperadmin || session.permissions.length === 0 || session.permissions.includes("FINANCE_WRITE")),
);

let settings = $state.raw<GatewaySettings | null>(null);
let unread = $state<string | null>(null);
let notice = $state<string | null>(null);
let error = $state<string | null>(null);
let connecting = $state.raw<ProviderStatus | null>(null);
let busy = $state<string | null>(null);

const connections = $derived(
	settings?.providers.flatMap(({ connection }) => (connection ? [connection] : [])) ?? [],
);
const anyOn = $derived(settings?.channels.some(({ provider }) => provider) ?? false);
const onlyTest = $derived(connections.length > 0 && connections.every(({ mode }) => mode === "TEST"));

async function load() {
	unread = null;
	try {
		settings = await session.client.api<GatewaySettings>("/api/v1/invoicing/gateways");
	} catch (e) {
		unread = errorText(e, "Pengaturan payment gateway gagal dimuat.");
	}
}
onMount(() => void load());

/** Runs one change of a provider and shows what the server answers. */
async function change(target: ProviderStatus, action: "check" | "disconnect", body: object, done: string) {
	busy = `${target.provider}/${action}`;
	error = null;
	notice = null;
	try {
		const { data } = await session.client.apiWrite<GatewaySettings>(
			`/api/v1/invoicing/gateways/${target.provider.toLowerCase()}/${action}`,
			{ method: "POST", body: JSON.stringify(body) },
		);
		settings = data;
		notice = done;
	} finally {
		busy = null;
	}
}

async function check(target: ProviderStatus) {
	try {
		await change(target, "check", {}, `Koneksi ${target.label} berjalan normal.`);
	} catch (e) {
		error = errorText(e, "Koneksi gagal diperiksa.");
		await load();
	}
}

async function disconnect(target: ProviderStatus, force = false): Promise<void> {
	if (!force) {
		const accepted = await confirmDialog({
			title: `Putuskan ${target.label}?`,
			message: `Kuncinya dihapus dari server ini dan kanal yang lewat ${target.label} dimatikan. Pembayaran yang sudah tercatat tetap ada.`,
			confirmLabel: "Putuskan",
			tone: "danger",
		});
		if (!accepted) return;
	}
	try {
		await change(target, "disconnect", force ? { force } : {}, `${target.label} diputuskan.`);
	} catch (e) {
		if (errorCode(e) === "GATEWAY_PAYMENTS_OPEN" && !force) {
			const accepted = await confirmDialog({
				title: "Masih ada pembayaran berjalan",
				message: errorText(e, ""),
				confirmLabel: "Tetap putuskan",
				tone: "danger",
			});
			if (accepted) await disconnect(target, true);
			return;
		}
		error = errorText(e, "Koneksi gagal diputuskan.");
	}
}
</script>

<div class="space-y-4">
	<PageHeader title="Payment gateway" description="Hubungkan akun Midtrans, Xendit, atau DOKU milik sekolah, lalu pilih kanal yang dipakai. Ketiganya boleh dipakai bersamaan." icon="credit-card" />
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}
	{#if unread}
		<Banner tone="danger" title="Halaman gagal dimuat">{unread}{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}</Banner>
	{:else if !settings}
		<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat payment gateway…</p>
	{:else}
		{#if settings.from_foundation.length > 0}
			<Banner tone="info">Lembaga ini memakai pembayaran online Yayasan: {settings.from_foundation.map(({ group, label }) => (group === "VA" ? `VA ${label}` : label)).join(", ")}. Bila Anda menghubungkan penyedia sendiri, kanal Yayasan tidak dipakai lagi di sini.</Banner>
		{:else if connections.length === 0}
			<Banner tone="info">Belum ada penyedia yang terhubung, jadi wali membayar lewat transfer ke rekening sekolah. Daftar dulu sebagai merchant di salah satu penyedia, lalu hubungkan kuncinya di sini.</Banner>
		{:else if !anyOn}
			<Banner tone="warning">Penyedia sudah terhubung, tetapi belum ada kanal yang dinyalakan. Pilih kanalnya di bawah agar wali bisa membayar online.</Banner>
		{:else if onlyTest}
			<Banner tone="warning">Semua penyedia masih uji coba, jadi wali belum melihat "Bayar online". Coba dengan "Buat tautan bayar online" pada sebuah tagihan, lalu ganti ke kunci sungguhan.</Banner>
		{/if}
		{#if connections.length > 0 && connections.every(({ notify_url }) => !notify_url)}
			<Banner tone="warning">Server ini belum punya alamat publik https, jadi penyedia tidak bisa memberi kabar. Pembayaran tetap tercatat, tetapi baru setelah statusnya diperiksa berkala, paling lama sekitar 40 menit.</Banner>
		{/if}

		<ul class="grid gap-4 lg:grid-cols-3">
			{#each settings.providers as target (target.provider)}
				{@const connection = target.connection}
				<li class="flex min-w-0 flex-col rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-center gap-2">
						<h2 class="mr-auto text-base font-semibold text-slate-900">{target.label}</h2>
						{#if !connection}<StatusBadge value="NONE" tone="neutral" label="Belum terhubung" />
						{:else if connection.status === "ERROR"}<StatusBadge value="ERROR" tone="danger" label="Bermasalah" />
						{:else if connection.mode === "TEST"}<StatusBadge value="TEST" tone="warning" label="Uji coba" />
						{:else}<StatusBadge value="ACTIVE" tone="success" label="Terhubung" />{/if}
					</div>
					{#if connection}
						{#if connection.last_error}<p class="mt-2 text-sm text-rose-700">{connection.last_error}</p>{/if}
						<dl class="mt-3 space-y-1.5 text-sm">
							<div class="flex justify-between gap-3"><dt class="text-slate-600">Kunci</dt><dd class="font-mono text-slate-900">{connection.key_hint}</dd></div>
							<div class="flex justify-between gap-3"><dt class="text-slate-600">Diperiksa</dt><dd class="text-right text-slate-900">{dateTimeId(connection.checked_at)}</dd></div>
							<div class="flex justify-between gap-3"><dt class="text-slate-600">Kabar terakhir</dt><dd class="text-right text-slate-900">{connection.notified_at ? dateTimeId(connection.notified_at) : "Belum pernah"}</dd></div>
							{#if connection.open_payments > 0}<div class="flex justify-between gap-3"><dt class="text-slate-600">Menunggu dibayar</dt><dd class="text-slate-900 tabular-nums">{connection.open_payments}</dd></div>{/if}
						</dl>
						{#if connection.notify_url}
							<details class="mt-3 text-sm" open={target.provider === "XENDIT" && !connection.notified_at}>
								<summary class="min-h-11 cursor-pointer py-2.5 font-medium text-teal-800">Alamat notifikasi</summary>
								<p class="mb-2 text-slate-700">{PROVIDER_GUIDE[target.provider].notify}</p>
								<CopyText text={connection.notify_url} label="Salin alamat" />
							</details>
						{/if}
						{#if canWrite}
							<div class="mt-auto flex flex-wrap gap-2 pt-4">
								<Button size="sm" icon="refresh" loading={busy === `${target.provider}/check`} onclick={() => void check(target)}>Periksa</Button>
								<Button size="sm" icon="key" onclick={() => (connecting = target)}>Ganti kunci</Button>
								<Button size="sm" variant="danger" loading={busy === `${target.provider}/disconnect`} onclick={() => void disconnect(target)}>Putuskan</Button>
							</div>
						{/if}
					{:else if canWrite}
						<div class="mt-4"><Button icon="link" onclick={() => (connecting = target)}>Hubungkan</Button></div>
					{/if}
				</li>
			{/each}
		</ul>

		{#if connections.length > 0}
			<ChannelSettings {settings} {canWrite} onSaved={(next) => { settings = next; notice = "Kanal pembayaran disimpan."; }} />
		{/if}
		<p class="text-sm text-slate-600">Biaya layanan penyedia dipotong oleh penyedia sesuai perjanjian sekolah dan tidak dihitung di sini.</p>
	{/if}
</div>

{#if connecting}
	{@const target = connecting}
	<ConnectProvider
		{target}
		onClose={() => (connecting = null)}
		onSaved={(next) => {
			notice = `${target.label} terhubung.`;
			settings = next;
			connecting = null;
		}}
	/>
{/if}
