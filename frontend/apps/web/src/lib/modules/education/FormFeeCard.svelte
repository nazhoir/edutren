<script lang="ts">
// The fee of the admission form on the applicant's own page: where to transfer, the proof, and
// what the committee said about it.
import type { OwnApplication } from "@edutren/api-client";
import { session } from "#lib";
import { fileBody } from "../../app/data/privateFile";
import { rupiah } from "../../shared/core/format";
import { Banner } from "../../shared/ui/index";
import TransferForm from "../finance/screens/transfers/TransferForm.svelte";

interface Props {
	application: OwnApplication;
	onSaved: (application: OwnApplication) => void;
}
const { application, onSaved }: Props = $props();

const due = $derived(
	application.fee_status === "UNPAID" || application.fee_status === "REJECTED",
);
</script>

<section class="mt-4 rounded-xl border border-slate-200 bg-white p-5" aria-labelledby="form-fee-title">
	<div class="flex flex-wrap items-baseline justify-between gap-2">
		<h2 id="form-fee-title" class="font-semibold text-slate-900">Biaya formulir</h2>
		<strong class="text-slate-900 tabular-nums">{rupiah(application.form_fee_minor)}</strong>
	</div>
	<div class="mt-3 space-y-4 text-sm text-slate-700">
		{#if application.fee_status === "PAID"}
			<Banner tone="success">Sudah lunas.</Banner>
		{:else if application.fee_status === "PENDING"}
			<Banner tone="info">Bukti transfer Anda sedang diperiksa panitia. Hasilnya tampil di halaman ini.</Banner>
		{/if}
		{#if due}
			{#if application.fee_status === "REJECTED"}
				<Banner tone="warning">Bukti sebelumnya belum diterima: {application.fee_reason}</Banner>
			{/if}
			{#if application.pay_to.length > 0}
				<TransferForm
					whole
					accounts={application.pay_to}
					due={application.form_fee_minor}
					sender={application.guardian_name ?? ""}
					upload={async (file) => session.client.uploadFeeProof(await fileBody(file))}
					send={async ({ account_id, paid_on, sender_name, proof_file_key }) =>
						onSaved(await session.client.sendFormFee({ account_id, paid_on, sender_name, proof_file_key }))}
				/>
			{:else}
				<p>Bayar langsung ke panitia di sekolah. Statusnya berubah di halaman ini setelah panitia mencatatnya.</p>
			{/if}
		{/if}
	</div>
</section>
