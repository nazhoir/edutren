<script lang="ts">
// The transfer letter of a pupil who leaves, made from the transfer record on the letterhead.
import { onMount } from "svelte";
import { session } from "#lib";
import type { ActionPanelProps } from "../../../app/actions";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import { defaultProfile, resolveLayout } from "../../../print/profile";
import { dateId } from "../../../shared/core/format";
import { Banner, Button, Dialog } from "../../../shared/ui/index";

const { row, onClose }: Pick<ActionPanelProps, "row" | "onClose"> = $props();

interface Letter {
	number: string | null;
	status: string;
	effective_on: string | null;
	reason: string;
	destination: string | null;
	institution_name: string;
	institution_npsn: string | null;
	institution_nsm: string | null;
	student_name: string;
	nis: string | null;
	nisn: string | null;
	birth_place: string | null;
	birth_date: string;
	gender: string | null;
	grade: string | null;
	guardian_name: string | null;
}

let letter = $state<Letter | null>(null);
let error = $state<string | null>(null);
let profile = $state(defaultProfile());
const layout = $derived(resolveLayout(profile, "letters"));
/** Before the approval the letter has no force yet. */
const draft = $derived(
	letter !== null && ["DRAFT", "SUBMITTED"].includes(letter.status),
);
const facts = $derived(
	letter
		? [
				["Nama", letter.student_name],
				["NIS / NISN", `${letter.nis || "-"} / ${letter.nisn || "-"}`],
				[
					"Tempat, tanggal lahir",
					[letter.birth_place, dateId(letter.birth_date, "long")]
						.filter(Boolean)
						.join(", "),
				],
				[
					"Jenis kelamin",
					letter.gender === "L"
						? "Laki-laki"
						: letter.gender === "P"
							? "Perempuan"
							: "-",
				],
				["Kelas", letter.grade || "-"],
				["Orang tua/wali", letter.guardian_name || "-"],
			]
		: [],
);

async function load() {
	error = null;
	try {
		letter = await session.client.api<Letter>(
			`/api/v1/students/transfers/${encodeURIComponent(String(row.id))}/letter`,
		);
	} catch (e) {
		error = e instanceof Error ? e.message : "Surat pindah gagal dimuat.";
	}
}

onMount(async () => {
	void load();
	profile = await loadPrintProfile();
});
</script>

<Dialog
	open
	title="Surat pindah"
	description="Isinya diambil dari data siswa dan data mutasi. Untuk menyimpan sebagai PDF, pilih Simpan sebagai PDF di jendela cetak."
	size="lg"
	{onClose}
>
	<div class="space-y-4">
		{#if draft}
			<Banner tone="warning">Mutasi ini belum disetujui, jadi surat tercetak dengan tanda "Draf".</Banner>
		{/if}
		{#if error}
			<Banner tone="danger" title="Surat belum bisa ditampilkan">
				{error}
				{#snippet actions()}<Button onclick={() => void load()}>Coba lagi</Button>{/snippet}
			</Banner>
		{:else if letter}
			<PrintSheet {layout} label="Surat pindah {letter.student_name}">
				<div style="text-align:center;margin-bottom:6mm">
					<h3 style="margin:0;text-decoration:underline">SURAT KETERANGAN PINDAH{draft ? " (DRAF)" : ""}</h3>
					<div>Nomor: {letter.number ?? "-"}</div>
				</div>
				<p>
					Yang bertanda tangan di bawah ini, pimpinan {letter.institution_name}{letter.institution_npsn
						? ` (NPSN ${letter.institution_npsn})`
						: letter.institution_nsm
							? ` (NSM ${letter.institution_nsm})`
							: ""}, menerangkan bahwa:
				</p>
				<table style="margin:0 0 4mm 6mm;width:auto">
					<tbody>
						{#each facts as [name, value] (name)}
							<tr>
								<td style="padding:0.5mm 4mm 0.5mm 0;vertical-align:top">{name}</td>
								<td style="padding:0.5mm 2mm;vertical-align:top">:</td>
								<td style="padding:0.5mm 0">{value}</td>
							</tr>
						{/each}
					</tbody>
				</table>
				<p>
					pindah ke {letter.destination ?? "-"}{letter.effective_on
						? ` terhitung mulai tanggal ${dateId(letter.effective_on, "long")}`
						: ""} dengan alasan: {letter.reason}
				</p>
				<p>Demikian surat keterangan ini dibuat untuk dipergunakan sebagaimana mestinya.</p>
				<div style="margin:12mm 0 0 auto;width:70mm;break-inside:avoid">
					<div>{dateId(letter.effective_on ?? new Date().toISOString(), "long")}</div>
					<div>Pimpinan {letter.institution_name},</div>
					<div style="height:22mm"></div>
					<div style="border-bottom:0.2mm solid #000"></div>
				</div>
			</PrintSheet>
		{:else}
			<p class="py-10 text-center text-sm text-slate-600" role="status">Memuat surat…</p>
		{/if}
	</div>
	{#snippet footer()}
		<Button onclick={onClose}>Tutup</Button>
		{#if letter}<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak atau simpan PDF</Button>{/if}
	{/snippet}
</Dialog>
