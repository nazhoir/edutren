<script lang="ts">
// A guardian pays a bill from the wallet of their child. Their account is the consent, so the
// dialog shows the balance before and after and names the amount on the button.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { attemptKeys } from "../../../../app/data/attempt";
import { rupiah } from "../../../../shared/core/format";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import {
	type ChildWallet,
	guardianProblem,
	guardianRefusal,
} from "../../billPayment";

const {
	row,
	onClose,
	onDone,
	base = "/api/v1/portal/invoicing",
}: ActionPanelProps & { base?: string } = $props();

const path = $derived(`${base}/${encodeURIComponent(String(row.id))}`);
const child = $derived(String(row.student_name ?? "anak Anda"));
const due = $derived(
	Math.max(0, Number(row.total_minor ?? 0) - Number(row.paid_minor ?? 0)),
);

let wallet = $state<ChildWallet | null>(null);
let amount = $state(0);
let loading = $state(true);
let unread = $state<string | null>(null);
let busy = $state(false);
let error = $state<string | null>(null);

const keyOf = attemptKeys();

const refusal = $derived(guardianRefusal(wallet, child));
const problem = $derived(guardianProblem(amount, due, wallet, child));
const over = $derived(
	wallet !== null && (amount > due || amount > wallet.balance_minor),
);

async function load() {
	loading = true;
	unread = null;
	try {
		wallet = await session.client.api<ChildWallet | null>(`${path}/wallet`);
		amount = Math.min(due, wallet?.balance_minor ?? 0);
	} catch (e) {
		unread = e instanceof Error ? e.message : "Saldo dompet gagal dibaca.";
	} finally {
		loading = false;
	}
}
onMount(() => void load());

async function pay(event: SubmitEvent) {
	event.preventDefault();
	if (busy || loading) return;
	if (problem) {
		error = problem;
		return;
	}
	busy = true;
	error = null;
	const body = JSON.stringify({ amount_minor: amount });
	try {
		await session.client.apiWrite(`${path}/pay`, {
			method: "POST",
			body,
			headers: { "idempotency-key": keyOf(body) },
		});
		onDone(
			`${rupiah(amount)} dibayar dari dompet ${child}. ${due > amount ? `Sisa tagihan ${rupiah(due - amount)}.` : "Tagihan lunas."}`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Pembayaran gagal dikirim.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog
	open
	title="Bayar dari dompet"
	description={[child, row.title, row.invoice_number].filter(Boolean).join(" · ")}
	{onClose}
>
	{#if loading}
		<LoadingState label="Memuat saldo dompet…" />
	{:else if unread}
		<ErrorState message={unread} onRetry={() => void load()} />
	{:else}
		<form id="pay-from-wallet" onsubmit={pay} novalidate class="space-y-4">
			{#if error}<Banner tone="danger">{error}</Banner>{/if}
			<dl class="space-y-1.5 text-sm text-slate-700">
				<div class="flex items-baseline justify-between gap-3">
					<dt>Sisa tagihan</dt>
					<dd class="text-xl font-semibold text-slate-900 tabular-nums">{rupiah(due)}</dd>
				</div>
				{#if wallet}
					<div class="flex items-baseline justify-between gap-3">
						<dt>Saldo dompet {child}</dt>
						<dd class="font-semibold text-slate-900 tabular-nums">{rupiah(wallet.balance_minor)}</dd>
					</div>
				{/if}
			</dl>
			{#if refusal}
				<Banner tone="info">{refusal}</Banner>
			{:else if wallet}
				<div>
					<label class="mb-1.5 block text-sm font-medium text-slate-800" for="wallet-amount">Nominal dibayar</label>
					<MoneyInput id="wallet-amount" value={amount || null} onChange={(minor) => (amount = minor ?? 0)} invalid={over} describedBy="wallet-amount-note" />
					<p id="wallet-amount-note" class="mt-1 text-xs {over ? 'font-medium text-rose-700' : 'text-slate-600'}" aria-live="polite">
						{problem ??
							(amount < due
								? `Dicicil; sisa tagihan ${rupiah(due - amount)}.`
								: "Melunasi tagihan ini.")}
					</p>
				</div>
				{#if !problem}
					<p class="flex items-baseline justify-between gap-3 border-t border-slate-200 pt-3 text-sm text-slate-700" aria-live="polite">
						Saldo setelah dibayar
						<strong class="text-slate-900 tabular-nums">{rupiah(wallet.balance_minor - amount)}</strong>
					</p>
				{/if}
				<p class="text-xs text-slate-600">Tanpa PIN: akun Anda sebagai wali menjadi persetujuannya. Pembayaran langsung tercatat dan tidak bisa dibatalkan dari sini.</p>
			{/if}
		</form>
	{/if}
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>{refusal ? "Tutup" : "Batal"}</Button>
		{#if !loading && !unread && !refusal}
			<Button variant="primary" loading={busy} reason={problem} onclick={() => (document.getElementById("pay-from-wallet") as HTMLFormElement | null)?.requestSubmit()}>{problem ? "Bayar" : `Bayar ${rupiah(amount)}`}</Button>
		{/if}
	{/snippet}
</Dialog>
