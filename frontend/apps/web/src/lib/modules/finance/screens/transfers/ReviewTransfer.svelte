<script lang="ts">
// The treasurer compares the proof with the bank statement. Accepting records the payment with
// its receipt; a rejection goes back to the family with the reason.
import { session } from "#lib";
import type { ActionPanelProps } from "../../../../app/actions";
import { dateId, rupiah } from "../../../../shared/core/format";
import { enumLabel } from "../../../../shared/core/index";
import { controlClass } from "../../../../shared/ui/form/control";
import MoneyInput from "../../../../shared/ui/form/MoneyInput.svelte";
import { Banner, Button, Dialog } from "../../../../shared/ui/index";
import ProofPicture from "./ProofPicture.svelte";

const { row, onClose, onDone }: ActionPanelProps = $props();

const path = $derived(
	`/api/v1/invoicing/transfers/${encodeURIComponent(String(row.id))}`,
);
const pending = $derived(row.status === "PENDING");
const open = $derived(Number(row.open_minor ?? 0));
const reported = $derived(Number(row.amount_minor ?? 0));
const same = $derived(Number(row.same_proof ?? 0));
// svelte-ignore state_referenced_locally
let amount = $state(Number(row.amount_minor ?? 0));
let rejecting = $state(false);
let reason = $state("");
let busy = $state(false);
let error = $state<string | null>(null);

const problem = $derived(
	rejecting
		? reason.trim()
			? null
			: "Tulis alasannya agar wali tahu apa yang harus diperbaiki."
		: open <= 0
			? "Tagihan ini sudah lunas atau dibatalkan. Tolak bukti ini dengan alasannya."
			: amount <= 0
				? "Isi nominal yang masuk ke rekening."
				: amount > open
					? `Melebihi sisa tagihan ${rupiah(open)}.`
					: null,
);
const facts = $derived<[string, string][]>([
	["Peserta didik", String(row.student_name ?? "")],
	["Tagihan", [row.invoice_title, row.invoice_number].filter(Boolean).join(" · ")],
	["Nominal dilaporkan", rupiah(reported)],
	["Sisa tagihan", rupiah(open)],
	["Ke rekening", String(row.account_label ?? "")],
	["Pengirim", String(row.sender_name ?? "")],
	["Tanggal transfer", dateId(row.paid_on)],
	["Catatan", String(row.note ?? "")],
	...(pending
		? []
		: ([
				["Keputusan", enumLabel(row.status)],
				["Alasan", String(row.review_note ?? "")],
			] as [string, string][])),
]);

async function decide(event: SubmitEvent) {
	event.preventDefault();
	if (busy || !pending) return;
	if (problem) {
		error = problem;
		return;
	}
	busy = true;
	error = null;
	try {
		await session.client.apiWrite(`${path}/review`, {
			method: "POST",
			body: JSON.stringify(
				rejecting
					? { decision: "REJECTED", reason: reason.trim() }
					: { decision: "APPROVED", amount_minor: amount },
			),
		});
		onDone(
			rejecting
				? "Bukti transfer ditolak; pengirimnya sudah dikabari."
				: `Pembayaran ${rupiah(amount)} tercatat. ${open > amount ? `Sisa tagihan ${rupiah(open - amount)}.` : "Tagihan lunas."}`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Keputusan gagal disimpan.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog open size="lg" title={pending ? "Periksa bukti transfer" : "Bukti transfer"} description="Cocokkan dengan mutasi rekening sekolah." {onClose}>
	<form id="review-transfer" onsubmit={decide} novalidate class="grid gap-5 md:grid-cols-2">
		<ProofPicture path={`${path}/proof`} />
		<div class="space-y-4">
			{#if error}<Banner tone="danger">{error}</Banner>{/if}
			{#if same > 0}
				<Banner tone="warning">Berkas yang sama persis sudah dipakai pada {same} laporan transfer lain. Pastikan uangnya memang masuk lagi.</Banner>
			{/if}
			<dl class="space-y-1.5 text-sm">
				{#each facts as [label, value] (label)}
					{#if value}
						<div class="flex justify-between gap-4">
							<dt class="shrink-0 text-slate-600">{label}</dt>
							<dd class="min-w-0 text-right break-words text-slate-900">{value}</dd>
						</div>
					{/if}
				{/each}
			</dl>
			{#if pending}
				<fieldset>
					<legend class="mb-1.5 text-sm font-medium text-slate-800">Keputusan</legend>
					<div class="flex flex-wrap gap-2">
						{#each [[false, "Uang sudah masuk"], [true, "Tolak"]] as const as [value, label] (label)}
							<label class="flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm {rejecting === value ? 'border-teal-600 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700'}">
								<input type="radio" name="review" class="accent-teal-700" checked={rejecting === value} onchange={() => (rejecting = value)} />
								{label}
							</label>
						{/each}
					</div>
				</fieldset>
				{#if rejecting}
					<div>
						<label class="mb-1.5 block text-sm font-medium text-slate-800" for="review-reason">Alasan</label>
						<textarea id="review-reason" class={controlClass} rows="2" maxlength="300" bind:value={reason} placeholder="Misalnya: uang belum masuk ke rekening"></textarea>
					</div>
				{:else if open > 0}
					<div>
						<label class="mb-1.5 block text-sm font-medium text-slate-800" for="review-amount">Nominal yang masuk ke rekening</label>
						<MoneyInput id="review-amount" value={amount || null} onChange={(minor) => (amount = minor ?? 0)} invalid={amount > open} describedBy="review-amount-note" />
						<p id="review-amount-note" class="mt-1 text-xs text-slate-600">Ubah bila berbeda dari yang dilaporkan.</p>
					</div>
				{/if}
				{#if problem && (!rejecting || error)}<p class="text-sm text-slate-700" aria-live="polite">{problem}</p>{/if}
			{/if}
		</div>
	</form>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>{pending ? "Batal" : "Tutup"}</Button>
		{#if pending}
			<Button variant={rejecting ? "danger" : "primary"} loading={busy} reason={problem} onclick={() => (document.getElementById("review-transfer") as HTMLFormElement | null)?.requestSubmit()}>{rejecting ? "Tolak bukti" : "Catat pembayaran"}</Button>
		{/if}
	{/snippet}
</Dialog>
