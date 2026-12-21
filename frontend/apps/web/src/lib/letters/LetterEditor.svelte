<script lang="ts">
// Letter editor: pick a template, write with formatting and merge fields, and see the
// letter on the workspace letterhead and paper while typing. Saves a draft letter
// (`POST/PATCH /api/v1/letters`), can save the text as a template, and prints.
import { onMount, tick } from "svelte";
import { session } from "#lib";
import { replaceState } from "$app/navigation";
import { page } from "$app/state";
import { loadPrintProfile } from "../print/loadProfile";
import PrintSheet from "../print/PrintSheet.svelte";
import { defaultProfile, type PrintProfile, resolveLayout } from "../print/profile";
import { fillMergeFields, looksLikeHtml, MERGE_FIELDS, plainTextToHtml, sanitizeLetterHtml } from "../print/sanitize";
import { controlClass, fieldLabelClass, fieldLabelTextClass } from "../shared/ui/form/control";
import { Banner, Button, Dialog, Icon, PageHeader } from "../shared/ui/index";
import { viewHref } from "../app/viewSlugs";
import LetterDocument from "./LetterDocument.svelte";
import { loadLetterMeta, saveLetterMeta } from "./meta";

const { code = "letters", viewKey = "editor" }: { code?: string; viewKey?: string; portal?: boolean } = $props();

interface Template {
	id: string;
	name: string;
	category: string;
	classification_code: string;
	body: string;
	signer_role: string;
	status: string;
}
interface Letter {
	id: string;
	letter_number: string;
	title: string;
	body: string;
	status: string;
	template_id: string | null;
	recipient: string | null;
	classification_code: string | null;
	letter_date: string | null;
	sign_document_id: string | null;
}

const CATEGORIES = [
	["UNDANGAN", "Undangan"],
	["KETERANGAN", "Keterangan"],
	["PEMBERITAHUAN", "Pemberitahuan"],
	["TUGAS", "Tugas"],
	["KEPUTUSAN", "Keputusan (SK)"],
	["REKOMENDASI", "Rekomendasi"],
	["PANGGILAN", "Panggilan"],
	["IZIN", "Izin"],
	["MUTASI", "Mutasi"],
	["EDARAN", "Edaran"],
] as const;

const roleCan = (needed: string) =>
	session.isSuperadmin || session.permissions.length === 0 || session.permissions.includes(needed);
const canWrite = $derived(roleCan("LETTER_PROCESS") || roleCan("HR_WRITE"));

let profile = $state<PrintProfile>(defaultProfile());
let templates = $state<Template[]>([]);
let loading = $state(true);
let saving = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);
let mobilePane = $state<"write" | "preview">("write");

let letterId = $state<string | null>(null);
let letterNumber = $state("");
let status = $state("DRAFT");
let templateId = $state("");
let category = $state("UNDANGAN");
let title = $state("");
let recipient = $state("");
let classification = $state("");
let letterDate = $state(new Date().toISOString().slice(0, 10));
let attachment = $state("");
let signerRole = $state("");
let signerName = $state("");
let body = $state("");
let editor = $state<HTMLDivElement | null>(null);

let templateDialog = $state(false);
let templateName = $state("");
let templateSigner = $state("");
let templateRequestable = $state(false);
let templateError = $state("");

const locked = $derived(status !== "DRAFT" || !canWrite);
const layout = $derived(resolveLayout(profile, "letters"));
const institution = $derived(session.activeContext?.workspace_name ?? "");
const selectedTemplate = $derived(templates.find((t) => t.id === templateId));
const workspaceId = $derived(session.activeContext?.id ?? "");
const signerKey = $derived(`edutren-letter-signer:${workspaceId}`);

onMount(async () => {
	try {
		const [loaded, list] = await Promise.all([
			loadPrintProfile(),
			session.client
				.apiList<{ data: Template[] }>("/letters/templates", "limit=100")
				.then((res) => res.data ?? [])
				.catch(() => [] as Template[]),
		]);
		profile = loaded;
		templates = list.filter((t) => t.status !== "INACTIVE");
		try {
			signerName = localStorage.getItem(signerKey) ?? "";
		} catch {
			signerName = "";
		}
		const id = page.url.searchParams.get("id");
		if (id) await loadLetter(id);
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal memuat editor surat.";
	} finally {
		loading = false;
		await tick();
		setEditorHtml(body);
	}
});

