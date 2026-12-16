<script lang="ts">
	import { db } from "../../../lib/demo/data/db.svelte";
	import { unitName } from "../../../lib/demo/data/units";
	import PortalShell from "../../../lib/demo/shell/PortalShell.svelte";
	import UnitSwitcher from "../../../lib/demo/shell/UnitSwitcher.svelte";
	import { demo, STUDENT_PERSONAS } from "../../../lib/demo/state/demo.svelte";
	import { studentSwitchOptions } from "../../../lib/demo/state/persona";

	const { children } = $props();
	const me = $derived(db.get("mod_students", db.persona.studentId));
	const unit = $derived(demo.activeUnitFor("siswa"));
	const category = $derived(demo.institution);
	const unread = $derived(db.count("core_notifications", (n) => n.audience === "siswa" && !n.read_at));
	const openExam = $derived(db.count("cbt_exam_sessions", (s) => s.study_group_id === me?.study_group_id && s.status === "OPEN"));
	const pendingTasks = $derived(db.count("lms_submissions", (s) => s.student_id === db.persona.studentId && s.status === "ASSIGNED"));
	const unpaid = $derived(db.count("mod_invoices", (i) => i.student_id === db.persona.studentId && (i.status === "UNPAID" || i.status === "PARTIAL")));
	const persona = $derived(STUDENT_PERSONAS.find((p) => p.key === demo.persona));

	const nav = $derived.by(() => {
		if (category === "PESANTREN") {
			return {
				primary: [
					{ label: "Beranda", href: "/demo/student", icon: "home", exact: true },
					{ label: "Tahfidz", href: "/demo/student/tahfidz", icon: "book" },
					{ label: "Diniyah", href: "/demo/student/nilai", icon: "award" },
					{ label: "Ibadah", href: "/demo/student/ibadah", icon: "clipboard-check" },
					{ label: "Uang saku", href: "/demo/student/dompet", icon: "wallet" },
				],
				more: [
					{ label: "Jadwal ngaji", href: "/demo/student/jadwal", icon: "calendar" },
					{ label: "Asrama & izin", href: "/demo/student/asrama", icon: "home" },
					{ label: "Pelanggaran", href: "/demo/student/kesiswaan", icon: "flag" },
					{ label: "Syahriah", href: "/demo/student/tagihan", icon: "receipt", badge: unpaid },
					{ label: "Ajuan surat", href: "/demo/student/surat", icon: "file-signature" },
					{ label: "Kartu santri", href: "/demo/student/kartu", icon: "id-card" },
				],
			};
		}
		if (category === "HIGHER_ED") {
			return {
				primary: [
					{ label: "Beranda", href: "/demo/student", icon: "home", exact: true },
					{ label: "KRS", href: "/demo/student/krs", icon: "clipboard-check" },
					{ label: "KHS", href: "/demo/student/khs", icon: "file-text" },
					{ label: "Jadwal", href: "/demo/student/jadwal", icon: "calendar" },
					{ label: "UKT", href: "/demo/student/tagihan", icon: "receipt", badge: unpaid },
				],
				more: [
					{ label: "Kelas daring", href: "/demo/student/kelas", icon: "monitor", badge: pendingTasks },
					{ label: "Ujian", href: "/demo/student/ujian", icon: "clipboard", badge: openExam },
					{ label: "Presensi kuliah", href: "/demo/student/presensi", icon: "clock" },
					{ label: "Perpustakaan", href: "/demo/student/perpustakaan", icon: "library" },
					{ label: "Ajuan surat", href: "/demo/student/surat", icon: "file-signature" },
					{ label: "Dompet", href: "/demo/student/dompet", icon: "wallet" },
					{ label: "KTM", href: "/demo/student/kartu", icon: "id-card" },
				],
			};
		}
		if (category === "NON_FORMAL") {
			return {
				primary: [
					{ label: "Beranda", href: "/demo/student", icon: "home", exact: true },
					{ label: "Jadwal sesi", href: "/demo/student/jadwal", icon: "calendar" },
					{ label: "Kompetensi", href: "/demo/student/kompetensi", icon: "award" },
					{ label: "Presensi", href: "/demo/student/presensi", icon: "clock" },
					{ label: "Biaya", href: "/demo/student/tagihan", icon: "receipt", badge: unpaid },
				],
				more: [
					{ label: "Ajuan surat", href: "/demo/student/surat", icon: "file-signature" },
					{ label: "Kartu peserta", href: "/demo/student/kartu", icon: "id-card" },
				],
			};
		}
		return {
			primary: [
				{ label: "Beranda", href: "/demo/student", icon: "home", exact: true },
				{ label: "Kelas", href: "/demo/student/kelas", icon: "monitor", badge: pendingTasks },
				{ label: "Ujian", href: "/demo/student/ujian", icon: "clipboard", badge: openExam },
				{ label: "Nilai", href: "/demo/student/nilai", icon: "award" },
				{ label: "Dompet", href: "/demo/student/dompet", icon: "wallet" },
			],
			more: [
				{ label: "Jadwal", href: "/demo/student/jadwal", icon: "calendar" },
				{ label: "Presensi", href: "/demo/student/presensi", icon: "clock" },
				{ label: "Perpustakaan", href: "/demo/student/perpustakaan", icon: "library" },
				{ label: "Tagihan", href: "/demo/student/tagihan", icon: "receipt", badge: unpaid },
				{ label: "E-Vote", href: "/demo/student/evote", icon: "vote" },
				{ label: "Konseling", href: "/demo/student/bk", icon: "heart" },
				{ label: "Kesiswaan", href: "/demo/student/kesiswaan", icon: "flag" },
				...(db.count("ind_pkl_placements", (p) => p.student_id === db.persona.studentId) ? [{ label: "PKL", href: "/demo/student/pkl", icon: "briefcase" }] : []),
				{ label: "Ajuan surat", href: "/demo/student/surat", icon: "file-signature" },
				{ label: "Kartu", href: "/demo/student/kartu", icon: "id-card" },
			],
		};
	});

	function select(value: string) {
		demo.studentUnitId = value;
		demo.persist();
		demo.toast(`Beralih ke ${unitName(value)}`, "info");
	}
</script>

<svelte:head><title>Portal {demo.terms.student.toLowerCase()} · Postren (demo)</title></svelte:head>

<PortalShell areaLabel="Portal {demo.terms.student.toLowerCase()}" primary={nav.primary} more={nav.more} user={{ name: String(me?.full_name ?? persona?.name ?? "Siswa"), sub: `${demo.terms.student} · ${String(me?.grade ?? "")}` }} profileHref="/demo/student/profil" notificationsHref="/demo/student/notifikasi" notificationCount={unread}>
	{#snippet topExtra()}
		<UnitSwitcher options={studentSwitchOptions()} value={unit} caption={persona?.name ?? ""} detail={String(me?.nis ?? "")} onSelect={select} label="Ganti lembaga" />
	{/snippet}
	{#key `${demo.persona}:${unit}`}{@render children()}{/key}
</PortalShell>
