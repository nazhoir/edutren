<script lang="ts">
	// Generator modul ajar (simulasi): isian → hasil bertahap → simpan sebagai draf untuk diajukan.
	import { goto } from "$app/navigation";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { titleOf } from "../../data/titles";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";

	interface Props {
		module?: { code: string; label: string };
		view?: { label: string };
		/** Area pemanggil: admin (rute modul) atau guru (portal). */
		area?: "admin" | "guru";
	}

	const { module = { code: "teaching_modules", label: "Modul Ajar" }, view = { label: "Generator AI" }, area = "admin" }: Props = $props();
	let scheduleId = $state("");
	let topic = $state("Fungsi kuadrat dan grafiknya");
	let duration = $state(90);
	let approach = $state("Pembelajaran berbasis masalah");
	let differentiation = $state(true);
	let phase = $state<"idle" | "generating" | "done" | "error">("idle");
	let sections = $state<{ title: string; body: string }[]>([]);
	let failNext = $state(false);

	const schedules = $derived(scoped("edu_schedules", (s) => (area === "guru" ? s.employee_id === db.persona.teacherEmployeeId : true)).slice(0, 40));
	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_WRITE", area)) throw new ApiError(403, "PERMISSION_DENIED", "Generator modul ajar memerlukan izin ACADEMIC_WRITE.");
		return true;
	}, { isEmpty: () => false });

	const OUTLINE = (t: string, d: number) => [
		{ title: "Identitas", body: `Mata pelajaran ${db.get("edu_schedules", scheduleId)?.subject ?? "Matematika"} · Fase E · Alokasi ${d} menit · Topik: ${t}.` },
		{ title: "Tujuan pembelajaran", body: `Peserta didik mampu (1) mengidentifikasi bentuk umum ${t.toLowerCase()}, (2) menentukan titik puncak dan sumbu simetri, (3) menerapkannya pada masalah kontekstual.` },
		{ title: "Asesmen diagnostik", body: "Tiga soal prasyarat (persamaan linear, substitusi, membaca grafik) untuk memetakan kesiapan belajar." },
		{ title: "Langkah pembelajaran", body: `Pembuka (10 menit): apersepsi lintasan bola. Inti (${d - 25} menit): ${approach.toLowerCase()} dalam kelompok 4 orang dengan LKPD. Penutup (15 menit): refleksi dan kuis singkat.` },
		...(differentiation ? [{ title: "Diferensiasi", body: "Konten: video dan teks; proses: pendampingan kelompok yang belum tuntas; produk: poster atau presentasi." }] : []),
		{ title: "Asesmen sumatif", body: "Lima soal uraian dengan rubrik 4 level; KKTP 75." },
	];

	async function generate() {
		if (!topic.trim()) return;
		phase = "generating";
		sections = [];
		if (failNext) {
			await new Promise((r) => setTimeout(r, 900));
			phase = "error";
			failNext = false;
			return;
		}
		for (const s of OUTLINE(topic, duration)) {
			await new Promise((r) => setTimeout(r, 350));
			sections = [...sections, s];
		}
		phase = "done";
	}

	async function save() {
		const sched = db.get("edu_schedules", scheduleId);
		const res = await perform(() => db.insert("cur_teaching_modules", { schedule_id: sched?.id ?? null, study_group_id: sched?.study_group_id ?? db.persona.homeroomGroupId, subject: sched?.subject ?? "Matematika", title: `Modul Ajar: ${topic}`, content: Object.fromEntries(sections.map((s) => [s.title, s.body])), status: "DRAFT", published_lesson_id: null }), { success: "Draf modul ajar disimpan; ajukan untuk ditelaah kepala sekolah." });
		if (res.ok) await goto(area === "guru" ? `/demo/teacher/modul-ajar/${res.value.id}` : `/demo/admin/modules/teaching_modules/modul/${res.value.id}`);
	}
</script>

<PageHeader title={view.label} description="Hasil generator adalah draf: guru wajib menelaah dan menyunting sebelum mengajukan." icon="sparkles" crumbs={area === "guru" ? [{ label: "Guru", href: "/demo/teacher" }, { label: "Modul ajar", href: "/demo/teacher/modul-ajar" }, { label: view.label }] : [{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<QueryView {query} skeleton="form">
	{#snippet children()}
		<div class="grid gap-4 lg:grid-cols-[22rem_1fr]">
			<section class="space-y-3 rounded-lg border border-slate-200 bg-white p-4">
				<label class="block text-sm"><span class="mb-1 block font-medium">Jadwal (rombel & mapel)</span><select bind:value={scheduleId} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option value="">— Pilih jadwal —</option>{#each schedules as s (s.id)}<option value={s.id}>{titleOf("edu_schedules", s)}</option>{/each}</select></label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Topik *</span><input bind:value={topic} class="min-h-11 w-full rounded-md border px-3 {topic.trim() ? 'border-slate-300' : 'border-rose-400'}" />{#if !topic.trim()}<span class="text-xs text-rose-700">Topik wajib diisi.</span>{/if}</label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Alokasi (menit)</span><input type="number" min="30" max="240" bind:value={duration} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
				<label class="block text-sm"><span class="mb-1 block font-medium">Pendekatan</span><select bind:value={approach} class="min-h-11 w-full rounded-md border border-slate-300 px-3"><option>Pembelajaran berbasis masalah</option><option>Pembelajaran berbasis proyek</option><option>Discovery learning</option><option>Pembelajaran mendalam</option></select></label>
				<label class="flex items-center justify-between text-sm"><span>Sertakan diferensiasi</span><input type="checkbox" bind:checked={differentiation} class="size-4 accent-teal-700" /></label>
				<label class="flex items-center justify-between text-xs text-slate-500"><span>Simulasikan galat layanan AI</span><input type="checkbox" bind:checked={failNext} class="size-4 accent-teal-700" /></label>
				<Button variant="primary" full icon="sparkles" loading={phase === "generating"} reason={!topic.trim() ? "Isi topik lebih dulu." : null} onclick={generate}>{phase === "done" ? "Buat ulang" : "Buat modul ajar"}</Button>
			</section>
			<section class="rounded-lg border border-slate-200 bg-white p-5" aria-live="polite" aria-busy={phase === "generating"}>
				{#if phase === "idle"}
					<p class="text-sm text-slate-600">Isi formulir lalu tekan <strong>Buat modul ajar</strong>. Hasil muncul bertahap di sini.</p>
				{:else if phase === "error"}
					<Banner tone="danger" title="Layanan AI tidak merespons">Kuota atau koneksi layanan bermasalah (AI_UNAVAILABLE). Draf Anda tidak hilang; coba lagi beberapa saat lagi.</Banner>
				{:else}
					<article class="space-y-4">
						{#each sections as s (s.title)}<section><h3 class="text-sm font-semibold text-slate-900">{s.title}</h3><p class="mt-1 text-sm text-slate-700">{s.body}</p></section>{/each}
						{#if phase === "generating"}<p class="animate-pulse text-sm text-slate-500">Menyusun bagian berikutnya…</p>{/if}
					</article>
					{#if phase === "done"}
						<div class="mt-5 flex flex-wrap gap-2 border-t border-slate-100 pt-4"><Button variant="primary" icon="check" onclick={save}>Simpan sebagai draf</Button><Button icon="refresh" onclick={generate}>Buat ulang</Button></div>
					{/if}
				{/if}
			</section>
		</div>
	{/snippet}
</QueryView>
