<script lang="ts">
	// Asrama: kamar, progres tahfidz, perizinan (keluar/pulang/berobat; QR saat disetujui), kunjungan klinik.
	// Dipakai ulang portal wali. Izin pulang hanya dapat diajukan wali (santri mengajukan izin keluar/berobat).
	import { dateId, dateTimeId } from "../../core/format";
	import { enumLabel } from "../../core/labels";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import Progress from "../../ui/Progress.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import Tabs from "../../ui/Tabs.svelte";
	import PermitCard from "../../widgets/PermitCard.svelte";

	interface Props {
		studentId?: string;
		home?: string;
		/** Wali boleh mengajukan izin atas nama anak; siswa mengajukan sendiri. */
		canRequest?: boolean;
		requester?: "SANTRI" | "WALI";
		initialTab?: "tahfidz" | "izin" | "kesehatan";
	}

	const { studentId = db.persona.studentId, home = "/demo/student", canRequest = true, requester = "SANTRI", initialTab = "tahfidz" }: Props = $props();
	const KINDS = $derived(requester === "WALI" ? ["PULANG", "KELUAR", "BEROBAT"] : ["KELUAR", "BEROBAT"]);
	let picked = $state<string | null>(null);
	const tab = $derived(picked ?? initialTab);
	let requesting = $state(false);
	let form = $state({ kind: "", purpose: "", start: "2026-12-18T13:00", end: "2026-12-18T17:00" });
	const kind = $derived(form.kind || KINDS[0] || "KELUAR");
	let error = $state("");
	let qr = $state<Row | null>(null);

	const query = createQuery(() => db.first("edu_dorm_placements", (p) => p.student_id === studentId && p.status === "ACTIVE") ?? null);
	const logs = $derived(db.where("edu_tahfidz_logs", (l) => l.student_id === studentId).sort((a, b) => String(b.recorded_on).localeCompare(String(a.recorded_on))));
	const permits = $derived(db.where("edu_leave_permits", (p) => p.student_id === studentId).sort((a, b) => String(b.starts_at).localeCompare(String(a.starts_at))));
	const health = $derived(db.where("edu_health_visits", (h) => h.student_id === studentId));
	const ayat = $derived(logs.reduce((s, l) => s + Number(l.ayah_to) - Number(l.ayah_from) + 1, 0));

	async function request() {
		error = "";
		if (!form.purpose.trim()) return (error = "Keperluan wajib diisi.");
		if (form.end <= form.start) return (error = "Waktu kembali harus setelah waktu keluar.");
		const hours = (new Date(`${form.end}:00+07:00`).getTime() - new Date(`${form.start}:00+07:00`).getTime()) / 3_600_000;
		if (kind !== "PULANG" && form.end.slice(0, 10) !== form.start.slice(0, 10)) return (error = "Izin keluar/berobat harus kembali di hari yang sama; menginap memakai izin pulang (diajukan wali).");
		if (kind === "PULANG" && hours > 24 * 7) return (error = "Izin pulang maksimal 7 hari; lebih dari itu ajukan ke pengasuh lewat kantor pondok.");
		if (permits.some((p) => p.status === "REQUESTED")) return (error = "Masih ada izin yang menunggu persetujuan (PERMIT_PENDING).");
		const res = await perform(() => db.insert("edu_leave_permits", { student_id: studentId, purpose: form.purpose, starts_at: new Date(`${form.start}:00+07:00`).toISOString(), ends_at: new Date(`${form.end}:00+07:00`).toISOString(), qr_token: db.newId(), status: "REQUESTED", kind }), { success: kind === "PULANG" ? "Izin pulang diajukan; disetujui bagian keamanan & pengasuh, QR untuk penjemputan aktif setelahnya." : "Izin diajukan ke musyrif; QR aktif setelah disetujui." });
		if (res.ok) {
			requesting = false;
			form = { ...form, purpose: "" };
		}
	}
</script>

