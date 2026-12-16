// Navigasi semua area aplikasi nyata — 100% label Bahasa Indonesia persis `/demo` (`lib/demo/shell/nav.ts`),
// dengan URL Bahasa Inggris nyata (`/apps`, `/onboarding`, `/users`, `/roles`, `/modules/<code>/<view>`, dll.).
import { getTerminology, type InstitutionCategory } from "@edutren/i18n-terms";
import { roleByCode } from "../demo/core/permissions";
import { MODULES, modulesByCategory, type RegisteredModule } from "../demo/modules/registry";
import type { ViewConfig } from "../demo/modules/types";
import type { NavLink, NavSection } from "../demo/shell/types";
import { hostsModule } from "./hostScope";
import type { SearchItem } from "./LiveCommandPalette.svelte";

export interface LiveNavInput {
	enabledModules: string[];
	roleCode?: string | null;
	isSuperadmin: boolean;
	institutionCategory?: string | null;
	scopeType?: string | null;
	unreadCount?: number;
	pendingApprovals?: number;
	/** T-233: modul yang tampil pada domain modul/grup ini; kosong = semua modul aktif. */
	hostModules?: string[];
}

export interface PortalItem {
	label: string;
	href: string;
	icon: string;
	badge?: number;
	exact?: boolean;
}

function normCategory(raw?: string | null): InstitutionCategory | null {
	if (
		raw === "FORMAL" ||
		raw === "PESANTREN" ||
		raw === "DINIYAH" ||
		raw === "NON_FORMAL" ||
		raw === "HIGHER_ED"
	) {
		return raw;
	}
	return null;
}

export function moduleAllowedInContext(
	mod: RegisteredModule,
	category?: string | null,
	scopeType?: string | null,
): boolean {
	if (!mod.units?.length) return true;
	if (scopeType === "FOUNDATION") return true;
	const cat = normCategory(category);
	return !cat || mod.units.includes(cat);
}

export function viewAllowedInContext(
	view: ViewConfig,
	category?: string | null,
	scopeType?: string | null,
): boolean {
	if (!view.units?.length) return true;
	if (scopeType === "FOUNDATION") return true;
	const cat = normCategory(category);
	return !cat || view.units.includes(cat);
}

export function liveViewLabel(view: ViewConfig, category?: string | null): string {
	const cat = normCategory(category);
	return (cat && view.labels?.[cat]) || view.label;
}

/** Peran boleh membaca tampilan ini? `view.read` kosong = terbuka bagi staf. */
export function canReadView(role: ReturnType<typeof roleByCode>, view: ViewConfig): boolean {
	if (!view.read) return true;
	const needed = Array.isArray(view.read) ? view.read : [view.read];
	return needed.some((permission) => role.grants.includes(permission));
}

