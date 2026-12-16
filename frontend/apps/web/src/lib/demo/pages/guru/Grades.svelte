<script lang="ts">
	// Penilaian guru sesuai lembaga penugasan aktif: Kurikulum Merdeka (SMA/SMP), nilai diniyah berpredikat
	// (pondok), nilai huruf mutu (STAI), atau kompetensi per unit (LKP).
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { demo } from "../../state/demo.svelte";
	import { createQuery } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import CompetencyMatrix from "../../widgets/CompetencyMatrix.svelte";
	import GradebookGrid from "../../widgets/GradebookGrid.svelte";
	import LectureGrades from "../../widgets/LectureGrades.svelte";
	import MerdekaGradebook from "../../widgets/MerdekaGradebook.svelte";
	import { myGroups, subject } from "./ctx";

	const category = $derived(demo.institution);
	let selected = $state("");

	interface Option {
		id: string;
		label: string;
		sub: string;
	}

	const query = createQuery((): Option[] => {
		const me = db.persona.teacherEmployeeId;
		if (category === "HIGHER_ED") {
			return db.where("pt_class_offerings", (o) => o.lecturer_employee_id === me && o.status === "OPEN").map((o) => {
				const c = db.get("pt_courses", o.course_id);
				return { id: o.id, label: `${String(c?.name)} ${String(o.class_name)}`, sub: `${String(c?.code)} · ${String(c?.sks)} SKS · ${db.count("pt_grades", (g) => g.offering_id === o.id)} mahasiswa` };
			});
		}
		if (category === "NON_FORMAL") {
			return db.where("crs_batches", (b) => b.instructor_employee_id === me && (b.status === "RUNNING" || b.status === "FINISHED")).map((b) => ({ id: b.id, label: String(db.get("crs_programs", b.program_id)?.name), sub: String(b.name) }));
		}
		return myGroups()
			.filter((g) => db.count("grd_components", (c) => c.study_group_id === g.id && c.subject === subject()) > 0)
			.map((g: Row) => ({ id: g.id, label: String(g.name), sub: subject() }));
	}, { isEmpty: (rows) => rows.length === 0 });

	const current = $derived(query.data?.find((o) => o.id === selected) ?? query.data?.[0]);
	const title = $derived(category === "HIGHER_ED" ? "Nilai mata kuliah" : category === "NON_FORMAL" ? "Penilaian kompetensi" : category === "PESANTREN" ? `Nilai diniyah — ${subject()}` : `Penilaian ${subject()}`);
	const description = $derived(
		category === "HIGHER_ED"
			? "Input tugas, UTS, UAS, partisipasi; huruf mutu dihitung otomatis lalu difinalkan ke KHS."
			: category === "NON_FORMAL"
				? "Nilai per unit kompetensi; ≥ 70 kompeten. Peserta kompeten di semua unit berhak sertifikat."
				: category === "PESANTREN"
					? "Muhafadzah 25%, syafahi 25%, tahriri 50%; predikat mumtaz–rasib."
					: "Kurikulum Merdeka: formatif per TP sebagai umpan balik, sumatif lingkup materi & SAS menjadi nilai rapor dengan deskripsi capaian otomatis.",
	);
</script>

<PageHeader {title} {description} icon="table" crumbs={[{ label: "Beranda", href: "/demo/teacher" }, { label: title }]} />

<QueryView {query} skeleton="table" emptyTitle="Belum ada kelas untuk dinilai" emptyDescription="Asesmen dibuat oleh kurikulum/kaprodi/kepala program untuk penugasan Anda.">
	{#snippet children(options)}
		<div class="mb-3 flex flex-wrap gap-2" role="tablist" aria-label="Kelas">
			{#each options as o (o.id)}<button type="button" role="tab" aria-selected={current?.id === o.id} class="min-h-10 rounded-full px-4 text-left text-sm {current?.id === o.id ? 'bg-teal-700 text-white' : 'bg-white text-slate-700 ring-1 ring-slate-300'}" onclick={() => (selected = o.id)}>{o.label}<span class="ml-1 text-xs opacity-80">{o.sub}</span></button>{/each}
		</div>
		{#if current}
			{#key current.id}
				{#if category === "HIGHER_ED"}<LectureGrades offeringId={current.id} />
				{:else if category === "NON_FORMAL"}<CompetencyMatrix batchId={current.id} area="guru" />
				{:else if category === "PESANTREN"}<GradebookGrid groupId={current.id} subject={subject()} area="guru" predicate />
				{:else}<MerdekaGradebook groupId={current.id} subject={subject()} area="guru" />{/if}
			{/key}
		{/if}
		{#if category === "FORMAL"}<div class="mt-4"><Banner tone="info">Nilai di bawah KKTP mendapat tindak lanjut remedial; di atas 80 diberi pengayaan. Setelah dikunci, nilai & deskripsi masuk rapor wali kelas.</Banner></div>{/if}
	{/snippet}
</QueryView>
