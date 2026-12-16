<script lang="ts">
	import { db } from "../../data/db.svelte";
	import { createQuery } from "../../state/query.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import WalletPanel from "../../widgets/WalletPanel.svelte";
	import { walletOf } from "./ctx";

	interface Props {
		studentId?: string;
		mode?: "siswa" | "wali";
		home?: string;
	}

	const { studentId = db.persona.studentId, mode = "siswa", home = "/demo/student" }: Props = $props();
	const query = createQuery(() => walletOf(studentId) ?? null);
</script>

<PageHeader title={mode === "wali" ? "Dompet anak" : "Dompet saya"} description="Satu dompet cashless per orang untuk kantin, koperasi/toko, dan pembayaran di semua lembaga yayasan." icon="wallet" crumbs={[{ label: "Beranda", href: home }, { label: "Dompet" }]} />
<QueryView {query} skeleton="cards" emptyTitle="Dompet belum dibuka" emptyDescription="Hubungi bendahara/TU untuk membuka dompet dan menautkan kartu.">
	{#snippet children(wallet)}{#if wallet}{#key wallet.id}<WalletPanel {wallet} {mode} />{/key}{/if}{/snippet}
</QueryView>
