<script lang="ts">
	// Portal jurnal publik: terbitan + artikel terbit; formulir kirim naskah (penulis eksternal).
	import { dateId } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import FileInput from "../../ui/form/FileInput.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import Tabs from "../../ui/Tabs.svelte";

	let tab = $state("terbitan");
	let form = $state({ journal: "", title: "", abstract: "", author: "", email: "", file: null as string | null, blind: true });
	let errors = $state<Record<string, string>>({});
	let sent = $state<string | null>(null);
	const query = createQuery(() => db.all("jrn_journals"));

	async function submit() {
		const e: Record<string, string> = {};
		if (!form.journal) e.journal = "Pilih jurnal tujuan.";
		if (form.title.trim().length < 10) e.title = "Judul minimal 10 karakter (JOURNAL_TITLE_INVALID).";
		if (form.abstract.trim().split(/\s+/).length < 20) e.abstract = "Abstrak minimal 20 kata (JOURNAL_ABSTRACT_INVALID).";
		if (!form.author.trim()) e.author = "Nama penulis wajib diisi.";
		if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(form.email)) e.email = "E-mail tidak valid (JOURNAL_EMAIL_INVALID).";
		if (!form.file) e.file = "Unggah naskah (DOCX/PDF).";
		errors = e;
		if (Object.keys(e).length) return;
		const res = await perform(() => db.insert("jrn_submissions", { journal_id: form.journal, issue_id: null, title: form.title, abstract: form.abstract, author_name: form.author, author_email: form.email, double_blind: form.blind, status: "SUBMITTED", submitted_at: new Date().toISOString() }), { success: "Naskah terkirim; editor akan menghubungi lewat e-mail." });
		if (res.ok) sent = res.value.id;
	}
</script>

<div class="mx-auto max-w-4xl px-4 py-10">
	<h1 class="text-2xl font-semibold">Jurnal ilmiah</h1>
	<div class="mt-4"><Tabs tabs={[{ key: "terbitan", label: "Terbitan" }, { key: "kirim", label: "Kirim naskah" }]} active={tab} onChange={(k) => (tab = k)} /></div>
	<QueryView {query} skeleton="list">
		{#snippet children(journals)}
			{#if tab === "terbitan"}
				{#each journals as j (j.id)}
					<section class="mb-6">
						<h2 class="text-lg font-semibold">{j.name}</h2>
						<p class="text-sm text-slate-600">{j.issn ? `p-ISSN ${j.issn} · ` : ""}e-ISSN {j.eissn}{j.doi_prefix ? ` · DOI ${j.doi_prefix}` : ""}</p>
						{#each db.where("jrn_issues", (i) => i.journal_id === j.id && !!i.published_on) as issue (issue.id)}
							<div class="mt-3 rounded-lg border border-slate-200 p-4"><p class="font-medium">{refLabel("jrn_issues", issue.id)} · terbit {dateId(issue.published_on)}</p><ul class="mt-2 space-y-2">{#each db.where("jrn_submissions", (s) => s.issue_id === issue.id && s.status === "PUBLISHED") as s (s.id)}<li class="text-sm"><span class="font-medium">{s.title}</span><span class="block text-xs text-slate-600">{s.author_name}</span></li>{:else}<li class="text-sm text-slate-500">Belum ada artikel.</li>{/each}</ul></div>
						{:else}
							<p class="mt-2 text-sm text-slate-500">Belum ada terbitan.</p>
						{/each}
					</section>
				{/each}
			{:else if sent}
				<Banner tone="success" title="Naskah diterima">Nomor naskah {sent.slice(0, 8)}. Status dapat dipantau lewat e-mail; telaah double-blind memakan waktu 4–8 minggu.</Banner>
			{:else}
				<section class="grid gap-4 rounded-lg border border-slate-200 p-5 sm:grid-cols-2">
					<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Jurnal tujuan *</span><select bind:value={form.journal} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option value="">— Pilih jurnal —</option>{#each journals as j (j.id)}<option value={j.id}>{j.name}</option>{/each}</select>{#if errors.journal}<span class="text-xs text-rose-700">{errors.journal}</span>{/if}</label>
					<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Judul *</span><input bind:value={form.title} class="min-h-11 w-full rounded-md border border-slate-300 px-3" />{#if errors.title}<span class="text-xs text-rose-700">{errors.title}</span>{/if}</label>
					<label class="text-sm sm:col-span-2"><span class="mb-1 block font-medium">Abstrak *</span><textarea bind:value={form.abstract} rows="5" class="w-full rounded-md border border-slate-300 px-3 py-2"></textarea>{#if errors.abstract}<span class="text-xs text-rose-700">{errors.abstract}</span>{/if}</label>
					<label class="text-sm"><span class="mb-1 block font-medium">Nama penulis *</span><input bind:value={form.author} class="min-h-11 w-full rounded-md border border-slate-300 px-3" />{#if errors.author}<span class="text-xs text-rose-700">{errors.author}</span>{/if}</label>
					<label class="text-sm"><span class="mb-1 block font-medium">E-mail *</span><input type="email" bind:value={form.email} class="min-h-11 w-full rounded-md border border-slate-300 px-3" />{#if errors.email}<span class="text-xs text-rose-700">{errors.email}</span>{/if}</label>
					<div class="sm:col-span-2"><span class="mb-1 block text-sm font-medium">Naskah *</span><FileInput id="jr-file" value={form.file} onChange={(v) => (form = { ...form, file: v })} accept=".docx,.pdf" invalid={!!errors.file} />{#if errors.file}<span class="text-xs text-rose-700">{errors.file}</span>{/if}</div>
					<label class="flex items-center gap-2 text-sm sm:col-span-2"><input type="checkbox" bind:checked={form.blind} class="size-4 accent-teal-700" />Telaah double-blind (identitas penulis disamarkan untuk reviewer)</label>
					<div class="sm:col-span-2"><Button variant="primary" icon="send" onclick={submit}>Kirim naskah</Button></div>
				</section>
			{/if}
		{/snippet}
	</QueryView>
</div>
