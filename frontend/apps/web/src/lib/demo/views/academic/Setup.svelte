<script lang="ts">
	// Pengaturan akademik lembaga aktif: tahun ajaran & semester aktif, mapel, penugasan, jam, ruang,
	// kalender, kebijakan penilaian, dan daftar periksa persiapan tahun ajaran baru.
	import { dateId } from "../../core/format";
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { ALL_UNITS, unitName } from "../../data/units";
	import { ACTIONS, type RowAction } from "../../data/workflows";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery } from "../../state/query.svelte";
	import ActionDialog from "../../ui/ActionDialog.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import Dialog from "../../ui/Dialog.svelte";
	import Icon from "../../ui/Icon.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import StatusBadge from "../../ui/StatusBadge.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	let choosing = $state(false);
	let target = $state<Row[]>([]);
	let action = $state<RowAction | null>(null);
	const base = $derived(`/demo/admin/modules/${module.code}`);
	const category = $derived(demo.institution);

	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Pengaturan akademik memerlukan izin ACADEMIC_READ.");
		if (demo.activeUnitId === ALL_UNITS) throw new ApiError(422, "UNIT_REQUIRED", "Pilih satu lembaga di bilah atas; tahun ajaran dan semester diatur per lembaga.");
		const years = scoped("edu_academic_years");
		const periods = scoped("edu_academic_periods").sort((a, b) => String(b.starts_on).localeCompare(String(a.starts_on)));
		return { years, periods, activeYear: years.find((y) => y.status === "ACTIVE"), activePeriod: periods.find((p) => p.is_active === true) };
	});

	function activate(period: Row) {
		const act = ACTIONS.edu_academic_periods?.find((a) => a.key === "activate");
		if (!act) return;
		choosing = false;
		target = [period];
		action = act;
	}

	const cards = $derived.by(() => {
		const subjects = scoped("edu_subjects", (s) => s.status === "ACTIVE").length;
		const assignments = scoped("edu_teaching_assignments", (a) => a.status === "ACTIVE");
		const teachers = scoped("mod_employees", (e) => e.status === "ACTIVE" && /Guru|Ustadz|Dosen/.test(String(e.position)));
		const unassigned = teachers.filter((t) => !assignments.some((a) => a.employee_id === t.id)).length;
		const curriculum = scoped("cur_curricula")[0];
		const isCourse = category === "NON_FORMAL";
		const isPt = category === "HIGHER_ED";
		return [
			...(isCourse || isPt ? [] : [{ label: category === "PESANTREN" ? "Mapel diniyah & kitab" : "Mata pelajaran", value: `${subjects} aktif`, icon: "book", href: `${base}/mapel` }]),
			...(isCourse || isPt ? [] : [{ label: "Penugasan mengajar", value: `${assignments.length} penugasan`, sub: unassigned ? `${unassigned} guru belum ditugaskan` : "Semua guru ditugaskan", warn: unassigned > 0, icon: "briefcase", href: `${base}/penugasan` }]),
			...(isCourse || isPt ? [] : [{ label: "Jam pelajaran", value: `${scoped("edu_time_slots").length} slot`, icon: "clock", href: `${base}/jam-pelajaran` }]),
			...(isPt ? [{ label: "Mata kuliah", value: `${scoped("pt_courses", (c) => c.status === "ACTIVE").length} MK`, icon: "book", href: `${base}/mata-kuliah` }, { label: "Kelas kuliah semester ini", value: `${scoped("pt_class_offerings", (o) => o.status === "OPEN").length} kelas`, icon: "users", href: `${base}/kelas-kuliah` }] : []),
			...(isCourse ? [{ label: "Program kursus", value: `${scoped("crs_programs", (p) => p.status === "ACTIVE").length} program`, icon: "award", href: "/demo/admin/modules/courses/program" }] : []),
			{ label: "Ruang", value: `${scoped("edu_rooms").length} ruang`, sub: `${scoped("edu_rooms", (r) => r.status === "MAINTENANCE").length} dalam perbaikan`, icon: "door", href: `${base}/ruang` },
			{ label: "Kalender akademik", value: `${scoped("edu_calendar_events").length} agenda`, icon: "calendar", href: `${base}/kalender` },
			{ label: "Kebijakan penilaian", value: String(curriculum?.name ?? "Belum diatur"), icon: "shield-check", href: `${base}/kebijakan-penilaian` },
			...(isCourse || isPt ? [] : [{ label: "Rombel / kelas", value: `${scoped("edu_study_groups").length} rombel`, icon: "users", href: `${base}/rombel` }]),
		];
	});

	const checklist = $derived.by(() => {
		const next = scoped("edu_academic_years", (y) => y.status === "PLANNED")[0];
		const promotion = scoped("edu_promotion_batches", (b) => b.kind === "KENAIKAN").sort((a, b) => String(b.created_at).localeCompare(String(a.created_at)))[0];
		const periods = !!next && scoped("edu_academic_periods", (p) => p.academic_year_id === next?.id).length > 0;
		const yearStep = { done: !!next, label: `Buat tahun ajaran berikutnya${next ? ` (${String(next.name)})` : ""}`, href: `${base}/tahun-ajaran` };
		// Langkah pergantian periode berbeda per jenis lembaga (PT: yudisium & kelas kuliah; kursus: angkatan baru).
		if (category === "HIGHER_ED")
			return [
				yearStep,
				{ done: periods, label: "Atur semester ganjil & genap tahun akademik berikutnya", href: `${base}/periode` },
				{ done: false, label: "Tetapkan status semester mahasiswa (aktif/cuti/non-aktif) & yudisium", href: `${base}/status-semester` },
				{ done: false, label: "Buka kelas kuliah & tetapkan dosen pengampu", href: `${base}/kelas-kuliah` },
				{ done: false, label: "Buka pengisian KRS & perwalian dosen PA", href: `${base}/krs` },
				{ done: false, label: "Aktifkan semester baru (awal perkuliahan)", href: `${base}/periode` },
			];
		if (category === "NON_FORMAL")
			return [
				{ done: periods || !!next, label: "Buat gelombang/periode berikutnya", href: `${base}/periode` },
				{ done: false, label: "Buka angkatan baru per program", href: "/demo/admin/modules/courses/angkatan" },
				{ done: false, label: "Tetapkan instruktur & jadwal sesi", href: "/demo/admin/modules/courses/sesi" },
				{ done: false, label: "Aktifkan periode baru", href: `${base}/periode` },
			];
		return [
			yearStep,
			{ done: periods, label: "Atur semester ganjil & genap tahun berikutnya", href: `${base}/periode` },
			{ done: promotion?.status === "APPLIED" && String(promotion?.academic_year_to) === String(next?.name ?? ""), label: category === "PESANTREN" ? "Terapkan kenaikan marhalah & kelulusan" : "Terapkan kenaikan kelas & kelulusan", href: `${base}/kenaikan` },
			{ done: false, label: category === "PESANTREN" ? "Salin struktur kelas diniyah & tetapkan wali kelas" : "Salin struktur rombel & tetapkan wali kelas", href: `${base}/rombel` },
			{ done: false, label: "Tetapkan penugasan mengajar & jabatan tambahan", href: `${base}/penugasan` },
			{ done: false, label: "Susun jadwal pekanan dari penugasan", href: `${base}/jadwal-pekanan` },
			{ done: false, label: "Aktifkan semester baru (hari pertama sekolah)", href: `${base}/periode` },
		];
	});
