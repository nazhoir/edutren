<script lang="ts">
	// Ajuan surat dari portal (guru/pegawai, siswa/santri/mahasiswa, wali): pilih jenis surat yang dapat
	// diajukan, isi keperluan & tanggal dibutuhkan, pantau status, unduh setelah ditandatangani.
	import { dateId, dateTimeId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Timeline from "../../ui/Timeline.svelte";

	interface Props {
		kind: "GURU" | "SISWA" | "WALI";
		requesterName: string;
		studentId?: string | null;
		unitId: string;
		crumbs: { label: string; href?: string }[];
	}

	const { kind, requesterName, studentId = null, unitId, crumbs }: Props = $props();
	const STEPS = ["SUBMITTED", "PROCESSING", "APPROVED", "SIGNED", "DONE"];
	let open = $state(false);
	let form = $state({ template: "", purpose: "", needed: "2026-12-18" });
	let formError = $state("");
	let detail = $state<Row | null>(null);

	const templates = $derived(db.where("ltr_templates", (t) => t.scope_id === unitId && t.status === "ACTIVE" && t.requestable === true && (kind === "GURU" ? t.category === "TUGAS" || t.category === "KETERANGAN" : t.category !== "TUGAS")));
	const query = createQuery(() => db.where("ltr_requests", (r) => (kind === "GURU" ? r.requester_kind === "GURU" && r.requester_name === requesterName : r.student_id === studentId)).sort((a, b) => String(b.created_at).localeCompare(String(a.created_at))), { isEmpty: (rows) => rows.length === 0 });

	async function submit() {
		if (!form.template) return void (formError = "Pilih jenis surat.");
		if (form.purpose.trim().length < 5) return void (formError = "Tulis keperluan surat (min. 5 karakter).");
		const res = await perform(() => db.insert("ltr_requests", { scope_type: "INSTITUTION", scope_id: unitId, request_number: `AJS/2026/${String(db.count("ltr_requests") + 1).padStart(4, "0")}`, template_id: form.template, requester_kind: kind, requester_name: requesterName, student_id: studentId, purpose: form.purpose, needed_by: form.needed, letter_id: null, status: "SUBMITTED", note: null }), { success: "Ajuan terkirim ke tata usaha; status dapat dipantau di halaman ini." });
		if (res.ok) {
			open = false;
			form = { template: "", purpose: "", needed: "2026-12-18" };
		}
	}
</script>

<PageHeader title="Ajuan surat" description="Ajukan surat keterangan, rekomendasi, izin, atau surat tugas tanpa datang ke TU. Surat bertanda tangan elektronik dapat diunduh di sini." icon="file-signature" {crumbs}>
	{#snippet actions()}<Button variant="primary" icon="plus" onclick={() => (open = true)}>Ajukan surat</Button>{/snippet}
</PageHeader>

<QueryView {query} skeleton="list" emptyTitle="Belum ada ajuan" emptyDescription="Ajuan surat Anda akan tampil di sini beserta statusnya.">
	{#snippet children(rows)}
		<ul class="space-y-3">
			{#each rows as r (r.id)}
				{@const tpl = db.get("ltr_templates", r.template_id)}
				{@const step = STEPS.indexOf(String(r.status))}
				{@const letter = db.get("mod_letters", r.letter_id)}
				<li class="rounded-lg border border-slate-200 bg-white p-4">
					<div class="flex flex-wrap items-start gap-2"><span class="min-w-0 flex-1"><span class="block text-sm font-semibold">{tpl?.name ?? "Surat"}</span><span class="block text-xs text-slate-500">{r.request_number} · {r.purpose} · dibutuhkan {r.needed_by ? dateId(r.needed_by) : "—"}</span></span><StatusBadge value={r.status} /></div>
					{#if r.status === "REJECTED"}
						<p class="mt-2 text-sm text-rose-800">Ditolak: {r.note ?? "hubungi TU"}</p>
					{:else}
						<ol class="mt-3 grid grid-cols-5 gap-1 text-center text-[11px]">{#each ["Diajukan", "Diproses TU", "Disetujui", "Ditandatangani", "Siap diunduh"] as label, i (label)}<li class="rounded px-1 py-1.5 {i <= step ? 'bg-teal-700 text-white' : 'bg-slate-100 text-slate-500'}">{label}</li>{/each}</ol>
					{/if}
					<div class="mt-3 flex flex-wrap gap-2">
						{#if (r.status === "SIGNED" || r.status === "DONE") && letter}<Button size="sm" variant="primary" icon="download" onclick={() => window.print()}>Unduh PDF ({String(letter.letter_number)})</Button>{/if}
						<Button size="sm" variant="ghost" onclick={() => (detail = r)}>Riwayat</Button>
					</div>
				</li>
			{/each}
		</ul>
	{/snippet}
</QueryView>

<Dialog open={open} title="Ajukan surat" description="Diproses tata usaha, disetujui pimpinan, ditandatangani elektronik." onClose={() => (open = false)}>
	<div class="space-y-3">
		{#if templates.length === 0}<Banner tone="info">Belum ada jenis surat yang dapat diajukan dari portal di lembaga ini.</Banner>{/if}
		<fieldset><legend class="mb-1 text-sm font-medium">Jenis surat <span class="text-rose-600">*</span></legend><div class="space-y-2">{#each templates as t (t.id)}<label class="flex cursor-pointer items-start gap-2 rounded-md border p-2.5 text-sm {form.template === t.id ? 'border-teal-600 bg-teal-50' : 'border-slate-200'}"><input type="radio" name="lr-tpl" value={t.id} checked={form.template === t.id} onchange={() => (form.template = t.id)} class="mt-1 accent-teal-700" /><span><span class="block font-medium">{t.name}</span><span class="block text-xs text-slate-500">{enumLabel(t.category)} · ditandatangani {t.signer_role}</span></span></label>{/each}</div></fieldset>
		<label class="block text-sm"><span class="mb-1 block font-medium">Keperluan <span class="text-rose-600">*</span></span><input bind:value={form.purpose} placeholder="mis. pengajuan beasiswa PIP" class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		<label class="block text-sm"><span class="mb-1 block font-medium">Dibutuhkan paling lambat</span><input type="date" bind:value={form.needed} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
		{#if formError}<p class="text-sm text-rose-700" role="alert">{formError}</p>{/if}
	</div>
	{#snippet footer()}<Button onclick={() => (open = false)}>Batal</Button><Button variant="primary" icon="send" onclick={submit}>Kirim ajuan</Button>{/snippet}
</Dialog>
<Dialog open={!!detail} title="Riwayat ajuan {detail?.request_number ?? ''}" onClose={() => (detail = null)}>
	{#if detail}<p class="mb-2 text-sm text-slate-600">Diajukan {dateTimeId(detail.created_at)}</p><Timeline rows={db.where("core_audit_logs", (l) => l.entity_id === detail?.id)} limit={10} />{/if}
</Dialog>