<PageHeader title="Asrama" description="Kamar, setoran hafalan, perizinan, dan kesehatan." icon="home" crumbs={[{ label: "Beranda", href: home }, { label: "Asrama" }]}>
	{#snippet actions()}{#if canRequest}<Button variant="primary" icon="door" onclick={() => (requesting = true)}>{requester === "WALI" ? "Ajukan izin pulang/keluar" : "Ajukan izin keluar"}</Button>{/if}{/snippet}
</PageHeader>

<QueryView {query} skeleton="cards" emptyTitle="Tidak tinggal di asrama" emptyDescription="Menu ini aktif untuk {demo.terms.student.toLowerCase()} yang ditempatkan di asrama.">
	{#snippet children(placement)}
		{#if placement}
			<div class="mb-4 grid gap-3 sm:grid-cols-3">
				<div class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-xs text-slate-500">Asrama</p><p class="font-semibold">{refLabel("edu_dormitories", placement.dormitory_id)}</p><p class="text-sm text-slate-600">{placement.room} · sejak {dateId(placement.starts_on)}</p></div>
				<div class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-xs text-slate-500">Hafalan tercatat</p><p class="text-2xl font-semibold tabular-nums">{ayat} ayat</p><Progress value={ayat} max={300} label="Target semester 300 ayat" /></div>
				<div class="rounded-lg border border-slate-200 bg-white p-4"><p class="text-xs text-slate-500">Izin aktif</p><p class="font-semibold">{permits.filter((p) => p.status === "APPROVED").length}</p><p class="text-xs text-slate-500">{permits.filter((p) => p.status === "REQUESTED").length} menunggu</p></div>
			</div>
		{/if}
		<Tabs tabs={[{ key: "tahfidz", label: "Tahfidz", count: logs.length }, { key: "izin", label: "Perizinan", count: permits.length }, { key: "kesehatan", label: "Kesehatan", count: health.length }]} active={tab} onChange={(k) => (picked = k)} />
		{#if tab === "tahfidz"}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">{#each logs as l (l.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm"><span class="w-28 text-slate-500">{dateId(l.recorded_on)}</span><span class="flex-1">{l.surah} ayat {l.ayah_from}–{l.ayah_to}{#if l.note}<span class="block text-xs text-amber-800">{l.note}</span>{/if}</span><span class="rounded bg-teal-50 px-2 py-0.5 text-xs font-semibold text-teal-800">{l.grade}</span></li>{:else}<li class="px-4 py-6 text-center text-sm text-slate-600">Belum ada setoran.</li>{/each}</ul>
		{:else if tab === "izin"}
			<ul class="space-y-2">{#each permits as p (p.id)}<li class="flex flex-wrap items-center gap-3 rounded-lg border border-slate-200 bg-white p-4 text-sm"><span class="min-w-0 flex-1"><span class="block font-medium">{p.purpose}</span><span class="text-xs text-slate-500">{enumLabel(p.kind ?? "KELUAR")} · {dateTimeId(p.starts_at)} – {dateTimeId(p.ends_at)}</span></span><StatusBadge value={p.status} />{#if p.status === "APPROVED"}<Button size="sm" icon="qr" onclick={() => (qr = p)}>Tampilkan QR</Button>{/if}</li>{:else}<li class="rounded-lg border border-dashed border-slate-300 p-6 text-center text-sm text-slate-600">Belum ada izin.</li>{/each}</ul>
		{:else}
			<ul class="space-y-2">{#each health as h (h.id)}<li class="rounded-lg border border-slate-200 bg-white p-4 text-sm"><p class="font-medium">{h.complaint}</p><p class="text-slate-600">{h.treatment}</p><p class="text-xs text-slate-500">{dateTimeId(h.visited_at)}{h.referred ? " · dirujuk ke puskesmas" : ""}</p></li>{:else}<li class="rounded-lg border border-dashed border-slate-300 p-6 text-center text-sm text-slate-600">Tidak ada catatan kesehatan.</li>{/each}</ul>
		{/if}
	{/snippet}
</QueryView>

<Dialog open={requesting} title="Ajukan izin" onClose={() => (requesting = false)}>
	<div class="space-y-3">
		<fieldset><legend class="mb-1 text-sm font-medium">Jenis izin</legend><div class="flex flex-wrap gap-2">{#each KINDS as k (k)}<label class="flex min-h-10 items-center gap-2 rounded-md border px-3 text-sm {kind === k ? 'border-teal-600 bg-teal-50' : 'border-slate-300'}"><input type="radio" name="permit-kind" value={k} checked={kind === k} onchange={() => (form.kind = k)} class="accent-teal-700" />{enumLabel(k)}</label>{/each}</div></fieldset>
		<label class="block text-sm"><span class="mb-1 block font-medium">Keperluan *</span><input bind:value={form.purpose} class="min-h-11 w-full rounded-md border border-slate-300 px-3" placeholder={kind === "PULANG" ? "mis. acara keluarga, libur semester" : kind === "BEROBAT" ? "mis. kontrol gigi ke klinik" : "mis. membeli kitab"} /></label>
		<div class="grid gap-3 sm:grid-cols-2"><label class="text-sm"><span class="mb-1 block font-medium">Keluar</span><input type="datetime-local" bind:value={form.start} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label><label class="text-sm"><span class="mb-1 block font-medium">Kembali</span><input type="datetime-local" bind:value={form.end} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label></div>
		{#if error}<p class="text-sm text-rose-700" role="alert">{error}</p>{/if}
		<Banner tone="info">{kind === "PULANG" ? "Izin pulang maksimal 7 hari, dijemput wali yang terdaftar; tunjukkan QR di pos keamanan." : "Kembali di hari yang sama sebelum waktu yang ditentukan; wali menerima notifikasi."}{#if requester === "SANTRI"} Izin pulang diajukan oleh wali.{/if}</Banner>
	</div>
	{#snippet footer()}<Button onclick={() => (requesting = false)}>Batal</Button><Button variant="primary" icon="send" onclick={request}>Ajukan</Button>{/snippet}
</Dialog>
<Dialog open={!!qr} title="QR izin" size="sm" onClose={() => (qr = null)}>
	{#if qr}<PermitCard permit={qr} />{/if}
</Dialog>
