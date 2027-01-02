<script lang="ts">
// The treasurer makes a payment page for one bill and sends its link to the family.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { viewHref } from "../../../../app/viewSlugs";
import { dateTimeId, rupiah } from "../../../../shared/core/format";
import { enumLabel } from "../../../../shared/core/labels";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import { type Charge, type OnlineChannel, onlineProblem } from "../../online";
import CopyText from "./CopyText.svelte";
import MethodPicker from "./MethodPicker.svelte";

const { row, onClose, onDone }: ActionPanelProps = $props();

const due = $derived(
	Math.max(0, Number(row.total_minor ?? 0) - Number(row.paid_minor ?? 0)),
);
let channels = $state.raw<OnlineChannel[] | null>(null);
let unread = $state<string | null>(null);
// svelte-ignore state_referenced_locally
let amount = $state(due);
let method = $state("");
let busy = $state(false);
let error = $state<string | null>(null);
let charge = $state.raw<Charge | null>(null);

const problem = $derived(onlineProblem(amount, due, method));
const test = $derived(channels?.find((channel) => channel.method === method)?.test);

async function load() {
	unread = null;
	try {
		channels = await session.client.api<OnlineChannel[]>("/api/v1/invoicing/online-channels");
		if (channels.length === 1) method = channels[0]?.method ?? "";
	} catch (e) {
		unread = e instanceof Error ? e.message : "Kanal pembayaran gagal dibaca.";
	}
}
onMount(() => void load());

async function make(event: SubmitEvent) {
	event.preventDefault();
	if (busy) return;
	if (problem) {
		error = problem;
		return;
	}
	busy = true;
	error = null;
	try {
		const { data: made } = await session.client.apiWrite<Charge>(
			`/api/v1/invoicing/${encodeURIComponent(String(row.id))}/gateway-charge`,
			{ method: "POST", body: JSON.stringify({ method, amount_minor: amount }) },
		);
		if (made.status === "PAID")
			onDone(`Pembayaran ${rupiah(made.amount_minor)} sebelumnya ternyata sudah masuk dan sudah dicatat.`);
		else charge = made;
	} catch (e) {
		error = e instanceof Error ? e.message : "Tautan pembayaran gagal dibuat.";
	} finally {
		busy = false;
	}
}

const close = () =>
	charge ? onDone("Tautan pembayaran dibuat. Tagihan berubah sendiri setelah dibayar.") : onClose();
</script>

<Dialog
	open
	title="Buat tautan bayar online"
	description={[row.title, row.invoice_number].filter(Boolean).join(" · ")}
	onClose={close}
>
	{#if unread}
		<ErrorState message={unread} onRetry={() => void load()} />
	{:else if !channels}
		<LoadingState label="Memuat kanal pembayaran…" />
	{:else if channels.length === 0}
		<Banner tone="info">
			Belum ada kanal pembayaran online yang menyala. Hubungkan Midtrans, Xendit, atau DOKU lalu nyalakan kanalnya.
			{#snippet actions()}<Button href={viewHref("payments", "gateway")}>Buka Payment gateway</Button>{/snippet}
		</Banner>
	{:else}
		<div class="space-y-4">
			{#if error}<Banner tone="danger">{error}</Banner>{/if}
			{#if test}<Banner tone="warning">Kanal ini masih uji coba. Uangnya tidak sungguhan, tetapi pembayarannya tetap tercatat di tagihan, jadi pakai tagihan percobaan.</Banner>{/if}
			{#if charge?.payment_url}
				<p class="text-sm text-slate-700">{rupiah(charge.amount_minor)} lewat {enumLabel(charge.method ?? charge.channel)}{charge.expires_at ? `, berlaku sampai ${dateTimeId(charge.expires_at)}` : ""}. Kirim tautan ini ke wali.</p>
				<CopyText text={charge.payment_url} label="Salin tautan" />
				<a class="inline-flex min-h-11 items-center text-sm font-medium text-teal-800 underline underline-offset-2" href={charge.payment_url} target="_blank" rel="noopener noreferrer">Lihat halaman pembayarannya</a>
			{:else}
				<form id="payment-link" onsubmit={make} novalidate>
					<MethodPicker {channels} {due} bind:amount bind:method />
				</form>
			{/if}
		</div>
	{/if}
	{#snippet footer()}
		<Button onclick={close} disabled={busy}>{charge ? "Selesai" : "Tutup"}</Button>
		{#if channels?.length && !charge}
			<Button variant="primary" loading={busy} reason={problem} onclick={() => (document.getElementById("payment-link") as HTMLFormElement | null)?.requestSubmit()}>Buat tautan</Button>
		{/if}
	{/snippet}
</Dialog>