export function buildLiveNav(input: LiveNavInput): NavSection[] {
	const active = new Set(input.enabledModules);
	const role = roleByCode(input.roleCode ?? (input.isSuperadmin ? "FOUNDATION_ADMIN" : "STAFF"));
	const canManage = input.isSuperadmin || role.grants.includes("MANAGE") || Boolean(input.roleCode?.includes("ADMIN"));
	const canApprove = input.isSuperadmin || role.grants.includes("APPROVE");

	const topLinks: NavLink[] = [
		{ label: "Beranda", href: "/", icon: "home", exact: true },
	];
	if (active.has("approvals") && canApprove) {
		topLinks.push({
			label: "Kotak persetujuan",
			href: "/modules/approvals/kotak-masuk",
			icon: "inbox",
			badge: input.pendingApprovals || undefined,
		});
	}
	topLinks.push({
		label: "Notifikasi",
		href: "/notifications",
		icon: "bell",
		badge: input.unreadCount || undefined,
	});

	const workspaceLinks: NavLink[] = [
		{ label: "Profil & lembaga", href: "/onboarding", icon: "building" },
	];
	if (canManage) {
		workspaceLinks.push(
			{ label: "Pengguna & penugasan", href: "/users", icon: "users" },
			{ label: "Peran & izin", href: "/roles", icon: "shield" },
			{ label: "Nomor induk", href: "/numbering", icon: "hash" },
			{ label: "Katalog modul", href: "/apps", icon: "box" },
			{ label: "Domain", href: "/domain", icon: "globe" },
			{ label: "Aplikasi mobile", href: "/mobile", icon: "smartphone" },
			{ label: "Berbagi data", href: "/sharing", icon: "share" },
		);
		if (input.isSuperadmin) {
			workspaceLinks.push({ label: "Server", href: "/server", icon: "server" });
		}
		workspaceLinks.push(
			{ label: "Log audit", href: "/audit", icon: "history" },
			{ label: "Pengaturan", href: "/settings", icon: "settings" },
		);
	} else {
		workspaceLinks.push({ label: "Peran saya", href: "/roles", icon: "shield" });
	}
	if (active.has("academic")) {
		workspaceLinks.push({ label: "Periode rapor", href: "/reports", icon: "file-text" });
	}
	if (active.has("payroll") || active.has("accounting") || active.has("pddikti_connector")) {
		workspaceLinks.push({ label: "Operasional batch", href: "/operations", icon: "layers" });
	}

	const portalsSection: NavSection = {
		title: "Ruang & portal",
		links: [
			{ label: "Ruang pengajar", href: "/teacher", icon: "school" },
			{ label: "Portal peserta didik", href: "/student", icon: "graduation" },
			{ label: "Portal wali", href: "/guardian", icon: "users" },
			{ label: "Situs publik", href: "/public", icon: "globe" },
		],
	};

	const moduleSections: NavSection[] = modulesByCategory(active)
		.map((group) => ({
			title: `${group.tier} · ${group.category}`,
			links: group.modules
				.filter(
					(m) =>
						// Domain modul/grup hanya menampilkan anggotanya (T-233).
						hostsModule(input.hostModules, m.code) &&
						moduleAllowedInContext(m, input.institutionCategory, input.scopeType) &&
						(canManage || !role.modules || role.modules.includes(m.code)),
				)
				.map((m): NavLink & { children: NavLink[] } => {
					const views = m.views.filter(
						(v) =>
							!v.hidden &&
							viewAllowedInContext(v, input.institutionCategory, input.scopeType) &&
							canReadView(role, v),
					);
					return {
						label: m.label,
						href: `/modules/${m.code}`,
						icon: m.icon,
						badge: m.code === "approvals" && canApprove && input.pendingApprovals ? input.pendingApprovals : undefined,
						children: views.map((v) => ({
							label: liveViewLabel(v, input.institutionCategory),
							href: `/modules/${m.code}/${v.key}`,
						})),
					};
				})
				.filter((l) => l.children.length > 0),
		}))
		.filter((s) => s.links.length > 0);

	return [{ links: topLinks }, { title: "Ruang kerja", links: workspaceLinks }, portalsSection, ...moduleSections];
}

