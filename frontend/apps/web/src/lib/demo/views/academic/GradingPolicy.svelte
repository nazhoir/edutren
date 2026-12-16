<script lang="ts">
	// Kebijakan penilaian per jenis lembaga, mengacu regulasi yang berlaku:
	// - Sekolah: Kurikulum Merdeka (Permendikbudristek 12/2024 jo. Permendikdasmen 13/2025), Standar Penilaian
	//   (Permendikbudristek 21/2022), Panduan Pembelajaran & Asesmen — formatif tidak masuk nilai rapor,
	//   sumatif lingkup materi + SAS/SAT, KKTP (pengganti KKM), deskripsi capaian, kokurikuler, ekstrakurikuler.
	// - Pesantren: predikat mumtaz–rasib, bobot muhafadzah/syafahi/tahriri, ujian tahfidz.
	// - Perguruan tinggi: SN-Dikti (Permendikbudristek 53/2023) — huruf mutu & bobot, IPS/IPK, batas SKS, predikat lulus.
	// - Kursus: unit kompetensi SKKNI, Kompeten/Belum Kompeten, predikat sertifikat.
	import type { Row } from "../../core/types";
	import { db } from "../../data/db.svelte";
	import { scoped } from "../../data/scope";
	import { PT_SCALE, pesantrenPredicate, ptLetter } from "../../data/seed/helpers";
	import { demo } from "../../state/demo.svelte";
	import { ApiError, createQuery, perform } from "../../state/query.svelte";
	import Banner from "../../ui/Banner.svelte";
	import Button from "../../ui/Button.svelte";
	import PageHeader from "../../ui/PageHeader.svelte";
	import QueryView from "../../ui/QueryView.svelte";
	import type { CustomViewProps } from "../index";

	const { module, view }: CustomViewProps = $props();
	const category = $derived(demo.institution);
	const canWrite = $derived(demo.can("ACADEMIC_WRITE"));

	const query = createQuery(() => {
		if (!demo.can("ACADEMIC_READ")) throw new ApiError(403, "PERMISSION_DENIED", "Memerlukan izin ACADEMIC_READ.");
		const curricula = scoped("cur_curricula");
		const main = curricula.find((c) => c.framework_type !== "K13") ?? curricula[0];
		if (!main) throw new ApiError(404, "NOT_FOUND", "Kurikulum lembaga belum diatur.");
		return main;
	});

	// Formulir kebijakan sekolah (Merdeka)
	let lm = $state(60);
	let sas = $state(40);
	let kktp = $state(75);
	let maxBelow = $state(3);
	let minAttendance = $state(85);
	// Kalkulator pratinjau
	let calc = $state({ s1: 82, s2: 68, sas: 74, m: 85, sy: 78, t: 66, tugas: 80, uts: 72, uas: 76, part: 90 });

	const merdekaScore = $derived(Math.round((((calc.s1 + calc.s2) / 2) * lm + calc.sas * sas) / Math.max(1, lm + sas)));
	const diniyahScore = $derived(Math.round(calc.m * 0.25 + calc.sy * 0.25 + calc.t * 0.5));
	const ptScore = $derived(Math.round((calc.tugas * 0.25 + calc.uts * 0.3 + calc.uas * 0.35 + calc.part * 0.1) * 100) / 100);

	function kktpLabel(score: number): string {
		if (score <= 60) return "Belum mencapai — remedial seluruh bagian";
		if (score <= 70) return "Belum mencapai — remedial bagian yang diperlukan";
		if (score <= 80) return "Sudah mencapai — tidak perlu remedial";
		return "Di atas ketuntasan — pengayaan/tantangan";
	}

	async function save(curriculum: Row) {
		if (lm + sas !== 100) {
			demo.toast("Bobot harus berjumlah 100%", "danger", `Sumatif lingkup materi ${lm}% + SAS ${sas}% = ${lm + sas}%.`);
			return;
		}
		const config = { ...((curriculum.grading_scale_config as Record<string, unknown>) ?? {}), bobot: { sumatif_lm: lm, sas }, kktp, kenaikan: { maks_mapel_di_bawah_kktp: maxBelow, min_kehadiran_pct: minAttendance } };
		await perform(() => db.update("cur_curricula", curriculum.id, { grading_scale_config: config }), { success: "Kebijakan penilaian disimpan; nilai rapor dihitung ulang saat buku nilai dibuka." });
	}