async function loadLetter(id: string) {
	const letter = await session.client.api<Letter>(`/letters/${encodeURIComponent(id)}`);
	letterId = letter.id;
	letterNumber = letter.letter_number;
	status = letter.sign_document_id ? "SIGNED" : letter.status;
	templateId = letter.template_id ?? "";
	title = letter.title;
	recipient = letter.recipient ?? "";
	classification = letter.classification_code ?? "";
	letterDate = letter.letter_date ?? letterDate;
	body = sanitizeLetterHtml(letter.body);
	const tpl = templates.find((t) => t.id === templateId);
	if (tpl) {
		signerRole = tpl.signer_role;
		category = tpl.category;
	}
	const meta = loadLetterMeta(workspaceId, letter.id);
	attachment = meta.attachment ?? "";
	if (meta.signerRole) signerRole = meta.signerRole;
	if (meta.signerName) signerName = meta.signerName;
}

function setEditorHtml(html: string) {
	if (editor) editor.innerHTML = sanitizeLetterHtml(html || "<p></p>");
}

function applyTemplate(id: string) {
	templateId = id;
	const tpl = templates.find((t) => t.id === id);
	if (!tpl) return;
	if (body.replace(/<[^>]*>/g, "").trim() && !confirm("Ganti isi surat dengan isi templat?")) return;
	category = tpl.category;
	classification = tpl.classification_code;
	signerRole = tpl.signer_role;
	if (!title.trim()) title = tpl.name;
	body = looksLikeHtml(tpl.body) ? sanitizeLetterHtml(tpl.body) : plainTextToHtml(tpl.body);
	setEditorHtml(body);
}

function onEditorInput() {
	body = sanitizeLetterHtml(editor?.innerHTML ?? "");
}

function exec(command: string, value?: string) {
	if (locked) return;
	editor?.focus();
	document.execCommand(command, false, value);
	onEditorInput();
}

function insertField(key: string) {
	if (locked) return;
	editor?.focus();
	document.execCommand("insertText", false, `{{${key}}}`);
	onEditorInput();
}

function insertTable() {
	exec(
		"insertHTML",
		"<table><tbody><tr><td>Hari/tanggal</td><td>:</td><td></td></tr><tr><td>Waktu</td><td>:</td><td></td></tr><tr><td>Tempat</td><td>:</td><td></td></tr></tbody></table><p></p>",
	);
}

function problem(): string | null {
	if (!title.trim()) return "Perihal surat wajib diisi.";
	if (!body.replace(/<[^>]*>/g, "").trim()) return "Isi surat masih kosong.";
	if (title.length > 200) return "Perihal maksimal 200 karakter.";
	return null;
}

async function save() {
	const issue = problem();
	if (issue) {
		error = issue;
		return;
	}
	saving = true;
	error = null;
	notice = null;
	try {
		localStorage.setItem(signerKey, signerName);
	} catch {
		// Ignore storage quota/privacy mode failures.
	}
	const payload = {
		title: title.trim(),
		body,
		recipient: recipient.trim(),
		classification_code: classification.trim(),
		letter_date: letterDate || null,
	};
	try {
		let saved: Letter;
		if (letterId) {
			saved = (
				await session.client.apiWrite<Letter>(`/letters/${encodeURIComponent(letterId)}`, {
					method: "PATCH",
					body: JSON.stringify(payload),
				})
			).data;
		} else {
			saved = (
				await session.client.apiWrite<Letter>("/letters", {
					method: "POST",
					body: JSON.stringify({ ...payload, kind: category, template_id: templateId || null }),
				})
			).data;
			// The number exists only after the letter is created; fill it into the text once.
			if (saved.body.includes("{{nomor_surat}}")) {
				const filled = fillMergeFields(saved.body, { nomor_surat: saved.letter_number });
				saved = (
					await session.client.apiWrite<Letter>(`/letters/${encodeURIComponent(saved.id)}`, {
						method: "PATCH",
						body: JSON.stringify({ body: filled }),
					})
				).data;
			}
			replaceState(`?id=${encodeURIComponent(saved.id)}`, {});
		}
		letterId = saved.id;
		saveLetterMeta(workspaceId, saved.id, { attachment, signerRole, signerName });
		letterNumber = saved.letter_number;
		status = saved.status;
		body = sanitizeLetterHtml(saved.body);
		setEditorHtml(body);
		notice = `Surat tersimpan sebagai draf dengan nomor ${saved.letter_number}. Ajukan persetujuan dan tanda tangan dari menu Surat keluar.`;
	} catch (e) {
		error = e instanceof Error ? e.message : "Gagal menyimpan surat.";
	} finally {
		saving = false;
	}
}

function openTemplateDialog() {
	templateName = title.trim();
	templateSigner = signerRole;
	templateRequestable = false;
	templateError = "";
	templateDialog = true;
}

