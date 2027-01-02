<script lang="ts">
// Records a payment at the counter. The balance of the pupil's wallet stands next to the bill, and
// a wallet that falls short can pay part while the rest is paid in cash or another way.
import type { PayToAccount } from "@edutren/api-client";
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { attemptKeys } from "../../../../app/data/attempt";
import { uploadFile } from "../../../../app/data/privateFile";
import { rupiah } from "../../../../shared/core/format";
import { controlClass, controlMonoClass } from "../../../../shared/ui/form/control";
import FileInput from "../../../../shared/ui/form/FileInput.svelte";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import {
	type BillWallet,
	CHANNEL_LABEL,
	type Channel,
	mandateCovers,
	type Payment,
	paymentBody,
	paymentProblem,
	restChannel,
	usesWallet,
	type Way,
	walletPart,
	walletRefusal,
} from "../../billPayment";
import { accountLabel, PROOF_ACCEPT } from "../../transfers";

const { row, onClose, onDone }: ActionPanelProps = $props();

const due = $derived(
	Math.max(0, Number(row.total_minor ?? 0) - Number(row.paid_minor ?? 0)),
);
let channels = $state<Channel[]>(["CASH", "TRANSFER"]);
/** The wallet module is installed here. */
let accounts = $state<PayToAccount[]>([]);
let hasWallets = $state(false);
let wallet = $state<BillWallet | null>(null);
let walletError = $state<string | null>(null);
let loading = $state(true);
// svelte-ignore state_referenced_locally
let form = $state<Payment>({
	way: "CASH",
	total: due,
	fromWallet: 0,
	rest: "CASH",
	reference: "",
	pin: "",
	account: "",
	proof: null,
});
let busy = $state(false);
let error = $state<string | null>(null);

const keyOf = attemptKeys();

const refusal = $derived(walletError ?? walletRefusal(wallet));
const part = $derived(walletPart(form));
const rest = $derived(Math.max(0, form.total - part));
const problem = $derived(loading ? null : paymentProblem(form, due, wallet));
const asksPin = $derived(
	Boolean(wallet?.has_pin) && !(wallet && mandateCovers(wallet, part)),
);
const short = $derived(wallet !== null && part > wallet.balance_minor);
const restWay = $derived(restChannel(form));

const ways = $derived<{ value: Way; label: string }[]>([
	...channels.map((value) => ({ value, label: CHANNEL_LABEL[value] })),
	...(hasWallets
		? [
				{ value: "WALLET" as const, label: "Dompet siswa" },
				{ value: "WALLET_AND" as const, label: "Dompet + tunai" },
			]
		: []),
]);

function pick(way: Way) {
	form.way = way;
	if (way === "WALLET_AND" && wallet)
		form.fromWallet = Math.min(wallet.balance_minor, form.total);
}

function setTotal(minor: number | null) {
	form.total = minor ?? 0;
	if (form.way === "WALLET_AND" && wallet)
		form.fromWallet = Math.min(wallet.balance_minor, form.total);
}

onMount(async () => {
	try {
		const offered = await session.client.getPaymentChannels();
		channels = offered.channels.filter(
			(value): value is Channel => value in CHANNEL_LABEL,
		);
		hasWallets = offered.channels.includes("WALLET");
	} catch {
		// Cash and transfers are always taken; the server refuses anything else.
	}
	try {
		accounts = await session.client.api<PayToAccount[]>(
			"/api/v1/invoicing/payment-accounts/usable",
		);
		form.account = accounts[0]?.id ?? "";
	} catch {
		// The payment can be recorded without naming the account.
	}
	if (hasWallets) {
		try {
			wallet = await session.client.api<BillWallet | null>(
				`/api/v1/invoicing/${encodeURIComponent(String(row.id))}/wallet`,
			);
		} catch (e) {
			walletError = e instanceof Error ? e.message : "Saldo dompet gagal dibaca.";
		}
	}
	loading = false;
});