</script>

<PageHeader title={view.label} description="Aturan penilaian {demo.unitName}: komponen, bobot, ketuntasan, predikat, dan kriteria kenaikan/kelulusan." icon="shield-check" crumbs={[{ label: "Admin", href: "/demo/admin" }, { label: module.label, href: `/demo/admin/modules/${module.code}` }, { label: view.label }]} />

<QueryView {query} skeleton="form">
	{#snippet children(curriculum)}
		<p class="mb-3 text-sm text-slate-700">Kurikulum: <b>{curriculum.name}</b></p>
		{#if category === "FORMAL"}
			<div class="grid gap-4 lg:grid-cols-2">
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Komponen nilai rapor (Kurikulum Merdeka)</h2>
					<ul class="mt-2 space-y-1.5 text-sm text-slate-700">
						<li><b>Asesmen formatif</b> — umpan balik per tujuan pembelajaran (TP): <i>tercapai / perlu bimbingan / belum</i>. <span class="text-slate-500">Tidak masuk nilai rapor.</span></li>
						<li><b>Sumatif lingkup materi</b> — per kelompok TP, nilai 0–100.</li>
						<li><b>Sumatif akhir semester (SAS)</b> / akhir tahun (SAT) — nilai 0–100.</li>
					</ul>
					<div class="mt-3 grid gap-3 sm:grid-cols-2">
						<label class="text-sm"><span class="mb-1 block font-medium">Bobot sumatif lingkup materi (%)</span><input type="number" min="0" max="100" bind:value={lm} disabled={!canWrite} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
						<label class="text-sm"><span class="mb-1 block font-medium">Bobot SAS (%)</span><input type="number" min="0" max="100" bind:value={sas} disabled={!canWrite} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
						<label class="text-sm"><span class="mb-1 block font-medium">KKTP bawaan</span><input type="number" min="0" max="100" bind:value={kktp} disabled={!canWrite} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					</div>
					{#if lm + sas !== 100}<p class="mt-2 text-sm text-rose-700">Jumlah bobot {lm + sas}% — harus 100%.</p>{/if}
					<h3 class="mt-4 text-sm font-semibold">Interval KKTP</h3>
					<table class="mt-1 w-full text-sm"><tbody>
						{#each [["0–60", "Belum mencapai", "Remedial seluruh bagian"], ["61–70", "Belum mencapai", "Remedial bagian yang diperlukan"], ["71–80", "Sudah mencapai", "Tidak perlu remedial"], ["81–100", "Di atas ketuntasan", "Pengayaan/tantangan"]] as [range, status, follow] (range)}<tr class="border-t border-slate-100"><td class="py-1.5 pr-2 font-mono text-xs">{range}</td><td class="py-1.5 pr-2">{status}</td><td class="py-1.5 text-slate-600">{follow}</td></tr>{/each}
					</tbody></table>
					<h3 class="mt-4 text-sm font-semibold">Deskripsi capaian kompetensi</h3>
					<p class="mt-1 rounded bg-slate-50 p-2 text-sm text-slate-700">“Menunjukkan penguasaan yang baik dalam <i>[TP nilai tertinggi]</i>. Perlu bantuan dalam <i>[TP nilai terendah]</i>.” — dibuat otomatis dari nilai per TP, dapat disunting guru.</p>
				</section>
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Rapor & kenaikan kelas</h2>
					<ul class="mt-2 space-y-1.5 text-sm text-slate-700">
						<li><b>Kokurikuler</b> — 8 dimensi profil lulusan (keimanan, kewargaan, penalaran kritis, kreativitas, kolaborasi, kemandirian, kesehatan, komunikasi) dengan capaian deskriptif: BB, MB, BSH, SB.</li>
						<li><b>Ekstrakurikuler</b> — predikat sangat baik/baik/cukup/kurang + keterangan; Pramuka wajib.</li>
						<li><b>Ketidakhadiran</b> — sakit, izin, tanpa keterangan dari modul Presensi.</li>
						<li><b>Catatan wali kelas</b> dan tanggapan orang tua/wali.</li>
					</ul>
					<h3 class="mt-4 text-sm font-semibold">Kriteria kenaikan kelas (ditetapkan satuan pendidikan)</h3>
					<div class="mt-2 grid gap-3 sm:grid-cols-2">
						<label class="text-sm"><span class="mb-1 block font-medium">Maks. mapel di bawah KKTP setelah remedial</span><input type="number" min="0" max="10" bind:value={maxBelow} disabled={!canWrite} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
						<label class="text-sm"><span class="mb-1 block font-medium">Kehadiran minimal (%)</span><input type="number" min="0" max="100" bind:value={minAttendance} disabled={!canWrite} class="min-h-11 w-full rounded-md border border-slate-300 px-3" /></label>
					</div>
					<p class="mt-2 text-xs text-slate-500">Keputusan akhir melalui rapat pleno dewan guru dan dicatat di berita acara (menu Kenaikan kelas).</p>
					<div class="mt-4 rounded-md border border-teal-200 bg-teal-50/60 p-3">
						<p class="text-sm font-semibold text-teal-900">Simulasi nilai rapor</p>
						<div class="mt-2 grid grid-cols-3 gap-2">
							<label class="text-xs">Sumatif LM 1<input type="number" bind:value={calc.s1} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label>
							<label class="text-xs">Sumatif LM 2<input type="number" bind:value={calc.s2} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label>
							<label class="text-xs">SAS<input type="number" bind:value={calc.sas} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label>
						</div>
						<p class="mt-2 text-sm">Nilai rapor: <b class="text-lg">{merdekaScore}</b> — {kktpLabel(merdekaScore)}</p>
					</div>
				</section>
			</div>
			{#if canWrite}<div class="mt-4 flex justify-end"><Button variant="primary" onclick={() => save(curriculum)}>Simpan kebijakan</Button></div>{/if}
		{:else if category === "PESANTREN"}
			<div class="grid gap-4 lg:grid-cols-2">
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Nilai diniyah</h2>
					<p class="mt-1 text-sm text-slate-700">Nilai akhir = muhafadzah (hafalan nadzom) 25% + imtihan syafahi (lisan) 25% + imtihan tahriri (tulis) 50%. Batas lulus mapel 60.</p>
					<table class="mt-3 w-full text-sm"><thead class="text-left text-xs text-slate-500"><tr><th class="py-1">Nilai</th><th>Predikat</th></tr></thead><tbody>{#each [["90–100", "Mumtaz (istimewa)"], ["80–89", "Jayyid jiddan (sangat baik)"], ["70–79", "Jayyid (baik)"], ["60–69", "Maqbul (cukup)"], ["< 60", "Rasib (mengulang)"]] as [range, label] (range)}<tr class="border-t border-slate-100"><td class="py-1.5 font-mono text-xs">{range}</td><td>{label}</td></tr>{/each}</tbody></table>
				</section>
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Ujian tahfidz & syahadah</h2>
					<p class="mt-1 text-sm text-slate-700">Per juz: kelancaran 50%, tajwid 30%, fashahah 20%. Lulus ≥ 60 (maqbul); syahadah terbit untuk juz yang lulus dan dapat diverifikasi lewat QR.</p>
					<div class="mt-3 rounded-md border border-teal-200 bg-teal-50/60 p-3">
						<p class="text-sm font-semibold text-teal-900">Simulasi nilai diniyah</p>
						<div class="mt-2 grid grid-cols-3 gap-2"><label class="text-xs">Muhafadzah<input type="number" bind:value={calc.m} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label><label class="text-xs">Syafahi<input type="number" bind:value={calc.sy} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label><label class="text-xs">Tahriri<input type="number" bind:value={calc.t} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label></div>
						<p class="mt-2 text-sm">Nilai: <b class="text-lg">{diniyahScore}</b> — predikat {pesantrenPredicate(diniyahScore).replace("_", " ").toLowerCase()}</p>
					</div>
				</section>
			</div>
		{:else if category === "HIGHER_ED"}
			<div class="grid gap-4 lg:grid-cols-2">
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Huruf mutu & bobot (peraturan akademik, kerangka SN-Dikti)</h2>
					<table class="mt-2 w-full text-sm"><thead class="text-left text-xs text-slate-500"><tr><th class="py-1">Nilai akhir</th><th>Huruf</th><th class="text-right">Bobot</th></tr></thead><tbody>{#each PT_SCALE as [min, letter, point], i (letter)}<tr class="border-t border-slate-100"><td class="py-1.5 font-mono text-xs">{min}{i === 0 ? "–100" : `–${(PT_SCALE[i - 1]?.[0] ?? 100) - 0.01}`}</td><td class="font-semibold">{letter}</td><td class="text-right tabular-nums">{point.toFixed(2)}</td></tr>{/each}</tbody></table>
					<p class="mt-2 text-xs text-slate-500">Komponen: tugas 25%, UTS 30%, UAS 35%, partisipasi 10%. Nilai D dan E wajib mengulang pada MK wajib.</p>
				</section>
				<section class="rounded-lg border border-slate-200 bg-white p-4">
					<h2 class="text-sm font-semibold">Beban studi & kelulusan</h2>
					<table class="mt-2 w-full text-sm"><tbody>{#each [["IPS ≥ 3,00", "maks. 24 SKS"], ["IPS 2,50–2,99", "maks. 21 SKS"], ["IPS 2,00–2,49", "maks. 18 SKS"], ["IPS < 2,00", "maks. 15 SKS"]] as [ips, sks] (ips)}<tr class="border-t border-slate-100"><td class="py-1.5">{ips}</td><td class="text-right">{sks}</td></tr>{/each}</tbody></table>
					<p class="mt-3 text-sm font-semibold">Predikat kelulusan sarjana</p>
					<ul class="mt-1 text-sm text-slate-700"><li>IPK 2,76–3,00: memuaskan</li><li>IPK 3,01–3,50: sangat memuaskan</li><li>IPK &gt; 3,50: pujian (dengan masa studi tepat waktu)</li></ul>
					<div class="mt-3 rounded-md border border-teal-200 bg-teal-50/60 p-3">
						<p class="text-sm font-semibold text-teal-900">Simulasi nilai mata kuliah</p>
						<div class="mt-2 grid grid-cols-4 gap-2"><label class="text-xs">Tugas<input type="number" bind:value={calc.tugas} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label><label class="text-xs">UTS<input type="number" bind:value={calc.uts} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label><label class="text-xs">UAS<input type="number" bind:value={calc.uas} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label><label class="text-xs">Partisipasi<input type="number" bind:value={calc.part} class="mt-0.5 min-h-10 w-full rounded border border-slate-300 px-2 text-sm" /></label></div>
						<p class="mt-2 text-sm">Nilai akhir <b>{ptScore}</b> → huruf <b class="text-lg">{ptLetter(ptScore).letter}</b> (bobot {ptLetter(ptScore).point.toFixed(2)})</p>
					</div>
				</section>
			</div>
		{:else}
			<section class="rounded-lg border border-slate-200 bg-white p-4">
				<h2 class="text-sm font-semibold">Penilaian berbasis kompetensi (SKKNI)</h2>
				<ul class="mt-2 space-y-1.5 text-sm text-slate-700">
					<li>Setiap unit kompetensi dinilai lewat teori, praktik, atau proyek; hasil <b>Kompeten</b> bila nilai ≥ 70, selain itu <b>Belum kompeten</b> dan dijadwalkan uji ulang.</li>
					<li>Uji kompetensi akhir oleh asesor (internal/LSK). Sertifikat kursus terbit bila semua unit kompeten; sertifikat kompetensi dari LSK bila lulus uji.</li>
					<li>Predikat nilai akhir: sangat baik ≥ 86, baik 71–85, cukup 56–70, kurang &lt; 56.</li>
					<li>Kehadiran minimal 80% sesi untuk mengikuti uji kompetensi.</li>
				</ul>
			</section>
		{/if}
		<div class="mt-4"><Banner tone="info">Kebijakan tersimpan di konfigurasi kurikulum lembaga (cur_curricula.grading_scale_config) dan dipakai buku nilai, rapor/KHS, serta kenaikan kelas.</Banner></div>
	{/snippet}
</QueryView>