async function saveTemplate() {
	if (!templateName.trim() || !templateSigner.trim() || !classification.trim()) {
		templateError = "Nama templat, kode klasifikasi, dan jabatan penanda tangan wajib diisi.";
		return;
	}
	if (!body.replace(/<[^>]*>/g, "").trim()) {
		templateError = "Isi surat masih kosong.";
		return;
	}
	try {
		const res = await session.client.apiWrite<Template>("/letters/templates", {
			method: "POST",
			body: JSON.stringify({
				name: templateName.trim(),
				category,
				classification_code: classification.trim(),
				body,
				signer_role: templateSigner.trim(),
				requestable: templateRequestable,
			}),
		});
		templates = [...templates, res.data].sort((a, b) => a.name.localeCompare(b.name));
		templateId = res.data.id;
		signerRole = res.data.signer_role;
		templateDialog = false;
		notice = `Templat "${res.data.name}" tersimpan dan bisa dipilih untuk surat berikutnya.`;
	} catch (e) {
		templateError = e instanceof Error ? e.message : "Gagal menyimpan templat.";
	}
}

function newLetter() {
	letterId = null;
	letterNumber = "";
	status = "DRAFT";
	title = "";
	recipient = "";
	body = "";
	attachment = "";
	setEditorHtml("");
	replaceState("?", {});
}

const TOOLBAR = [
	{ cmd: "bold", label: "Tebal", text: "B", cls: "font-bold" },
	{ cmd: "italic", label: "Miring", text: "I", cls: "italic" },
	{ cmd: "underline", label: "Garis bawah", text: "U", cls: "underline" },
] as const;
const ALIGN = [
	{ cmd: "justifyLeft", label: "Rata kiri", lines: "M4 6h16M4 12h10M4 18h14" },
	{ cmd: "justifyCenter", label: "Rata tengah", lines: "M4 6h16M7 12h10M5 18h14" },
	{ cmd: "justifyRight", label: "Rata kanan", lines: "M4 6h16M10 12h10M6 18h14" },
	{ cmd: "justifyFull", label: "Rata kiri-kanan", lines: "M4 6h16M4 12h16M4 18h16" },
] as const;
</script>