</script>

<PageHeader title={view.label} description="Atur tahun ajaran, semester aktif, mapel, penugasan, jam, ruang, kalender, dan kebijakan penilaian {unitName(demo.activeUnitId)}." icon="settings" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: base }, { label: view.label }]} />

<QueryView {query} skeleton="cards">
	{#snippet children(d)}
		<section class="mb-4 grid gap-3 md:grid-cols-2">
			<div class="rounded-lg border border-slate-200 bg-white p-4">
				<p class="text-xs font-semibold tracking-wide text-slate-500 uppercase">Tahun ajaran aktif</p>
				<p class="mt-1 text-2xl font-semibold text-slate-900">{d.activeYear?.name ?? "—"}</p>
				<p class="text-sm text-slate-600">{d.activeYear ? `${dateId(d.activeYear.starts_on)} – ${dateId(d.activeYear.ends_on)}` : "Belum ada tahun ajaran aktif."}</p>
				<div class="mt-3 flex flex-wrap gap-2"><Button size="sm" href="{base}/tahun-ajaran">Kelola tahun ajaran</Button></div>
			</div>
			<div class="rounded-lg border border-teal-200 bg-teal-50/60 p-4">
				<p class="text-xs font-semibold tracking-wide text-teal-800 uppercase">Semester aktif</p>
				<p class="mt-1 text-2xl font-semibold text-slate-900">{d.activePeriod?.name ?? "Belum ada"}</p>
				<p class="text-sm text-slate-600">{d.activePeriod ? `${dateId(d.activePeriod.starts_on)} – ${dateId(d.activePeriod.ends_on)}` : "Aktifkan satu semester agar jadwal, presensi, dan nilai dapat diisi."}</p>
				<div class="mt-3 flex flex-wrap gap-2">{#if demo.can("ACADEMIC_WRITE")}<Button size="sm" variant="primary" icon="refresh" onclick={() => (choosing = true)}>Ganti semester aktif</Button>{/if}<Button size="sm" href="{base}/periode">Semua semester</Button></div>
			</div>
		</section>
		<div class="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
			{#each cards as c (c.label)}
				<a href={c.href} class="group flex min-w-0 items-start gap-3 rounded-lg border border-slate-200 bg-white p-3 hover:border-teal-300 hover:bg-teal-50/40">
					<span class="grid size-9 shrink-0 place-items-center rounded-md bg-slate-100 text-slate-600 group-hover:bg-teal-100 group-hover:text-teal-800"><Icon name={c.icon} size={17} /></span>
					<span class="min-w-0"><span class="block text-xs text-slate-500">{c.label}</span><span class="block text-sm font-semibold break-words text-slate-900">{c.value}</span>{#if "sub" in c && c.sub}<span class="block text-xs {'warn' in c && c.warn ? 'text-amber-800' : 'text-slate-500'}">{c.sub}</span>{/if}</span>
				</a>
			{/each}
		</div>
		{#if category !== "NON_FORMAL"}
			<section class="mt-4 rounded-lg border border-slate-200 bg-white p-4" aria-labelledby="ck-title">
				<h2 id="ck-title" class="text-sm font-semibold text-slate-900">Persiapan tahun ajaran baru</h2>
				<ol class="mt-3 space-y-2">
					{#each checklist as step, i (step.label)}
						<li class="flex items-center gap-3"><span class="grid size-7 shrink-0 place-items-center rounded-full text-xs font-semibold {step.done ? 'bg-emerald-600 text-white' : 'bg-slate-100 text-slate-600'}">{#if step.done}<Icon name="check" size={14} />{:else}{i + 1}{/if}</span><a href={step.href} class="min-w-0 flex-1 text-sm hover:text-teal-800 {step.done ? 'text-slate-500 line-through' : 'text-slate-800'}">{step.label}</a><Icon name="chevron-right" size={16} class="text-slate-400" /></li>
					{/each}
				</ol>
			</section>
		{/if}
		<Dialog open={choosing} title="Ganti semester aktif" description="Hanya satu semester aktif per lembaga. Semester lama tetap bisa dibuka untuk laporan." onClose={() => (choosing = false)}>
			<ul class="divide-y divide-slate-100">
				{#each d.periods as p (p.id)}
					<li class="flex flex-wrap items-center gap-2 py-2.5">
						<span class="min-w-0 flex-1"><span class="block text-sm font-medium">{p.name}</span><span class="block text-xs text-slate-500">{dateId(p.starts_on)} – {dateId(p.ends_on)}</span></span>
						{#if p.is_active}<StatusBadge value="ACTIVE" />{:else}<Button size="sm" onclick={() => activate(p)}>Aktifkan</Button>{/if}
					</li>
				{/each}
			</ul>
			<div class="mt-3"><Banner tone="warning">Mengganti semester memindahkan jadwal, presensi, nilai, dan rapor baru ke semester itu. Pastikan nilai semester sebelumnya sudah final.</Banner></div>
		</Dialog>
		<ActionDialog table="edu_academic_periods" rows={target} {action} onClose={() => (action = null)} />
	{/snippet}
</QueryView>