export function buildTeacherNav(category?: string | null, unreadCount?: number): NavSection[] {
	const cat = normCategory(category) ?? "FORMAL";
	const t = getTerminology(cat);
	const base: NavSection = {
		links: [
			{ label: "Beranda", href: "/teacher", icon: "home", exact: true },
			{ label: "Notifikasi", href: "/teacher/notifikasi", icon: "bell", badge: unreadCount || undefined },
		],
	};
	const staff: NavSection = {
		title: "Kepegawaian saya",
		links: [
			{ label: "Presensi saya", href: "/teacher/presensi-saya", icon: "map-pin" },
			{ label: "Cuti & izin", href: "/teacher/cuti", icon: "calendar-off" },
			{ label: "Klaim biaya", href: "/teacher/klaim", icon: "wallet-card" },
			{ label: "Slip gaji", href: "/teacher/slip-gaji", icon: "banknote" },
			{ label: "Penilaian kinerja", href: "/teacher/kinerja", icon: "award" },
			{ label: "Ajukan surat", href: "/teacher/surat", icon: "file-signature" },
			{ label: "Kartu digital", href: "/teacher/kartu", icon: "id-card" },
		],
	};
	if (cat === "PESANTREN" || cat === "DINIYAH") {
		return [
			base,
			{
				title: "Mengajar diniyah",
				links: [
					{ label: "Jadwal ngaji", href: "/teacher/jadwal", icon: "calendar" },
					{ label: "Kelas diniyah", href: "/teacher/kelas", icon: "users" },
					{ label: "Presensi diniyah", href: "/teacher/presensi", icon: "clipboard-check" },
					{ label: "Nilai diniyah", href: "/teacher/nilai", icon: "table" },
					{ label: "Progres kitab", href: "/teacher/kitab", icon: "book-open" },
				],
			},
			...(cat === "PESANTREN"
				? [{ title: "Tahfidz", links: [{ label: "Halaqah & setoran", href: "/teacher/halaqah", icon: "book" }] }]
				: []),
			staff,
		];
	}
	if (cat === "HIGHER_ED") {
		return [
			base,
			{
				title: "Perkuliahan",
				links: [
					{ label: "Jadwal kuliah", href: "/teacher/jadwal", icon: "calendar" },
					{ label: "Kelas kuliah", href: "/teacher/kelas", icon: "users" },
					{ label: "Presensi & BAP", href: "/teacher/presensi", icon: "clipboard-check" },
					{ label: "Nilai mata kuliah", href: "/teacher/nilai", icon: "table" },
					{ label: "Kelas daring (LMS)", href: "/teacher/lms", icon: "monitor" },
					{ label: "Ujian (CBT)", href: "/teacher/ujian", icon: "clipboard" },
				],
			},
			{ title: "Dosen PA", links: [{ label: "Perwalian KRS", href: "/teacher/perwalian", icon: "clipboard-check" }] },
			staff,
		];
	}
	if (cat === "NON_FORMAL") {
		return [
			base,
			{
				title: "Melatih",
				links: [
					{ label: "Jadwal sesi", href: "/teacher/jadwal", icon: "calendar" },
					{ label: "Angkatan saya", href: "/teacher/kelas", icon: "users" },
					{ label: "Presensi & jurnal sesi", href: "/teacher/presensi", icon: "clipboard-check" },
					{ label: "Penilaian kompetensi", href: "/teacher/nilai", icon: "table" },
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
				{ label: "Jadwal mengajar", href: "/teacher/jadwal", icon: "calendar" },
				{ label: `${t.group} saya`, href: "/teacher/kelas", icon: "users" },
				{ label: "Presensi kelas", href: "/teacher/presensi", icon: "clipboard-check" },
				{ label: "Penilaian", href: "/teacher/nilai", icon: "table" },
				{ label: "Kelas daring (LMS)", href: "/teacher/lms", icon: "monitor" },
				{ label: "Ujian (CBT)", href: "/teacher/ujian", icon: "clipboard" },
				{ label: "Modul ajar", href: "/teacher/modul-ajar", icon: "book-open" },
			],
		},
		{
			title: "Wali kelas & kesiswaan",
			links: [
				{ label: "Rapor", href: "/teacher/rapor", icon: "file-text" },
				{ label: "Usulan kenaikan kelas", href: "/teacher/kenaikan", icon: "trophy" },
				{ label: "Kesiswaan & BK", href: "/teacher/kesiswaan", icon: "flag" },
			],
		},
		staff,
	];
}

export function buildStudentPortalNav(category?: string | null): { primary: PortalItem[]; more: PortalItem[] } {
	const cat = normCategory(category) ?? "FORMAL";
	if (cat === "PESANTREN") {
		return {
			primary: [
				{ label: "Beranda", href: "/student", icon: "home", exact: true },
				{ label: "Tahfidz", href: "/student/tahfidz", icon: "book" },
				{ label: "Diniyah", href: "/student/nilai", icon: "award" },
				{ label: "Ibadah", href: "/student/ibadah", icon: "clipboard-check" },
				{ label: "Uang saku", href: "/student/dompet", icon: "wallet" },
			],
			more: [
				{ label: "Jadwal ngaji", href: "/student/jadwal", icon: "calendar" },
				{ label: "Asrama & izin", href: "/student/asrama", icon: "home" },
				{ label: "Pelanggaran", href: "/student/kesiswaan", icon: "flag" },
				{ label: "Syahriah", href: "/student/tagihan", icon: "receipt" },
				{ label: "Ajuan surat", href: "/student/surat", icon: "file-signature" },
				{ label: "Kartu santri", href: "/student/kartu", icon: "id-card" },
			],
		};
	}
	if (cat === "HIGHER_ED") {
		return {
			primary: [
				{ label: "Beranda", href: "/student", icon: "home", exact: true },
				{ label: "KRS", href: "/student/krs", icon: "clipboard-check" },
				{ label: "KHS", href: "/student/khs", icon: "file-text" },
				{ label: "Jadwal", href: "/student/jadwal", icon: "calendar" },
				{ label: "UKT", href: "/student/tagihan", icon: "receipt" },
			],
			more: [
				{ label: "Kelas daring", href: "/student/kelas", icon: "monitor" },
				{ label: "Ujian", href: "/student/ujian", icon: "clipboard" },
				{ label: "Presensi kuliah", href: "/student/presensi", icon: "clock" },
				{ label: "Perpustakaan", href: "/student/perpustakaan", icon: "library" },
				{ label: "Ajuan surat", href: "/student/surat", icon: "file-signature" },
				{ label: "Dompet", href: "/student/dompet", icon: "wallet" },
				{ label: "KTM", href: "/student/kartu", icon: "id-card" },
			],
		};
	}
	if (cat === "NON_FORMAL") {
		return {
			primary: [
				{ label: "Beranda", href: "/student", icon: "home", exact: true },
				{ label: "Jadwal sesi", href: "/student/jadwal", icon: "calendar" },
				{ label: "Kompetensi", href: "/student/kompetensi", icon: "award" },
				{ label: "Presensi", href: "/student/presensi", icon: "clock" },
				{ label: "Biaya", href: "/student/tagihan", icon: "receipt" },
			],
			more: [
				{ label: "Ajuan surat", href: "/student/surat", icon: "file-signature" },
				{ label: "Kartu peserta", href: "/student/kartu", icon: "id-card" },
			],
		};
	}
	return {
		primary: [
			{ label: "Beranda", href: "/student", icon: "home", exact: true },
			{ label: "Kelas", href: "/student/kelas", icon: "monitor" },
			{ label: "Ujian", href: "/student/ujian", icon: "clipboard" },
			{ label: "Nilai", href: "/student/nilai", icon: "award" },
			{ label: "Dompet", href: "/student/dompet", icon: "wallet" },
		],
		more: [
			{ label: "Jadwal", href: "/student/jadwal", icon: "calendar" },
			{ label: "Presensi", href: "/student/presensi", icon: "clock" },
			{ label: "Rapor", href: "/student/rapor", icon: "file-text" },
			{ label: "Perpustakaan", href: "/student/perpustakaan", icon: "library" },
			{ label: "Tagihan", href: "/student/tagihan", icon: "receipt" },
			{ label: "E-Vote", href: "/student/evote", icon: "vote" },
			{ label: "Konseling", href: "/student/bk", icon: "heart" },
			{ label: "Kesiswaan", href: "/student/kesiswaan", icon: "flag" },
			{ label: "PKL", href: "/student/pkl", icon: "briefcase" },
			{ label: "Ajuan surat", href: "/student/surat", icon: "file-signature" },
			{ label: "Kartu", href: "/student/kartu", icon: "id-card" },
		],
	};
}

export function buildGuardianPortalNav(category?: string | null): { primary: PortalItem[]; more: PortalItem[] } {
	const pondok = normCategory(category) === "PESANTREN";
	return {
		primary: pondok
			? [
					{ label: "Beranda", href: "/guardian", icon: "home", exact: true },
					{ label: "Tahfidz", href: "/guardian/tahfidz", icon: "book" },
					{ label: "Ibadah", href: "/guardian/ibadah", icon: "clipboard-check" },
					{ label: "Syahriah", href: "/guardian/tagihan", icon: "receipt" },
					{ label: "Uang saku", href: "/guardian/dompet", icon: "wallet" },
				]
			: [
					{ label: "Beranda", href: "/guardian", icon: "home", exact: true },
					{ label: "Tagihan", href: "/guardian/tagihan", icon: "receipt" },
					{ label: "Kehadiran", href: "/guardian/kehadiran", icon: "clock" },
					{ label: "Nilai", href: "/guardian/nilai", icon: "award" },
					{ label: "Dompet", href: "/guardian/dompet", icon: "wallet" },
				],
		more: pondok
			? [
					{ label: "Izin pulang", href: "/guardian/izin", icon: "door" },
					{ label: "Sambang", href: "/guardian/sambang", icon: "calendar" },
					{ label: "Asrama", href: "/guardian/asrama", icon: "home" },
					{ label: "Nilai diniyah", href: "/guardian/nilai", icon: "award" },
					{ label: "Kedisiplinan", href: "/guardian/kesiswaan", icon: "flag" },
					{ label: "Ajuan surat", href: "/guardian/surat", icon: "file-text" },
					{ label: "Rapor", href: "/guardian/rapor", icon: "file-text" },
					{ label: "Pengumuman", href: "/guardian/pengumuman", icon: "megaphone" },
				]
			: [
					{ label: "Izin", href: "/guardian/izin", icon: "door" },
					{ label: "Konseling", href: "/guardian/bk", icon: "heart" },
					{ label: "Kesiswaan", href: "/guardian/kesiswaan", icon: "flag" },
					{ label: "Ajuan surat", href: "/guardian/surat", icon: "file-text" },
					{ label: "Rapor", href: "/guardian/rapor", icon: "file-text" },
					{ label: "Pengumuman", href: "/guardian/pengumuman", icon: "megaphone" },
				],
	};
}

export function flattenLiveSearchLinks(sections: NavSection[]): SearchItem[] {
	const items: SearchItem[] = [];
	for (const s of sections) {
		for (const l of s.links) {
			items.push({ label: l.label, sub: s.title ?? "Menu utama", href: l.href, icon: l.icon });
			if (l.children) {
				for (const c of l.children) {
					items.push({ label: c.label, sub: l.label, href: c.href, icon: l.icon });
				}
			}
		}
	}
	return items;
}

export { MODULES };
