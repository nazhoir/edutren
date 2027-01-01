<script lang="ts">
// A published report card in the student and guardian portal, ready to print or save as PDF.
import { ErrorState, LoadingState } from "@edutren/ui";
import { onMount } from "svelte";
import { session } from "#lib";
import { loadPrintProfile } from "../../../print/loadProfile";
import PrintSheet from "../../../print/PrintSheet.svelte";
import {
	defaultProfile,
	type PrintProfile,
	resolveLayout,
} from "../../../print/profile";
import type { Row } from "../../../shared/core/index";
import { Button, Dialog } from "../../../shared/ui/index";
import ReportCardPaper from "./ReportCardPaper.svelte";
import type { ReportCardData } from "./reportCard";

const {
	row,
	onClose,
	base = "/api/v1/portal/academic/report-cards",
}: { row: Row; onClose: () => void; base?: string } = $props();

let profile = $state<PrintProfile>(defaultProfile());
let data = $state<ReportCardData | null>(null);
let error = $state<string | null>(null);
const layout = $derived(resolveLayout(profile, "report_cards"));
const principal = $derived(
	typeof data?.payload.principal_name === "string"
		? data.payload.principal_name
		: "",
);

async function load() {
	error = null;
	data = null;
	try {
		const [loaded, body] = await Promise.all([
			loadPrintProfile(),
			session.client.apiList<{ data: ReportCardData }>(
				`${base}/${row.id}/print`,
				"",
			),
		]);
		profile = loaded;
		data = body.data;
	} catch (e) {
		error = e instanceof Error ? e.message : "Rapor gagal dimuat.";
	}
}

onMount(() => void load());
</script>

<Dialog
	open
	title="Cetak rapor"
	description="Untuk menyimpan sebagai PDF, pilih Simpan sebagai PDF di jendela cetak."
	size="lg"
	{onClose}
>
	{#if error}
		<ErrorState message={error} onRetry={load} />
	{:else if !data}
		<LoadingState label="Memuat rapor…" />
	{:else}
		<PrintSheet {layout} paged label="Rapor {data.student.full_name}, {data.period_name}">
			<ReportCardPaper {data} {layout} {principal} />
		</PrintSheet>
	{/if}
	{#snippet footer()}
		<Button onclick={onClose}>Tutup</Button>
		{#if data}<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak atau simpan PDF</Button>{/if}
	{/snippet}
</Dialog>
