<script lang="ts">
	// Editor surat: pilih templat, penerima (siswa/pegawai), kolom gabung {{…}}, format teks (tebal, miring,
	// garis bawah, daftar, rata), pratinjau A4 dengan kop lembaga, nomor otomatis, tanggal Masehi + Hijriah,
	// dan blok tanda tangan elektronik ber-QR. Simpan sebagai draf atau ajukan persetujuan.
	import { dateId, DEMO_TODAY, hijriDateId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { renderPattern } from "../../data/domain";
	import { scoped } from "../../data/scope";
	import { FOUNDATION, unitIdentifiers, unitInfo } from "../../data/units";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import EntityPicker from "../../ui/form/EntityPicker.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QrCode from "../../ui/QrCode.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const FIELDS: [string, string][] = [
		["nama", "Nama"],
		["nomor_induk", "Nomor induk"],
		["nisn", "NISN"],
		["kelas", "Kelas"],
		["tahun_ajaran", "Tahun ajaran"],
		["keperluan", "Keperluan"],
		["tanggal", "Tanggal"],
		["tujuan", "Tujuan"],
		["tempat", "Tempat"],
		["jabatan_penandatangan", "Jabatan penanda tangan"],
		["nama_lembaga", "Nama lembaga"],
	];
	let templateId = $state("");
	let kind = $state<"mod_students" | "mod_employees">("mod_students");
	let recipientId = $state<string | null>(null);
	let title = $state("");
	let classification = $state("PP.03");
	let purpose = $state("");
	let destination = $state("");
	let html = $state("");
	let editor = $state<HTMLDivElement | null>(null);
	let error = $state("");

	const unit = $derived(unitInfo(demo.activeUnitId));
	const templates = $derived(scoped("ltr_templates", (t) => t.status === "ACTIVE"));
	const template = $derived(templates.find((t) => t.id === templateId));
	const recipient = $derived(recipientId ? db.get(kind, recipientId) : undefined);
	const signer = $derived(scoped("mod_employees", (e) => /Kepala Sekolah|Mudir|Ketua STAI|Direktur/.test(String(e.position)) && e.status === "ACTIVE")[0]);
	const format = $derived(scoped("core_number_formats", (f) => f.subject === "LETTER")[0]);
	const number = $derived(format ? renderPattern(String(format.pattern), Number(format.next_value), { classification }) : "—");
	const hijri = $derived(hijriDateId(DEMO_TODAY));

	const query = createQuery(() => {
		if (!demo.can("LETTER_PROCESS")) throw new ApiError(403, "PERMISSION_DENIED", "Editor surat untuk Staf TU, SDM, admin, dan pimpinan (izin Persuratan).");
		if (!unit) throw new ApiError(422, "UNIT_REQUIRED", "Pilih lembaga di bilah atas; kop dan nomor surat mengikuti lembaga.");
		return templates;
	});

	function escape(text: string): string {
		return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
	}

	/** Teks templat (baris baru) → HTML paragraf; dipakai saat memilih templat. */
	function toHtml(text: string): string {
		return text
			.split(/\n{2,}/)
			.map((p) => `<p>${escape(p).replace(/\n/g, "<br>")}</p>`)
			.join("");
	}

	/** Sanitasi isi editor: hanya tag format dasar, atribut dibuang (kecuali text-align). */
	function sanitize(input: string): string {
		if (typeof DOMParser === "undefined") return escape(input);
		const doc = new DOMParser().parseFromString(`<div>${input}</div>`, "text/html");
		const allowed = new Set(["P", "BR", "B", "STRONG", "I", "EM", "U", "UL", "OL", "LI", "DIV", "SPAN"]);
		const walk = (el: Element) => {
			for (const child of [...el.children]) {
				if (!allowed.has(child.tagName)) {
					child.replaceWith(...[...child.childNodes]);
					continue;
				}
				const align = (child as HTMLElement).style?.textAlign;
				for (const attr of [...child.attributes]) child.removeAttribute(attr.name);
				if (align) (child as HTMLElement).style.textAlign = align;
				walk(child);
			}
		};
		const root = doc.body.firstElementChild as Element;
		walk(root);
		return root.innerHTML;
	}

	function values(): Record<string, string> {
		const r = recipient;
		const period = scoped("edu_academic_years", (y) => y.status === "ACTIVE")[0];
		return {
			nama: String(r?.full_name ?? "…"),
			nomor_induk: String(r?.nis ?? r?.member_number ?? "…"),
			nisn: String(r?.nisn ?? "…"),
			kelas: String(r?.grade ?? r?.position ?? "…"),
			tahun_ajaran: String(period?.name ?? "2026/2027"),
			keperluan: purpose || "…",
			tanggal: dateId("2026-12-11"),
			tujuan: destination || "…",
			tempat: "Aula Al-Hikmah",
			jabatan_penandatangan: String(signer?.position ?? "Kepala Sekolah"),
			nama_lembaga: String(unit?.name ?? ""),
		};
	}

	const merged = $derived.by(() => {
		const v = values();
		const source = html ? sanitize(html) : template ? toHtml(String(template.body ?? "")) : "";
		return source.replace(/\{\{([a-z_]+)\}\}/g, (_m, key: string) => (v[key] && v[key] !== "…" ? escape(v[key]) : `<mark class="bg-amber-100 px-0.5">{{${key}}}</mark>`));
	});

	function pickTemplate(id: string) {
		templateId = id;
		const t = templates.find((x) => x.id === id);
		title = String(t?.name ?? "");
		classification = String(t?.classification_code ?? "PP.03");
		html = toHtml(String(t?.body ?? ""));
		if (editor) editor.innerHTML = html;
	}

	function exec(command: string, value?: string) {
		editor?.focus();
		document.execCommand(command, false, value);
		html = editor?.innerHTML ?? html;
	}

	async function save(submit: boolean) {
		error = "";
		if (!title.trim()) return void (error = "Isi perihal surat.");
		if (!recipient && !destination) return void (error = "Pilih penerima atau isi tujuan surat.");
		if (/\{\{/.test(merged.replace(/<[^>]+>/g, "")) && submit) return void (error = "Masih ada kolom gabung kosong (disorot kuning). Lengkapi sebelum mengajukan.");
		await perform(() => db.insert("mod_letters", { scope_type: "INSTITUTION", scope_id: demo.activeUnitId, letter_number: `DRAF-${db.count("mod_letters") + 1}`, title, body: merged.replace(/<mark[^>]*>|<\/mark>/g, ""), sign_document_id: null, created_by: db.persona.adminUserId, status: submit ? "PENDING" : "DRAFT", template_id: template?.id ?? null, recipient: String(recipient?.full_name ?? destination), classification_code: classification, letter_date: "2026-12-11" }), { success: submit ? "Surat diajukan; nomor terbit saat disetujui pimpinan." : "Draf surat disimpan di Surat keluar." });
	}
</script>

<PageHeader title={view.label} description="Susun surat dari templat dengan kolom gabung; pratinjau mengikuti kop dan format nomor lembaga aktif." icon="edit" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]}>
	{#snippet actions()}<Button icon="printer" onclick={() => window.print()}>Cetak pratinjau</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="form">
	{#snippet children(list)}
		<div class="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]">
			<section class="min-w-0 space-y-3 rounded-lg border border-slate-200 bg-white p-4 print:hidden">
				<label class="block text-sm"><span class="mb-1 block font-medium">Templat</span><select value={templateId} onchange={(e) => pickTemplate((e.currentTarget as HTMLSelectElement).value)} class="min-h-11 w-full rounded-md border border-slate-300 bg-white px-3"><option value="">— Surat kosong —</option>{#each list as t (t.id)}<option value={t.id}>{t.name}</option>{/each}</select></label>
				<div class="grid gap-3 sm:grid-cols-2">
					<label class="block text-sm sm:col-span-2"><span class="mb-1 block font-medium">Perihal <span class="text-rose-600">*</span></span><input bind:value={title} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					<div class="text-sm"><span class="mb-1 block font-medium">Penerima</span><div class="mb-1 flex gap-1" role="radiogroup" aria-label="Jenis penerima">{#each [["mod_students", demo.terms.student], ["mod_employees", "Pegawai"]] as [v, l] (v)}<button type="button" role="radio" aria-checked={kind === v} class="min-h-9 rounded px-3 text-xs {kind === v ? 'bg-teal-700 text-white' : 'bg-slate-100'}" onclick={() => { kind = v as "mod_students"; recipientId = null; }}>{l}</button>{/each}</div><EntityPicker id="ltr-recipient" table={kind} value={recipientId} onChange={(v) => (recipientId = v)} filter={(r) => r.scope_id === demo.activeUnitId} /></div>
					<label class="block text-sm"><span class="mb-1 block font-medium">Kode klasifikasi</span><input bind:value={classification} class="min-h-11 w-full rounded-md border border-slate-300 px-3 font-mono" /></label>
					<label class="block text-sm"><span class="mb-1 block font-medium">Keperluan</span><input bind:value={purpose} placeholder="mis. pengajuan beasiswa PIP" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					<label class="block text-sm"><span class="mb-1 block font-medium">Tujuan / alamat surat</span><input bind:value={destination} placeholder="mis. Dinas Pendidikan Provinsi" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
				</div>
				<div>
					<p class="mb-1 text-sm font-medium">Isi surat</p>
					<div class="flex flex-wrap gap-1 rounded-t-md border border-b-0 border-slate-300 bg-slate-50 p-1" role="toolbar" aria-label="Format teks">
						{#each [["bold", "B", "Tebal"], ["italic", "I", "Miring"], ["underline", "U", "Garis bawah"]] as [cmd, l, a] (cmd)}<button type="button" class="grid size-9 place-items-center rounded text-sm hover:bg-white {cmd === 'bold' ? 'font-bold' : cmd === 'italic' ? 'italic' : 'underline'}" aria-label={a} onclick={() => exec(cmd)}>{l}</button>{/each}
						<button type="button" class="grid size-9 place-items-center rounded hover:bg-white" aria-label="Daftar berpoin" onclick={() => exec("insertUnorderedList")}><Icon name="list" size={16} /></button>
						<button type="button" class="grid size-9 place-items-center rounded hover:bg-white" aria-label="Daftar bernomor" onclick={() => exec("insertOrderedList")}><Icon name="hash" size={16} /></button>
						<button type="button" class="min-h-9 rounded px-2 text-xs hover:bg-white" onclick={() => exec("justifyLeft")}>Rata kiri</button>
						<button type="button" class="min-h-9 rounded px-2 text-xs hover:bg-white" onclick={() => exec("justifyCenter")}>Tengah</button>
						<button type="button" class="min-h-9 rounded px-2 text-xs hover:bg-white" onclick={() => exec("justifyFull")}>Rata kanan-kiri</button>
						<label class="sr-only" for="ltr-field">Sisipkan kolom</label>
						<select id="ltr-field" class="min-h-9 rounded border border-slate-300 bg-white px-2 text-xs" onchange={(e) => { const v = (e.currentTarget as HTMLSelectElement).value; if (v) exec("insertText", `{{${v}}}`); (e.currentTarget as HTMLSelectElement).value = ""; }}><option value="">+ Kolom gabung</option>{#each FIELDS as [k, l] (k)}<option value={k}>{l}</option>{/each}</select>
					</div>
					<div bind:this={editor} contenteditable="true" role="textbox" aria-multiline="true" aria-label="Isi surat" tabindex="0" class="min-h-64 max-w-none rounded-b-md border border-slate-300 p-3 text-sm leading-relaxed focus:outline-2 focus:outline-teal-700" oninput={() => (html = editor?.innerHTML ?? "")}></div>
					<p class="mt-1 text-xs text-slate-500">Kolom gabung yang belum terisi disorot kuning di pratinjau.</p>
				</div>
				{#if error}<Banner tone="danger">{error}</Banner>{/if}
				<div class="flex flex-wrap justify-end gap-2"><Button onclick={() => save(false)}>Simpan draf</Button><Button variant="primary" icon="send" onclick={() => save(true)}>Ajukan persetujuan</Button></div>
			</section>
			<section class="min-w-0" aria-label="Pratinjau surat">
				<div class="mx-auto w-full max-w-[210mm] rounded-sm border border-slate-300 bg-white p-6 text-[13px] leading-relaxed text-slate-900 shadow-sm sm:p-10">
					<header class="flex items-center gap-4 border-b-4 border-double border-slate-800 pb-3">
						<span class="grid size-14 shrink-0 place-items-center rounded-full bg-teal-700 text-lg font-bold text-white">AH</span>
						<div class="min-w-0 text-center sm:flex-1"><p class="text-xs tracking-wide">{FOUNDATION.name.toUpperCase()}</p><p class="text-lg font-bold">{unit?.name.toUpperCase()}</p><p class="text-xs">{unit?.address} · {unitIdentifiers(unit)}</p></div>
					</header>
					<div class="mt-4 grid gap-0.5 sm:grid-cols-[6rem_1fr]"><span>Nomor</span><span>: {number}</span><span>Lampiran</span><span>: —</span><span>Perihal</span><span class="font-semibold">: {title || "…"}</span></div>
					<p class="mt-2 text-right">Bandung, {unit?.calendar === "HIJRI" ? `${hijri} / ${dateId(DEMO_TODAY)}` : `${dateId(DEMO_TODAY)} / ${hijri}`}</p>
					{#if destination}<p class="mt-3">Yth. {destination}<br />di tempat</p>{/if}
					<div class="mt-4 space-y-2 break-words">{@html merged || "<p class='text-slate-400'>Pilih templat atau mulai menulis…</p>"}</div>
					<div class="mt-8 flex justify-end"><div class="text-center"><p>{signer?.position ?? "Kepala Sekolah"},</p><div class="my-2 flex justify-center"><QrCode value="TTE:{number}:{title}" size={72} label="QR tanda tangan elektronik" /></div><p class="font-semibold underline">{signer?.full_name ?? "—"}</p><p class="text-xs">Ditandatangani secara elektronik · verifikasi di /verify</p></div></div>
				</div>
			</section>
		</div>
	{/snippet}
</QueryView>
