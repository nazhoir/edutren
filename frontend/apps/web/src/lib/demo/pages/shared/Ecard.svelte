<script lang="ts">
	// Kartu digital (e-card) untuk guru/siswa: depan-belakang, QR presensi/dompet, status kartu, laporkan hilang.
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import IdCard from "../../ui/IdCard.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";

	interface Props {
		holderId: string;
		home: string;
		role: string;
		idLabel: string;
	}

	const { holderId, home, role, idLabel }: Props = $props();
	let side = $state<"front" | "back">("front");
	const query = createQuery(() => db.where("mod_id_cards", (c) => c.person_id === holderId).sort((a, b) => Number(b.card_version) - Number(a.card_version)));
</script>

<PageHeader title="Kartu digital" description="Tunjukkan QR untuk presensi, perpustakaan, kantin, dan ujian." icon="id-card" crumbs={[{ label: "Beranda", href: home }, { label: "Kartu digital" }]} />

<QueryView {query} skeleton="cards" emptyTitle="Belum ada kartu" emptyDescription="Kartu diterbitkan Tata Usaha; hubungi TU bila belum menerima.">
	{#snippet children(cards)}
		{@const card = cards[0]!}
		<div class="flex flex-col items-center gap-4">
			{#if card.status !== "ACTIVE"}<Banner tone="warning">Kartu versi {card.card_version} berstatus {card.status === "REVOKED" ? "dicabut" : "kedaluwarsa"}. Hubungi TU untuk cetak ulang.</Banner>{/if}
			<button type="button" class="rounded-xl focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-teal-700" onclick={() => (side = side === "front" ? "back" : "front")} aria-label="Balik kartu">
				<IdCard name={String(card.holder_name)} {role} idNumber={idLabel} {side} validUntil={card.valid_until} qr={String(card.qr_payload)} status={String(card.status)} />
			</button>
			<p class="text-xs text-slate-500">Ketuk kartu untuk membalik · versi {card.card_version} · berlaku sampai {dateId(card.valid_until)}</p>
			<div class="flex gap-2">
				<Button icon="rotate" onclick={() => (side = side === "front" ? "back" : "front")}>Balik</Button>
				<Button variant="danger" icon="alert" reason={card.status !== "ACTIVE" ? "Kartu sudah tidak aktif." : null} onclick={() => perform(() => db.update("mod_id_cards", card.id, { status: "REVOKED" }), { success: "Kartu diblokir; dompet tidak dapat dipakai dengan kartu ini.", successTone: "warning" })}>Laporkan hilang</Button>
			</div>
			<p class="max-w-md text-center text-xs text-slate-500">{demo.terms.student === "Santri" ? "Santri" : "Pemilik"} tetap dapat memakai QR di aplikasi bila kartu fisik tertinggal.</p>
		</div>
	{/snippet}
</QueryView>
