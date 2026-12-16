<script lang="ts">
	// PKL: penempatan dan jurnal harian (foto + lokasi), divalidasi pembimbing industri lewat tautan bertoken.
	import { DEMO_TODAY, dateId, isoDate } from "../../core/format";
	import { db } from "../../data/db.svelte";
	import { refLabel } from "../../data/titles";
	import { createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import EmptyState from "../../ui/EmptyState.svelte";
	import FileInput from "../../ui/form/FileInput.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";

	let preview = $state(false);
	let activity = $state("");
	let photo = $state<string | null>(null);
	let error = $state("");
	// Persona siswa kelas X belum PKL; pratinjau memakai penempatan siswa kelas XI agar alurnya terlihat.
	const query = createQuery(() => {
		const own = db.first("ind_pkl_placements", (p) => p.student_id === db.persona.studentId);
		return own ?? (preview ? db.first("ind_pkl_placements", (p) => p.status === "ACTIVE") ?? null : null);
	}, { isEmpty: () => false });
	const journals = $derived(query.data ? db.where("ind_pkl_daily_journals", (j) => j.placement_id === query.data?.id).sort((a, b) => String(b.journal_date).localeCompare(String(a.journal_date))) : []);
	const today = isoDate(DEMO_TODAY);

	async function save() {
		error = "";
		if (activity.trim().length < 15) return (error = "Uraikan kegiatan minimal 15 karakter.");
		if (journals.some((j) => j.journal_date === today)) return (error = "Jurnal hari ini sudah diisi (JOURNAL_EXISTS).");
		const placement = query.data;
		if (!placement) return;
		const res = await perform(() => db.insert("ind_pkl_daily_journals", { placement_id: placement.id, journal_date: today, activity, photo_key: photo, latitude: -6.9, longitude: 107.6, validation_token: db.newId(), validated_at: null, status: "PENDING" }), { success: "Jurnal tersimpan; pembimbing industri menerima tautan validasi." });
		if (res.ok) {
			activity = "";
			photo = null;
		}
	}
</script>

<PageHeader title="Praktik Kerja Lapangan" description="Isi jurnal harian sebelum pukul 20.00; pembimbing industri memvalidasi tanpa perlu akun." icon="briefcase" crumbs={[{ label: "Beranda", href: "/demo/student" }, { label: "PKL" }]} />

<QueryView {query} skeleton="cards">
	{#snippet children(placement)}
		{#if !placement}
			<EmptyState icon="briefcase" title="Belum ada penempatan PKL" description="PKL dimulai di kelas XI. Penempatan diatur Hubungan Industri; Anda akan diberi tahu bila sudah ditetapkan.">
				<Button onclick={() => (preview = true)}>Lihat contoh alur PKL</Button>
			</EmptyState>
		{:else}
			{#if placement.student_id !== db.persona.studentId}<div class="mb-3"><Banner tone="info">Pratinjau memakai data PKL {refLabel("mod_students", placement.student_id)}.</Banner></div>{/if}
			<section class="mb-4 grid gap-3 rounded-lg border border-slate-200 bg-white p-4 sm:grid-cols-4 text-sm">
				<div><p class="text-xs text-slate-500">Mitra</p><p class="font-medium">{refLabel("ind_partners_dudi", placement.partner_id)}</p></div>
				<div><p class="text-xs text-slate-500">Periode</p><p>{dateId(placement.starts_on)} – {dateId(placement.ends_on)}</p></div>
				<div><p class="text-xs text-slate-500">Pembimbing industri</p><p>{placement.mentor_name}</p></div>
				<div><p class="text-xs text-slate-500">Status</p><StatusBadge value={placement.status} /></div>
			</section>
			{#if placement.status === "ACTIVE"}
				<section class="mb-4 space-y-3 rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Jurnal hari ini</h2>
					<textarea bind:value={activity} rows="3" class="w-full rounded-md border px-3 py-2 text-sm {error ? 'border-rose-400' : 'border-slate-300'}" placeholder="Apa yang Anda kerjakan dan pelajari hari ini?" aria-label="Kegiatan hari ini"></textarea>
					<FileInput id="pkl-photo" value={photo} onChange={(v) => (photo = v)} accept="image/*" />
					{#if error}<p class="text-sm text-rose-700" role="alert">{error}</p>{/if}
					<Button variant="primary" icon="check" onclick={save}>Simpan jurnal</Button>
				</section>
			{/if}
			<ul class="divide-y divide-slate-100 rounded-lg border border-slate-200 bg-white">{#each journals as j (j.id)}<li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm"><span class="w-28 text-slate-500">{dateId(j.journal_date)}</span><span class="flex-1">{j.activity}</span><StatusBadge value={j.status} /></li>{:else}<li class="px-4 py-6 text-center text-sm text-slate-600">Belum ada jurnal.</li>{/each}</ul>
		{/if}
	{/snippet}
</QueryView>
