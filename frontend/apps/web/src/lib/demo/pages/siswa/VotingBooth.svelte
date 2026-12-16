<script lang="ts">
	// Bilik suara: kandidat → konfirmasi → suara anonim tercatat, DPT ditandai (sekali); hasil setelah diumumkan.
	import { dateTimeId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Avatar from "../../ui/Avatar.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import ElectionResults from "../../widgets/ElectionResults.svelte";

	interface Props {
		id: string;
	}

	const { id }: Props = $props();
	const CANDIDATES = [
		{ ref: "Paslon 1 — Fikri & Alya", vision: "Sekolah hijau dan ramah teman: program bank sampah dan pojok baca.", names: ["Fikri Hakim", "Alya Permata"] },
		{ ref: "Paslon 2 — Raka & Najwa", vision: "OSIS terbuka: forum aspirasi bulanan dan laporan kegiatan daring.", names: ["Raka Pratama", "Najwa Aulia"] },
		{ ref: "Paslon 3 — Daffa & Syifa", vision: "Prestasi untuk semua: klub minat dan pendampingan lomba.", names: ["Daffa Ramadhan", "Syifa Lestari"] },
	];
	let choice = $state<string | null>(null);
	let confirm = $state(false);
	const query = createQuery(() => {
		const e = db.get("saf_evote_elections", id);
		if (!e || e.status === "DRAFT") throw new ApiError(404, "NOT_FOUND", "Pemilihan tidak ditemukan atau belum dibuka.");
		return e;
	});
	const roll = $derived(db.first("saf_evote_voter_roll", (v) => v.election_id === id && v.student_id === db.persona.studentId));

	async function cast() {
		confirm = false;
		await perform(() => {
			const r = db.first("saf_evote_voter_roll", (v) => v.election_id === id && v.student_id === db.persona.studentId);
			if (!r) throw new Error("NOT_IN_VOTER_ROLL|Anda tidak terdaftar di DPT pemilihan ini.");
			if (r.has_voted) throw new Error("ALREADY_VOTED|Anda sudah memberikan suara.");
			db.insert("saf_evote_ballots", { election_id: id, candidate_ref: choice, cast_at: new Date().toISOString() });
			return db.update("saf_evote_voter_roll", r.id, { has_voted: true });
		}, { success: "Suara Anda tercatat. Terima kasih telah memilih!" });
	}
</script>

<QueryView {query} skeleton="cards">
	{#snippet children(e)}
		<PageHeader title={String(e.title)} description="{dateTimeId(e.starts_at)} – {dateTimeId(e.ends_at)}" icon="vote" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "E-Vote", href: "/demo/student/evote" }, { label: String(e.title) }]} />
		{#if e.status === "OPEN" && roll && !roll.has_voted}
			<Banner tone="info">Pilih satu pasangan calon, lalu konfirmasi. Suara tidak dapat diubah dan tidak tersimpan bersama identitas Anda.</Banner>
			<ul class="mt-4 grid gap-3 md:grid-cols-3">
				{#each CANDIDATES as c, i (c.ref)}
					<li>
						<label class="flex h-full cursor-pointer flex-col rounded-xl border-2 bg-white p-4 {choice === c.ref ? 'border-teal-600 ring-2 ring-teal-200' : 'border-slate-200'}">
							<input type="radio" name="cand" class="sr-only" checked={choice === c.ref} onchange={() => (choice = c.ref)} />
							<span class="text-xs font-semibold text-teal-800">Nomor urut {i + 1}</span>
							<span class="mt-2 flex -space-x-2">{#each c.names as n}<Avatar name={n} size="lg" />{/each}</span>
							<span class="mt-3 font-semibold">{c.names.join(" & ")}</span>
							<span class="mt-1 flex-1 text-sm text-slate-600">{c.vision}</span>
						</label>
					</li>
				{/each}
			</ul>
			<div class="mt-4 flex justify-end"><Button variant="primary" icon="check" reason={choice ? null : "Pilih salah satu calon."} onclick={() => (confirm = true)}>Pilih</Button></div>
		{:else if e.status === "OPEN" && !roll}
			<Banner tone="warning" title="Tidak terdaftar di DPT">Anda tidak terdaftar sebagai pemilih. Hubungi panitia bila ini keliru.</Banner>
		{:else if e.status === "OPEN"}
			<Banner tone="success" title="Anda sudah memilih">Hasil diumumkan setelah pemungutan ditutup.</Banner>
		{:else}
			<ElectionResults election={e} audience="portal" />
		{/if}
		<Dialog open={confirm} title="Konfirmasi pilihan" size="sm" onClose={() => (confirm = false)}>
			<p class="text-sm">Anda memilih <strong>{choice}</strong>. Pilihan tidak dapat diubah.</p>
			{#snippet footer()}<Button onclick={() => (confirm = false)}>Kembali</Button><Button variant="primary" onclick={cast}>Ya, kirim suara</Button>{/snippet}
		</Dialog>
	{/snippet}
</QueryView>
