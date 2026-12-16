// Menu per area. Hanya menuju halaman yang ada; modul nonaktif, modul yang tidak berlaku di lembaga
// aktif, modul di luar tugas peran, dan menu tanpa izin baca disembunyikan.
import { roleByCode } from "../core/permissions";
import { db } from "../data/db.svelte";
import { moduleAvailableIn, modulesByCategory, viewAvailableIn, viewLabel } from "../modules/registry";
import { demo } from "../state/demo.svelte";
import type { NavLink, NavSection } from "./types";

export function adminNav(): NavSection[] {
	const pending = db.count("mod_approval_requests", (r) => r.status === "PENDING");
	const unread = db.count("core_notifications", (n) => n.audience === "admin" && !n.read_at && (!n.role_code || n.role_code === demo.adminRole));
	const role = roleByCode(demo.adminRole);
	const unit = demo.activeUnitId;
	const top: NavSection = {
		links: [
			{ label: "Beranda", href: "/demo/admin", icon: "home", exact: true },
			...(demo.isActive("approvals") && demo.can("APPROVE") ? [{ label: "Kotak persetujuan", href: "/demo/admin/modules/approvals/kotak-masuk", icon: "inbox", badge: pending }] : []),
			{ label: "Notifikasi", href: "/demo/admin/notifications", icon: "bell", badge: unread },
		],
	};
	const workspace: NavSection = {
		title: "Ruang kerja",
		links: [
			{ label: "Profil & lembaga", href: "/demo/admin/workspace", icon: "building" },
			...(demo.can("MANAGE")
				? [
						{ label: "Pengguna & penugasan", href: "/demo/admin/users", icon: "users" },
						{ label: "Peran & izin", href: "/demo/admin/roles", icon: "shield" },
						{ label: "Nomor induk", href: "/demo/admin/numbering", icon: "hash" },
						{ label: "Katalog modul", href: "/demo/admin/catalog", icon: "box" },
						{ label: "Domain", href: "/demo/admin/domain", icon: "globe" },
						{ label: "Server", href: "/demo/admin/server", icon: "server" },
						{ label: "Log audit", href: "/demo/admin/audit", icon: "history" },
						{ label: "Pengaturan", href: "/demo/admin/settings", icon: "settings" },
					]
				: [{ label: "Peran saya", href: "/demo/admin/roles", icon: "shield" }]),
		],
	};
	const modules: NavSection[] = modulesByCategory(demo.active).map((group) => ({
		title: `${group.tier} · ${group.category}`,
		links: group.modules
			.filter((m) => moduleAvailableIn(m, unit) && (!role.modules || role.modules.includes(m.code)))
			.map((m): NavLink & { children: NavLink[] } => {
				const views = m.views.filter((v) => !v.hidden && viewAvailableIn(v, unit) && demo.canFeature(v, "view"));
				return {
					label: m.label,
					href: `/demo/admin/modules/${m.code}`,
					icon: m.icon,
					badge: m.code === "approvals" && demo.can("APPROVE") ? pending : undefined,
					children: views.map((v) => ({ label: viewLabel(v, unit), href: `/demo/admin/modules/${m.code}/${v.key}` })),
				};
			})
			.filter((l) => l.children.length > 0),
	}));
	return [top, workspace, ...modules.filter((s) => s.links.length > 0)];
}

