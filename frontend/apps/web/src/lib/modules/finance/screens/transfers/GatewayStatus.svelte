<script lang="ts">
// How families pay from home: always by transfer to the accounts below, and online as soon as the
// school has connected a provider.
import { onMount } from "svelte";
import { session } from "#lib";
import type { Row } from "../../../../shared/core/index";
import { Banner } from "../../../../shared/ui/index";
import type { OnlineChannel } from "../../online";

const { rows }: { rows: Row[] } = $props();

/** `null` while it is unknown, e.g. without permission to read it. */
let online = $state<number | null>(null);
const shown = $derived(rows.filter((row) => row.is_active).length);

onMount(async () => {
	try {
		const channels = await session.client.api<OnlineChannel[]>(
			"/api/v1/invoicing/online-channels",
		);
		online = channels.filter(({ test }) => !test).length;
	} catch {
		// The list below still works; only the status of the provider is missing.
	}
});
</script>

<section class="rounded-lg border border-slate-200 bg-white p-4 text-sm text-slate-700" aria-labelledby="gateway-status">
	<h2 id="gateway-status" class="font-semibold text-slate-900">Cara wali membayar dari rumah</h2>
	<ol class="mt-2 list-decimal space-y-1 pl-5">
		<li>Sekolah menambahkan rekening di halaman ini.</li>
		<li>Wali atau peserta didik membuka tagihannya, menekan <strong>Bayar lewat transfer</strong>, lalu mengunggah bukti transfer.</li>
		<li>Bendahara memeriksanya di <a class="font-medium text-teal-800 underline" href="/modules/payments/transfers">Konfirmasi transfer</a>. Setelah diterima, pembayaran dan kuitansinya tercatat.</li>
	</ol>
	{#if online !== null}
		<p class="mt-3 border-t border-slate-200 pt-3">
			{#if online > 0}
				<strong class="text-slate-900">Pembayaran online menyala dengan {online} kanal.</strong> Pembayarannya tercatat sendiri tanpa bukti transfer.
			{:else}
				<strong class="text-slate-900">Pembayaran online belum menyala.</strong> Wali memakai rekening di bawah ini.
			{/if}
			<a class="font-medium text-teal-800 underline" href="/modules/payments/gateway">Atur payment gateway</a>
		</p>
	{/if}
</section>
{#if rows.length > 0 && shown === 0}
	<div class="mt-3"><Banner tone="warning">Semua rekening sedang disembunyikan, jadi rekening ini tidak tampil ke wali.</Banner></div>
{/if}
