<script lang="ts">
// Print panel under a saved letter's details: the letter on the workspace letterhead.
import { onMount } from "svelte";
import { session } from "#lib";
import { viewHref } from "../app/viewSlugs";
import { loadPrintProfile } from "../print/loadProfile";
import PrintSheet from "../print/PrintSheet.svelte";
import { defaultProfile, type PrintProfile, resolveLayout } from "../print/profile";
import type { Row } from "../shared/core/index";
import { Button } from "../shared/ui/index";
import LetterDocument from "./LetterDocument.svelte";
import { loadLetterMeta } from "./meta";

const { code, row }: { code: string; viewKey: string; row: Row } = $props();

let profile = $state<PrintProfile>(defaultProfile());
let signerName = $state("");
let signerRole = $state("");
let attachment = $state("");
const layout = $derived(resolveLayout(profile, "letters"));
const text = (key: string) => (typeof row[key] === "string" ? (row[key] as string) : "");

onMount(async () => {
	const workspace = session.activeContext?.id ?? "";
	const meta = loadLetterMeta(workspace, String(row.id));
	signerName = meta.signerName ?? localStorage.getItem(`edutren-letter-signer:${workspace}`) ?? "";
	attachment = meta.attachment ?? "";
	signerRole = meta.signerRole ?? "";
	const templateId = text("template_id");
	const [loaded, templates] = await Promise.all([
		loadPrintProfile(),
		!signerRole && templateId
			? session.client
					.apiList<{ data: { id: string; signer_role: string }[] }>("/letters/templates", "limit=100")
					.then((res) => res.data ?? [])
					.catch(() => [])
			: Promise.resolve([] as { id: string; signer_role: string }[]),
	]);
	profile = loaded;
	if (!signerRole) signerRole = templates.find((t) => t.id === templateId)?.signer_role ?? "";
});
</script>

<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h2 class="text-base font-semibold text-slate-900">Cetak surat</h2>
			<p class="text-sm text-slate-600">Memakai kop dan ukuran kertas dari Kop &amp; cetak.</p>
		</div>
		<div class="flex flex-wrap gap-2">
			{#if text("status") === "DRAFT" && !row.sign_document_id}
				<Button icon="edit" href={`${viewHref(code, "editor")}?id=${encodeURIComponent(String(row.id))}`}>Ubah di editor</Button>
			{/if}
			<Button variant="primary" icon="printer" onclick={() => window.print()}>Cetak</Button>
		</div>
	</div>
	<PrintSheet {layout} label="Pratinjau cetak surat" maxScale={0.9}>
		<LetterDocument
			letter={{
				letter_number: text("letter_number"),
				title: text("title"),
				recipient: text("recipient"),
				letter_date: text("letter_date") || text("created_at").slice(0, 10),
				body: text("body"),
				attachment,
			}}
			place={layout.place}
			institution={session.activeContext?.workspace_name ?? ""}
			{signerName}
			{signerRole}
		/>
	</PrintSheet>
</section>
