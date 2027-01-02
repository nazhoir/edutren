<script lang="ts">
// The fee of an admission form: check the proof an applicant sent, or write down a fee that was
// paid at the school.
import { session } from "#lib";
import type { ActionPanelProps } from "../../../app/actions";
import { uploadFile } from "../../../app/data/privateFile";
import { dateId, rupiah } from "../../../shared/core/format";
import { controlClass } from "../../../shared/ui/form/control";
import FileInput from "../../../shared/ui/form/FileInput.svelte";
import { Banner, Button, Dialog } from "../../../shared/ui/index";
import ProofPicture from "../../finance/screens/transfers/ProofPicture.svelte";
import { PROOF_ACCEPT } from "../../finance/transfers";

const { row, onClose, onDone }: ActionPanelProps = $props();

const path = $derived(
	`/api/v1/students/ppdb-applications/${encodeURIComponent(String(row.id))}`,
);
const fee = $derived(Number(row.form_fee_minor ?? 0));
const settled = $derived(row.fee_status === "PAID");
/** The applicant sent a proof that still waits. */
const pending = $derived(row.fee_status === "PENDING");
type Choice = "CASH" | "TRANSFER" | "PAID" | "REJECTED";
const choices = $derived<[Choice, string][]>(
	pending
		? [
				["PAID", "Uang sudah masuk"],
				["REJECTED", "Tolak"],
			]
		: [
				["CASH", "Tunai"],
				["TRANSFER", "Transfer bank"],
			],
);
// svelte-ignore state_referenced_locally
let choice = $state<Choice>(row.fee_status === "PENDING" ? "PAID" : "CASH");
let proof = $state<string | null>(null);
let reason = $state("");
let busy = $state(false);
let error = $state<string | null>(null);

const problem = $derived(
	choice === "TRANSFER" && !proof
		? "Unggah bukti transfernya."
		: choice === "REJECTED" && !reason.trim()
			? "Tulis alasannya agar pendaftar tahu apa yang harus diperbaiki."
			: null,
);
const facts = $derived<[string, string][]>([
	["Biaya formulir", rupiah(fee)],
	...((pending || settled
		? [
				["Ke rekening", String(row.fee_account_label ?? "")],
				["Pengirim", String(row.fee_sender_name ?? "")],
				["Tanggal bayar", dateId(row.fee_paid_on)],
			]
		: []) as [string, string][]),
]);

async function save(event: SubmitEvent) {
	event.preventDefault();
	if (busy || settled) return;
	if (problem) {
		error = problem;
		return;
	}
	busy = true;
	error = null;
	const rejected = choice === "REJECTED";
	try {
		await session.client.apiWrite(`${path}/fee`, {
			method: "POST",
			body: JSON.stringify(
				pending
					? { decision: choice, ...(rejected ? { reason: reason.trim() } : {}) }
					: {
							decision: "PAID",
							channel: choice,
							...(proof ? { proof_file_key: proof } : {}),
						},
			),
		});
		onDone(
			rejected
				? "Bukti transfer ditolak; pendaftar sudah dikabari."
				: `Biaya formulir ${rupiah(fee)} tercatat lunas.`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Biaya formulir gagal disimpan.";
	} finally {
		busy = false;
	}
}
</script>

<Dialog
	open
	size={pending ? "lg" : "md"}
	title={pending ? "Periksa bukti biaya formulir" : settled ? "Bukti transfer" : "Catat biaya formulir"}
	description={[row.full_name, row.registration_number].filter(Boolean).join(" · ")}
	{onClose}
>
	<form id="form-fee" onsubmit={save} novalidate class={pending ? "grid gap-5 md:grid-cols-2" : "space-y-4"}>
		{#if pending || settled}<ProofPicture path={`${path}/fee-proof`} />{/if}
		<div class="space-y-4">
			{#if error}<Banner tone="danger">{error}</Banner>{/if}
			{#if row.fee_status === "REJECTED"}
				<Banner tone="info">Bukti sebelumnya ditolak: {row.fee_reason}</Banner>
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
			{#if !settled}
				<fieldset>
					<legend class="mb-1.5 text-sm font-medium text-slate-800">{pending ? "Keputusan" : "Dibayar lewat"}</legend>
					<div class="flex flex-wrap gap-2">
						{#each choices as [value, label] (value)}
							<label class="flex min-h-11 cursor-pointer items-center gap-2 rounded-md border px-3 text-sm {choice === value ? 'border-teal-600 bg-teal-50 text-teal-900' : 'border-slate-300 bg-white text-slate-700'}">
								<input type="radio" name="form-fee" class="accent-teal-700" checked={choice === value} onchange={() => (choice = value)} />
								{label}
							</label>
						{/each}
					</div>
				</fieldset>
			{/if}
			{#if choice === "REJECTED"}
				<div>
					<label class="mb-1.5 block text-sm font-medium text-slate-800" for="fee-reason">Alasan</label>
					<textarea id="fee-reason" class={controlClass} rows="2" maxlength="300" bind:value={reason} placeholder="Misalnya: gambar tidak terbaca"></textarea>
				</div>
			{:else if choice === "TRANSFER"}
				<div>
					<label class="mb-1.5 block text-sm font-medium text-slate-800" for="fee-proof">Bukti transfer</label>
					<FileInput id="fee-proof" value={proof} onChange={(ref) => (proof = ref)} upload={(file) => uploadFile(file, "PAYMENT_PROOF")} accept={PROOF_ACCEPT} />
				</div>
			{/if}
		</div>
	</form>
	{#snippet footer()}
		<Button onclick={onClose} disabled={busy}>{settled ? "Tutup" : "Batal"}</Button>
		{#if !settled}
			<Button variant={choice === "REJECTED" ? "danger" : "primary"} loading={busy} reason={problem} onclick={() => (document.getElementById("form-fee") as HTMLFormElement | null)?.requestSubmit()}>{choice === "REJECTED" ? "Tolak bukti" : "Catat lunas"}</Button>
		{/if}
	{/snippet}
</Dialog>
