<script lang="ts">
// What each institution received and gave out for the shared wallets in one month (K-108).
import { ErrorState, LoadingState } from "@edutren/ui";
import { session } from "#lib";
import { rupiah } from "../../../shared/core/format";
import {
	controlClass,
	fieldLabelTextClass,
} from "../../../shared/ui/form/control";
import { EmptyState, PageHeader, stackTable } from "../../../shared/ui/index";

const { code: _code }: { code: string; viewKey: string } = $props();

interface Recap {
	month: string;
	balance_minor: number;
	wallet_count: number;
	rows: {
		institution_id: string | null;
		institution_name: string | null;
		topup_minor: number;
		spent_minor: number;
		refund_minor: number;
		difference_minor: number;
	}[];
}

/** Empty until the server says which month it is in Indonesia. */
let month = $state("");
let recap = $state<Recap | null>(null);
let error = $state<string | null>(null);
let seq = 0;

async function load(asked: string) {
	const mine = ++seq;
	error = null;
	try {
		const found = await session.client.api<Recap>(
			`/wallet/recap${asked ? `?month=${encodeURIComponent(asked)}` : ""}`,
		);
		if (mine !== seq) return;
		recap = found;
		month = found.month;
	} catch (e) {
		if (mine === seq)
			error = e instanceof Error ? e.message : "Rekap gagal dimuat.";
	}
}
$effect(() => {
	void load("");
});

const COLUMNS = [
	["topup_minor", "Isi saldo diterima"],
	["spent_minor", "Dipakai"],
	["refund_minor", "Dikembalikan"],
	["difference_minor", "Selisih"],
] as const;
/** Institutions are only settled among each other when more than one is on the list. */
const shared = $derived((recap?.rows.length ?? 0) > 1);
</script>

<div class="space-y-4">
	<PageHeader
		title="Rekap antarlembaga"
		description="Saldo bisa diisi di satu lembaga dan dipakai di lembaga lain. Selisihnya dipakai untuk saling menyetor antarlembaga."
		icon="chart"
	/>

	<div class="max-w-56">
		<label for="recap-month" class="{fieldLabelTextClass} text-sm">Bulan</label>
		<input id="recap-month" type="month" class={controlClass} value={month} onchange={(event) => event.currentTarget.value && void load(event.currentTarget.value)} />
	</div>

	{#if error}
		<ErrorState message={error} onRetry={() => void load(month)} />
	{:else if !recap}
		<LoadingState label="Memuat rekap…" />
	{:else}
		<p class="text-sm text-slate-700">
			Saldo {recap.wallet_count} dompet saat ini, termasuk tabungan: <strong class="font-semibold text-slate-900 tabular-nums">{rupiah(recap.balance_minor)}</strong>
		</p>
		{#if recap.rows.length === 0}
			<EmptyState icon="wallet" title="Belum ada transaksi bulan ini" description="Isi saldo dan belanja dari dompet akan dihitung di sini." />
		{:else}
			<div class="overflow-x-auto rounded-lg border border-slate-200 bg-white">
				<table {@attach stackTable} class="min-w-full divide-y divide-slate-200 text-sm">
					<thead class="bg-slate-50 text-xs font-semibold text-slate-600">
						<tr>
							<th scope="col" class="px-4 py-3 text-left">Lembaga</th>
							{#each COLUMNS as [key, label] (key)}<th scope="col" class="px-4 py-3 text-right">{label}</th>{/each}
						</tr>
					</thead>
					<tbody class="divide-y divide-slate-100">
						{#each recap.rows as row (row.institution_id)}
							<tr>
								<th scope="row" class="px-4 py-2.5 text-left font-medium text-slate-900">{row.institution_name ?? "Kantor Yayasan"}</th>
								{#each COLUMNS as [key] (key)}<td class="px-4 py-2.5 text-right whitespace-nowrap text-slate-800 tabular-nums">{rupiah(row[key])}</td>{/each}
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
			<p class="text-sm text-slate-600">
				{shared
					? "Selisih lebih dari nol berarti lembaga itu memegang uang yang dipakai di lembaga lain. Selisih kurang dari nol berarti lembaga itu menunggu setoran."
					: "Selisih lebih dari nol adalah uang yang diterima lembaga ini dan belum dipakai di sini. Selisih kurang dari nol berarti saldo yang diisi di lembaga lain dipakai di sini."}
			</p>
		{/if}
	{/if}
</div>
