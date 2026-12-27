<script lang="ts">
// The receipts of a bill or of one payment, printed on a letterhead sheet or a paper roll.
import { onMount } from "svelte";
import { session } from "#lib";
import { loadPrintProfile } from "../../../../print/loadProfile";
import PrintSheet from "../../../../print/PrintSheet.svelte";
import { defaultProfile, type PrintProfile } from "../../../../print/profile";
import { dateId, rupiah } from "../../../../shared/core/format";
import { controlClass } from "../../../../shared/ui/form/control";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import type { ActionPanelProps } from "../../../../app/actions";
import {
	isRoll,
	layoutFor,
	type PaymentReceipt,
	type PaymentSummary,
	paperFrom,
	RECEIPT_PAPERS,
	type ReceiptPaper,
} from "../../../../app/invoiceReceipt";
import ReceiptBody from "./ReceiptBody.svelte";

const {
	row,
	onClose,
	base = "/api/v1/invoicing",
}: Pick<ActionPanelProps, "row" | "onClose"> & { base?: string } = $props();

/** The printer stays the same, so the paper is asked for once per device. */
const STORED = "edutren.payment-paper";

let profile = $state<PrintProfile>(defaultProfile());
let paper = $state<ReceiptPaper>("A4");
let payments = $state<PaymentSummary[]>([]);
let selected = $state("");
let receipt = $state<PaymentReceipt | null>(null);
let error = $state<string | null>(null);
let loading = $state(true);
let seq = 0;

async function open(id: string) {
	const turn = ++seq;
	selected = id;
	error = null;
	loading = true;
	try {
		const body = await session.client.apiGet<{ data: PaymentReceipt }>(
			`${base}/receipts`,
			id,
		);
		if (turn === seq) receipt = body.data;
	} catch (e) {
		if (turn !== seq) return;
		receipt = null;
		error = e instanceof Error ? e.message : "Kuitansi gagal dimuat.";
	} finally {
		if (turn === seq) loading = false;
	}
}

/** A payment row opens its own receipt; a bill opens its newest one. */
async function load() {
	if (row.invoice_id) return open(String(row.id));
	error = null;
	loading = true;
	try {
		const body = await session.client.apiList<{ data: PaymentSummary[] }>(
			`${base}/${row.id}/receipts`,
			"",
		);
		payments = body.data;
		if (payments.length) await open(selected || payments[0].id);
	} catch (e) {
		error = e instanceof Error ? e.message : "Kuitansi gagal dimuat.";
	} finally {
		loading = false;
	}
}

function pick(code: ReceiptPaper) {
	paper = code;
	try {
		localStorage.setItem(STORED, code);
	} catch {
		// Private windows refuse storage; the choice then holds for this receipt only.
	}
}

onMount(async () => {
	void load();
	profile = await loadPrintProfile();
	let stored: string | null = null;
	try {
		stored = localStorage.getItem(STORED);
	} catch {
		// The paper of the print settings stays selected.
	}
	paper = paperFrom(stored, profile);
});

const layout = $derived(layoutFor(paper, profile));
</script>

<Dialog
	open
	title={base.includes("/portal/") ? "Unduh kuitansi" : "Cetak kuitansi"}
	description="Untuk menyimpan sebagai PDF, pilih Simpan sebagai PDF di jendela cetak."
	size="lg"
	{onClose}
>
	<div class="space-y-4">
		{#if payments.length > 1}
			<div>
				<label for="receipt-payment" class="mb-1 block text-sm font-medium text-slate-700">Pembayaran</label>
				<select id="receipt-payment" class={controlClass} value={selected} onchange={(event) => void open(event.currentTarget.value)}>
					{#each payments as payment (payment.id)}
						<option value={payment.id}>{dateId(payment.paid_at)} · {rupiah(payment.amount_minor)} · {payment.receipt_number}</option>
					{/each}
				</select>
			</div>
		{/if}
		<fieldset>
			<legend class="mb-1 text-sm font-medium text-slate-700">Kertas</legend>
			<div class="flex flex-wrap gap-x-6">
				{#each RECEIPT_PAPERS as option (option.code)}
					<label class="flex min-h-11 cursor-pointer items-center gap-2 text-sm text-slate-900">
						<input type="radio" name="receipt-paper" class="size-5 cursor-pointer accent-teal-700" checked={paper === option.code} onchange={() => pick(option.code)} />
						{option.label}
					</label>
				{/each}
			</div>
		</fieldset>
		{#if error}
			<Banner tone="danger" title="Kuitansi belum bisa ditampilkan">
				{error}
				{#snippet actions()}<Button onclick={() => void (selected ? open(selected) : load())}>Coba lagi</Button>{/snippet}
			</Banner>
		{:else if loading}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat kuitansi…</p>
		{:else if receipt}
			<PrintSheet {layout} letterhead={!isRoll(paper)} fitHeight={isRoll(paper)} label="Kuitansi {receipt.receipt_number}">
				<ReceiptBody {receipt} {paper} branded={Boolean(layout.letterhead)} />
			</PrintSheet>
		{:else}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Belum ada pembayaran untuk tagihan ini.</p>
		{/if}
	</div>
	{#snippet footer()}
		<Button onclick={onClose}>Tutup</Button>
		{#if receipt && !loading}<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak atau simpan PDF</Button>{/if}
	{/snippet}
</Dialog>