export function guruNav(): NavSection[] {
	const unread = db.count("core_notifications", (n) => n.audience === "guru" && !n.read_at);
	const t = demo.terms;
	const category = demo.institution;
	const homeroom = !!db.persona.homeroomGroupId;
	const base: NavSection = {
		links: [
			{ label: "Beranda", href: "/demo/teacher", icon: "home", exact: true },
			{ label: "Notifikasi", href: "/demo/teacher/notifikasi", icon: "bell", badge: unread },
		],
	};
	const staff: NavSection = {
		title: "Kepegawaian saya",
		links: [
			{ label: "Presensi saya", href: "/demo/teacher/presensi-saya", icon: "map-pin" },
			{ label: "Cuti & izin", href: "/demo/teacher/cuti", icon: "calendar-off" },
			{ label: "Klaim biaya", href: "/demo/teacher/klaim", icon: "wallet-card" },
			{ label: "Slip gaji", href: "/demo/teacher/slip-gaji", icon: "banknote" },
			{ label: "Penilaian kinerja", href: "/demo/teacher/kinerja", icon: "award" },
			{ label: "Ajukan surat", href: "/demo/teacher/surat", icon: "file-signature" },
			{ label: "Kartu digital", href: "/demo/teacher/kartu", icon: "id-card" },
		],
	};
	if (category === "PESANTREN" || category === "DINIYAH") {
		return [
			base,
			{
				title: "Mengajar diniyah",
				links: [
					{ label: "Jadwal ngaji", href: "/demo/teacher/jadwal", icon: "calendar" },
					{ label: "Kelas diniyah", href: "/demo/teacher/kelas", icon: "users" },
					{ label: "Presensi diniyah", href: "/demo/teacher/presensi", icon: "clipboard-check" },
					{ label: "Nilai diniyah", href: "/demo/teacher/nilai", icon: "table" },
					{ label: "Progres kitab", href: "/demo/teacher/kitab", icon: "book-open" },
				],
			},
			...(category === "PESANTREN" ? [{ title: "Tahfidz", links: [{ label: "Halaqah & setoran", href: "/demo/teacher/halaqah", icon: "book" }] }] : []),
			staff,
		];
	}
	if (category === "HIGHER_ED") {
		return [
			base,
			{
				title: "Perkuliahan",
				links: [
					{ label: "Jadwal kuliah", href: "/demo/teacher/jadwal", icon: "calendar" },
					{ label: "Kelas kuliah", href: "/demo/teacher/kelas", icon: "users" },
					{ label: "Presensi & BAP", href: "/demo/teacher/presensi", icon: "clipboard-check" },
					{ label: "Nilai mata kuliah", href: "/demo/teacher/nilai", icon: "table" },
					{ label: "Kelas daring (LMS)", href: "/demo/teacher/lms", icon: "monitor" },
					{ label: "Ujian (CBT)", href: "/demo/teacher/ujian", icon: "clipboard" },
				],
			},
			{ title: "Dosen PA", links: [{ label: "Perwalian KRS", href: "/demo/teacher/perwalian", icon: "clipboard-check", badge: db.count("pt_krs_entries", (k) => k.status === "SUBMITTED" && db.get("mod_students", k.student_id)?.advisor_employee_id === db.persona.teacherEmployeeId) }] },
			staff,
		];
	}
	if (category === "NON_FORMAL") {
		return [
			base,
			{
				title: "Melatih",
				links: [
					{ label: "Jadwal sesi", href: "/demo/teacher/jadwal", icon: "calendar" },
					{ label: "Angkatan saya", href: "/demo/teacher/kelas", icon: "users" },
					{ label: "Presensi & jurnal sesi", href: "/demo/teacher/presensi", icon: "clipboard-check" },
					{ label: "Penilaian kompetensi", href: "/demo/teacher/nilai", icon: "table" },
				],
			},
			staff,
		];
	}
	return [
		base,
		{
			title: "Mengajar",
			links: [
				{ label: "Jadwal mengajar", href: "/demo/teacher/jadwal", icon: "calendar" },
				{ label: `${t.group} saya`, href: "/demo/teacher/kelas", icon: "users" },
				{ label: "Presensi kelas", href: "/demo/teacher/presensi", icon: "clipboard-check" },
				{ label: "Penilaian", href: "/demo/teacher/nilai", icon: "table" },
				{ label: "Kelas daring (LMS)", href: "/demo/teacher/lms", icon: "monitor" },
				{ label: "Ujian (CBT)", href: "/demo/teacher/ujian", icon: "clipboard" },
				{ label: "Modul ajar", href: "/demo/teacher/modul-ajar", icon: "sparkles" },
			],
		},
		...(homeroom
			? [
					{
						title: "Wali kelas",
						links: [
							{ label: "Rapor", href: "/demo/teacher/rapor", icon: "file-text" },
							{ label: "Usulan kenaikan kelas", href: "/demo/teacher/kenaikan", icon: "trophy" },
							{ label: "Kesiswaan & BK", href: "/demo/teacher/kesiswaan", icon: "flag" },
						],
					},
				]
			: [{ title: "Kesiswaan", links: [{ label: "Kesiswaan & rujukan BK", href: "/demo/teacher/kesiswaan", icon: "flag" }] }]),
		staff,
	];
}