<div class="space-y-4">
	<PageHeader
		title={letterId ? `Surat ${letterNumber}` : "Buat surat"}
		description="Pilih templat atau tulis sendiri. Pratinjau di samping memakai kop, ukuran kertas, dan huruf dari pengaturan Kop & cetak."
		icon="edit"
		crumbs={[
			{ label: "Admin", href: "/" },
			{ label: "Surat & Persuratan", href: `/modules/${code}` },
			{ label: "Buat surat" },
		]}
	>
		{#snippet actions()}
			{#if letterId}
				<Button icon="plus" onclick={newLetter}>Surat baru</Button>
			{/if}
			<Button icon="printer" onclick={() => window.print()} disabled={loading}>Cetak</Button>
			{#if canWrite}
				<Button variant="primary" icon="check" onclick={save} loading={saving} disabled={loading || locked}>
					{letterId ? "Simpan perubahan" : "Simpan draf"}
				</Button>
			{/if}
		{/snippet}
	</PageHeader>

	{#if !canWrite}
		<Banner tone="info">Peran Anda hanya dapat melihat dan mencetak surat. Menulis surat memerlukan izin pemrosesan surat.</Banner>
	{:else if locked}
		<Banner tone="info">Surat ini sudah {status === "SIGNED" ? "ditandatangani" : "diproses"}, jadi isinya tidak dapat diubah. Anda tetap dapat mencetaknya.</Banner>
	{/if}
	{#if notice}<Banner tone="success" onDismiss={() => (notice = null)}>{notice}</Banner>{/if}
	{#if error}<Banner tone="danger" onDismiss={() => (error = null)}>{error}</Banner>{/if}

	<div class="flex gap-1 rounded-lg border border-slate-200 bg-white p-1 lg:hidden" role="tablist" aria-label="Tampilan editor">
		<button type="button" role="tab" aria-selected={mobilePane === "write"} class="min-h-11 flex-1 rounded-md text-sm font-medium {mobilePane === 'write' ? 'bg-teal-700 text-white' : 'text-slate-700'}" onclick={() => (mobilePane = "write")}>Tulis</button>
		<button type="button" role="tab" aria-selected={mobilePane === "preview"} class="min-h-11 flex-1 rounded-md text-sm font-medium {mobilePane === 'preview' ? 'bg-teal-700 text-white' : 'text-slate-700'}" onclick={() => (mobilePane = "preview")}>Pratinjau</button>
	</div>

	<div class="grid gap-5 lg:grid-cols-2">
		<div class="min-w-0 space-y-4 {mobilePane === 'write' ? '' : 'hidden'} lg:block">
			<section class="space-y-3 rounded-xl border border-slate-200 bg-white p-4">
				<div class="grid gap-3 sm:grid-cols-2">
					<label class="{fieldLabelClass} sm:col-span-2">
						<span class={fieldLabelTextClass}>Templat</span>
						<select class={controlClass} value={templateId} disabled={locked} onchange={(e) => applyTemplate(e.currentTarget.value)}>
							<option value="">Tanpa templat (tulis sendiri)</option>
							{#each templates as tpl (tpl.id)}
								<option value={tpl.id}>{tpl.name}</option>
							{/each}
						</select>
						{#if !templates.length && !loading}
							<span class="mt-1 block text-xs text-slate-600">Belum ada templat. Tulis surat lalu pilih "Simpan sebagai templat" agar bisa dipakai lagi.</span>
						{/if}
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis surat</span>
						<select class={controlClass} bind:value={category} disabled={locked || Boolean(letterId)}>
							{#each CATEGORIES as [value, text] (value)}
								<option {value}>{text}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tanggal surat</span>
						<input class={controlClass} type="date" bind:value={letterDate} disabled={locked} />
					</label>
					<label class="{fieldLabelClass} sm:col-span-2">
						<span class={fieldLabelTextClass}>Perihal</span>
						<input class={controlClass} maxlength="200" placeholder="mis. Undangan rapat wali murid" bind:value={title} disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tujuan (Yth.)</span>
						<input class={controlClass} maxlength="200" placeholder="mis. Bapak/Ibu Wali Murid Kelas VII" bind:value={recipient} disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Kode klasifikasi</span>
						<input class={controlClass} maxlength="20" placeholder="mis. 005" bind:value={classification} disabled={locked} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Lampiran</span>
						<input class={controlClass} maxlength="60" placeholder="mis. 1 berkas" bind:value={attachment} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jabatan penanda tangan</span>
						<input class={controlClass} maxlength="100" placeholder="mis. Kepala Madrasah" bind:value={signerRole} />
					</label>
					<label class="{fieldLabelClass} sm:col-span-2">
						<span class={fieldLabelTextClass}>Nama penanda tangan</span>
						<input class={controlClass} maxlength="120" placeholder="Nama lengkap beserta gelar" bind:value={signerName} />
						<span class="mt-1 block text-xs text-slate-600">Lampiran, jabatan, dan nama hanya dipakai untuk cetakan dan disimpan di perangkat ini per surat.</span>
					</label>
				</div>
			</section>

			<section class="rounded-xl border border-slate-200 bg-white">
				<div class="flex flex-wrap items-center gap-1 border-b border-slate-200 p-2" role="toolbar" aria-label="Format teks">
					{#each TOOLBAR as tool (tool.cmd)}
						<button type="button" class="grid size-11 place-items-center rounded-md text-slate-800 hover:bg-slate-100 disabled:opacity-40 {tool.cls}" aria-label={tool.label} title={tool.label} disabled={locked} onclick={() => exec(tool.cmd)}>{tool.text}</button>
					{/each}
					<span class="mx-1 h-6 w-px bg-slate-200" aria-hidden="true"></span>
					{#each ALIGN as tool (tool.cmd)}
						<button type="button" class="grid size-11 place-items-center rounded-md text-slate-800 hover:bg-slate-100 disabled:opacity-40" aria-label={tool.label} title={tool.label} disabled={locked} onclick={() => exec(tool.cmd)}>
							<svg viewBox="0 0 24 24" class="size-4" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d={tool.lines} /></svg>
						</button>
					{/each}
					<span class="mx-1 h-6 w-px bg-slate-200" aria-hidden="true"></span>
					<button type="button" class="grid size-11 place-items-center rounded-md text-slate-800 hover:bg-slate-100 disabled:opacity-40" aria-label="Daftar berpoin" title="Daftar berpoin" disabled={locked} onclick={() => exec("insertUnorderedList")}><Icon name="list" size={16} /></button>
					<button type="button" class="grid size-11 place-items-center rounded-md text-sm font-semibold text-slate-800 hover:bg-slate-100 disabled:opacity-40" aria-label="Daftar bernomor" title="Daftar bernomor" disabled={locked} onclick={() => exec("insertOrderedList")}>1.</button>
					<button type="button" class="grid size-11 place-items-center rounded-md text-slate-800 hover:bg-slate-100 disabled:opacity-40" aria-label="Sisipkan tabel acara" title="Sisipkan tabel acara (hari, waktu, tempat)" disabled={locked} onclick={insertTable}><Icon name="table" size={16} /></button>
					<button type="button" class="grid size-11 place-items-center rounded-md text-sm font-semibold text-slate-800 hover:bg-slate-100 disabled:opacity-40" aria-label="Subjudul" title="Subjudul" disabled={locked} onclick={() => exec("formatBlock", "h4")}>H</button>
					<button type="button" class="grid size-11 place-items-center rounded-md text-slate-800 hover:bg-slate-100 disabled:opacity-40" aria-label="Paragraf biasa" title="Paragraf biasa" disabled={locked} onclick={() => exec("formatBlock", "p")}>¶</button>
				</div>
				<div
					bind:this={editor}
					class="letter-editor min-h-72 p-4 text-[15px] leading-relaxed text-slate-900 focus:outline-none"
					contenteditable={!locked}
					role="textbox"
					aria-multiline="true"
					aria-label="Isi surat"
					tabindex="0"
					oninput={onEditorInput}
				></div>
				<div class="border-t border-slate-200 p-3">
					<p class="mb-2 text-xs font-medium text-slate-700">Kolom gabung, terisi otomatis saat dicetak:</p>
					<div class="flex flex-wrap gap-1.5">
						{#each MERGE_FIELDS as field (field.key)}
							<button type="button" class="min-h-9 rounded-full border border-slate-300 px-3 text-xs text-slate-800 hover:border-teal-700 hover:text-teal-800 disabled:opacity-40" disabled={locked} onclick={() => insertField(field.key)}>{field.label}</button>
						{/each}
					</div>
				</div>
			</section>
			{#if canWrite && !locked}
				<div class="flex flex-wrap gap-2">
					<Button icon="layout" onclick={openTemplateDialog}>Simpan sebagai templat</Button>
					<Button href={viewHref(code, "surat")} icon="arrow-right">Daftar surat keluar</Button>
				</div>
			{/if}
		</div>

		<div class="min-w-0 space-y-2 {mobilePane === 'preview' ? '' : 'hidden'} lg:sticky lg:top-4 lg:block lg:self-start">
			<p class="text-xs text-slate-600">Pratinjau {layout.paper} · {layout.fontSizePt} pt. Ubah kop dan ukuran kertas di <a class="font-medium text-teal-800 underline" href="/print-settings">Kop &amp; cetak</a>.</p>
			<PrintSheet {layout} label="Pratinjau surat">
				<LetterDocument
					letter={{ letter_number: letterNumber, title, recipient, letter_date: letterDate, body, attachment }}
					place={layout.place}
					{institution}
					signerRole={signerRole || selectedTemplate?.signer_role || ""}
					{signerName}
				/>
			</PrintSheet>
		</div>
	</div>
</div>

<Dialog open={templateDialog} title="Simpan sebagai templat" description="Isi surat ini disimpan sebagai templat untuk surat berikutnya." onClose={() => (templateDialog = false)}>
	<div class="space-y-3">
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Nama templat</span>
			<input class={controlClass} maxlength="160" bind:value={templateName} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jabatan penanda tangan</span>
			<input class={controlClass} maxlength="100" bind:value={templateSigner} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Kode klasifikasi</span>
			<input class={controlClass} maxlength="20" bind:value={classification} />
		</label>
		<label class="flex min-h-11 items-center gap-2 text-sm text-slate-800">
			<input type="checkbox" class="size-4 accent-teal-700" bind:checked={templateRequestable} />
			Bisa diajukan siswa, wali, atau guru dari portal
		</label>
		{#if templateError}<Banner tone="danger">{templateError}</Banner>{/if}
	</div>
	{#snippet footer()}
		<Button onclick={() => (templateDialog = false)}>Batal</Button>
		<Button variant="primary" icon="check" onclick={saveTemplate}>Simpan templat</Button>
	{/snippet}
</Dialog>

<style>
	.letter-editor :global(p) {
		margin: 0 0 0.6em;
	}
	.letter-editor :global(ul) {
		list-style: disc;
		padding-left: 1.4em;
	}
	.letter-editor :global(ol) {
		list-style: decimal;
		padding-left: 1.4em;
	}
	.letter-editor :global(h4) {
		font-weight: 700;
	}
	.letter-editor :global(td) {
		border: 1px dashed var(--color-border, #ccc);
		padding: 0.15em 0.4em;
		min-width: 3em;
	}
	.letter-editor:empty::before {
		content: "Tulis isi surat di sini…";
		color: var(--color-muted, #6b7280);
	}
</style>
