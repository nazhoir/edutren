<script lang="ts">
// A family pays a bill through the school's payment provider. What an earlier visit started is
// looked up first, so nobody pays twice.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { dateTimeId, rupiah } from "../../../../shared/core/format";
import { enumLabel } from "../../../../shared/core/labels";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import { type Charge, isOpen, type OnlineChannel, onlineProblem } from "../../online";
import MethodPicker from "./MethodPicker.svelte";

const {
	row,
	onClose,
	onDone,
	base = "/api/v1/portal/invoicing",
}: ActionPanelProps & { base?: string } = $props();

const path = $derived(`${base}/${encodeURIComponent(String(row.id))}/gateway-charge`);
const due = $derived(
	Math.max(0, Number(row.total_minor ?? 0) - Number(row.paid_minor ?? 0)),
);

let channels = $state.raw<OnlineChannel[]>([]);
let current = $state.raw<Charge | null>(null);
let choosing = $state(false);
// svelte-ignore state_referenced_locally
let amount = $state(due);
let method = $state("");
let loading = $state(true);
let unread = $state<string | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);
let note = $state<string | null>(null);

const problem = $derived(onlineProblem(amount, due, method));
const running = $derived(!choosing && isOpen(current) ? current : null);

/** The newest payment of this bill, as the provider sees it now. */
async function look(): Promise<boolean> {
	const { data: found } = await session.client.apiWrite<Charge | null>(
		`${path}/check`,
		{ method: "POST" },
	);
	current = found;
	if (found?.status !== "PAID") return false;
	onDone(`Pembayaran ${rupiah(found.amount_minor)} sudah diterima. Kuitansinya bisa diunduh.`);
	return true;
}

async function load() {
	loading = true;
	unread = null;
	try {
		channels = await session.client.api<OnlineChannel[]>(`${base}/online-channels`);
		if (channels.length === 1) method = channels[0]?.method ?? "";
		if (row.online_status === "PENDING" && (await look())) return;
	} catch (e) {
		unread = e instanceof Error ? e.message : "Cara bayar online gagal dibaca.";
	} finally {
		loading = false;
	}
}
onMount(() => void load());

async function recheck() {
	busy = true;
	error = null;
	note = null;
	try {
		if (!(await look()))
			note = "Pembayarannya belum masuk. Bila Anda baru saja membayar, tunggu satu atau dua menit lalu periksa lagi.";
	} catch (e) {
		error = e instanceof Error ? e.message : "Status pembayaran gagal diperiksa.";
	} finally {
		busy = false;
	}
}

async function start(event: SubmitEvent) {
	event.preventDefault();
	if (busy) return;
	if (problem) {
		error = problem;
		return;
	}
	busy = true;
	error = null;
	try {
		const { data: charge } = await session.client.apiWrite<Charge>(path, {
			method: "POST",
			body: JSON.stringify({ method, amount_minor: amount }),
		});
		if (charge.status === "PAID") {
			onDone(`Pembayaran ${rupiah(charge.amount_minor)} sebelumnya ternyata sudah masuk.`);
			return;
		}
		current = charge;
		choosing = false;
		if (charge.payment_url) window.location.assign(charge.payment_url);
	} catch (e) {
		error = e instanceof Error ? e.message : "Halaman pembayaran gagal dibuat.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog
	open
	title="Bayar online"
	description={[row.student_name, row.title, row.invoice_number].filter(Boolean).join(" · ")}
	{onClose}
>
	{#if loading}
		<LoadingState label="Memeriksa pembayaran…" />
	{:else if unread}
		<ErrorState message={unread} onRetry={() => void load()} />
	{:else}
		<div class="space-y-4">
			{#if error}<Banner tone="danger">{error}</Banner>{/if}
			{#if note}<Banner tone="info">{note}</Banner>{/if}
			{#if running}
				<p class="flex items-baseline justify-between gap-3 text-sm text-slate-700">
					Menunggu pembayaran
					<strong class="text-xl text-slate-900 tabular-nums">{rupiah(running.amount_minor)}</strong>
				</p>
				<p class="text-sm text-slate-700">
					Lewat {enumLabel(running.method ?? running.channel)}{running.expires_at ? `, berlaku sampai ${dateTimeId(running.expires_at)}` : ""}. Tagihan berubah lunas sendiri setelah uangnya masuk.
				</p>
				<div class="flex flex-wrap gap-2">
					<Button variant="primary" icon="external-link" href={running.payment_url ?? undefined}>Buka halaman pembayaran</Button>
					<Button icon="refresh" loading={busy} onclick={() => void recheck()}>Saya sudah bayar</Button>
					{#if channels.length > 0}<Button variant="ghost" onclick={() => (choosing = true)}>Ganti cara bayar</Button>{/if}
				</div>
			{:else if current?.status === "UNAPPLIED"}
				<Banner tone="warning">Uang {rupiah(current.amount_minor)} sudah masuk, tetapi belum tercatat di tagihan ini. Bagian keuangan sudah diberi tahu, jadi jangan membayar lagi.</Banner>
			{:else if channels.length === 0}
				<Banner tone="info">Pembayaran online sedang tidak tersedia. Bayar lewat transfer, atau hubungi bagian keuangan.</Banner>
			{:else}
				<form id="pay-online" onsubmit={start} novalidate>
					<MethodPicker {channels} {due} bind:amount bind:method />
				</form>
				<p class="text-xs text-slate-600">Anda akan dibawa ke halaman penyedia pembayaran sekolah. Halaman itu berlaku 24 jam.</p>
			{/if}
		</div>
	{/if}
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Tutup</Button>
		{#if !loading && !unread && !running && current?.status !== "UNAPPLIED" && channels.length > 0}
			<Button variant="primary" loading={busy} reason={problem} onclick={() => (document.getElementById("pay-online") as HTMLFormElement | null)?.requestSubmit()}>{problem ? "Lanjut bayar" : `Lanjut bayar ${rupiah(amount)}`}</Button>
		{/if}
	{/snippet}
</Dialog>