async function pay(event: SubmitEvent) {
	event.preventDefault();
	if (problem) {
		error = problem;
		return;
	}
	busy = true;
	error = null;
	const body = JSON.stringify(paymentBody(form));
	try {
		await session.client.apiWrite(
			`/api/v1/invoicing/${encodeURIComponent(String(row.id))}/pay`,
			{ method: "POST", body, headers: { "idempotency-key": keyOf(body) } },
		);
		const left = due - form.total;
		onDone(
			`Pembayaran ${rupiah(form.total)} tercatat${part > 0 && rest > 0 ? `: ${rupiah(part)} dari dompet dan ${rupiah(rest)} ${CHANNEL_LABEL[form.rest].toLowerCase()}` : ""}. ${left > 0 ? `Sisa tagihan ${rupiah(left)}.` : "Tagihan lunas."}`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Pembayaran gagal dicatat.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog
	open
	title="Catat pembayaran"
	description={[row.title, row.invoice_number].filter(Boolean).join(" · ")}
	{onClose}
>
	<form id="pay-bill" onsubmit={pay} novalidate class="space-y-4">
		{#if error}<Banner tone="danger">{error}</Banner>{/if}

		<p class="flex items-baseline justify-between gap-3 text-sm text-slate-700">
			Sisa tagihan
			<strong class="text-xl text-slate-900 tabular-nums">{rupiah(due)}</strong>
		</p>

		<div>
			<label class="mb-1.5 block text-sm font-medium text-slate-800" for="pay-total">Nominal dibayar</label>
			<MoneyInput id="pay-total" value={form.total || null} onChange={setTotal} invalid={form.total > due} describedBy="pay-total-note" />
			<p id="pay-total-note" class="mt-1 text-xs {form.total > due ? 'font-medium text-rose-700' : 'text-slate-600'}" aria-live="polite">
				{form.total > due
					? `Melebihi sisa tagihan ${rupiah(due)}.`
					: form.total < due
						? `Dicicil; sisa ${rupiah(due - form.total)} ditagih kemudian.`
						: "Melunasi tagihan ini."}
			</p>
		</div>

		<fieldset>
			<legend class="mb-1.5 text-sm font-medium text-slate-800">Cara bayar</legend>
			<div class="flex flex-wrap gap-2">
				{#each ways as option (option.value)}
					{@const off = usesWallet(option.value) && (loading || refusal !== null)}
					<label
						class="flex min-h-11 items-center gap-2 rounded-md border px-3 text-sm has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-teal-700 {off
							? 'cursor-not-allowed border-slate-200 bg-slate-50 text-slate-500'
							: form.way === option.value
								? 'cursor-pointer border-teal-600 bg-teal-50 text-teal-900'
								: 'cursor-pointer border-slate-300 bg-white text-slate-700'}"
					>
						<input type="radio" name="pay-way" class="accent-teal-700" value={option.value} checked={form.way === option.value} disabled={off} onchange={() => pick(option.value)} />
						{option.label}
					</label>
				{/each}
			</div>
		</fieldset>

		{#if hasWallets}
			<div class="rounded-lg border px-3.5 py-3 text-sm {short ? 'border-rose-200 bg-rose-50' : 'border-slate-200 bg-slate-50'}">
				<p class="flex items-baseline justify-between gap-3 text-slate-700">
					Saldo dompet siswa
					<strong class="text-slate-900 tabular-nums">{loading ? "Memuat…" : wallet ? rupiah(wallet.balance_minor) : "Tidak ada"}</strong>
				</p>
				{#if !loading && refusal}
					<p class="mt-1 text-xs text-slate-600">{refusal}</p>
				{:else if wallet && usesWallet(form.way)}
					<p class="mt-1 flex items-baseline justify-between gap-3 text-slate-700">
						Diambil dari dompet
						<span class="tabular-nums">−{rupiah(part)}</span>
					</p>
					<p class="mt-1 flex items-baseline justify-between gap-3 border-t border-slate-200 pt-1 {short ? 'font-medium text-rose-800' : 'text-slate-700'}" aria-live="polite">
						{short ? "Saldo kurang" : "Saldo setelah dibayar"}
						<strong class="tabular-nums">{rupiah(Math.abs(wallet.balance_minor - part))}</strong>
					</p>
					{#if short && form.way === "WALLET"}
						<div class="mt-2">
							<Button size="sm" onclick={() => pick("WALLET_AND")}>Tutup kekurangannya dengan tunai</Button>
						</div>
					{/if}
				{/if}
			</div>
		{/if}

		{#if form.way === "WALLET_AND"}
			<div class="grid gap-4 sm:grid-cols-2">
				<div>
					<label class="mb-1.5 block text-sm font-medium text-slate-800" for="pay-wallet">Dari dompet</label>
					<MoneyInput id="pay-wallet" value={form.fromWallet || null} onChange={(minor) => (form.fromWallet = minor ?? 0)} invalid={short || form.fromWallet > form.total} />
				</div>
				<div>
					<label class="mb-1.5 block text-sm font-medium text-slate-800" for="pay-rest">Sisanya dibayar dengan</label>
					<select id="pay-rest" class={controlClass} bind:value={form.rest}>
						{#each channels as value (value)}<option {value}>{CHANNEL_LABEL[value]}</option>{/each}
					</select>
					<p class="mt-1 text-sm text-slate-700" aria-live="polite">{CHANNEL_LABEL[form.rest]} <strong class="tabular-nums">{rupiah(rest)}</strong></p>
				</div>
			</div>
		{/if}

		{#if usesWallet(form.way) && wallet}
			{#if asksPin}
				<div>
					<label class="mb-1.5 block text-sm font-medium text-slate-800" for="pay-pin">PIN dompet</label>
					<input id="pay-pin" class={controlMonoClass} type="password" inputmode="numeric" autocomplete="off" maxlength="6" bind:value={form.pin} aria-describedby="pay-pin-note" />
					<p id="pay-pin-note" class="mt-1 text-xs text-slate-600">Diketik pemilik dompet sebagai persetujuan.</p>
				</div>
			{:else if mandateCovers(wallet, part)}
				<p class="text-sm text-slate-700">Tanpa PIN: wali sudah memberi mandat. Sisa batasnya bulan ini {rupiah(wallet.mandate_left_minor ?? 0)}.</p>
			{/if}
		{/if}

		{#if restWay === "TRANSFER" && rest > 0}
			{#if accounts.length > 0}
				<div>
					<label class="mb-1.5 block text-sm font-medium text-slate-800" for="pay-account">Masuk ke rekening</label>
					<select id="pay-account" class={controlClass} bind:value={form.account}>
						{#each accounts as account (account.id)}<option value={account.id}>{accountLabel(account)}</option>{/each}
					</select>
				</div>
			{/if}
			<div>
				<label class="mb-1.5 block text-sm font-medium text-slate-800" for="pay-proof">Bukti transfer</label>
				<FileInput id="pay-proof" value={form.proof} onChange={(ref) => (form.proof = ref)} upload={(file) => uploadFile(file, "PAYMENT_PROOF")} accept={PROOF_ACCEPT} describedBy="pay-proof-note" />
				<p id="pay-proof-note" class="mt-1 text-xs text-slate-600">Wajib untuk transfer. Bukti yang dikirim wali lewat portal diperiksa di Pembayaran Online, tidak perlu dicatat lagi di sini.</p>
			</div>
		{/if}
		{#if restWay && restWay !== "CASH" && rest > 0}
			<div>
				<label class="mb-1.5 block text-sm font-medium text-slate-800" for="pay-reference">Nomor bukti {CHANNEL_LABEL[restWay]} (opsional)</label>
				<input id="pay-reference" class={controlClass} maxlength="120" autocomplete="off" bind:value={form.reference} />
			</div>
		{/if}
		{#if problem && !short && form.total <= due}<p class="text-sm text-slate-700" aria-live="polite">{problem}</p>{/if}
	</form>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>Batal</Button>
		<Button variant="primary" loading={busy} disabled={loading} reason={problem} onclick={() => (document.getElementById("pay-bill") as HTMLFormElement | null)?.requestSubmit()}>Catat pembayaran</Button>
	{/snippet}
</Dialog>
