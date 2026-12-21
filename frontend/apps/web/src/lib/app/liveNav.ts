// Navigasi semua area aplikasi nyata — 100% label Bahasa Indonesia,
// dengan URL Bahasa Inggris nyata (`/apps`, `/onboarding`, `/users`, `/roles`, `/modules/<code>/<view>`, dll.).
import type { ModuleUi } from "@edutren/api-client";
import { getTerminology, type InstitutionCategory } from "@edutren/i18n-terms";
import type { NavLink, NavSection } from "../shared/core/errors";
import {
	canManageWorkspace,
	type FeatureGrant,
	featureAllows,
	roleByCode,
	rolesLabel,
} from "../shared/core/index";
import type { ViewConfig } from "../shared/modules/index";
import {
	MODULES,
	moduleByCode,
	modulesByCategory,
	type RegisteredModule,
} from "../shared/modules/index";
import { facetOfTable } from "../shared/modules/facets";
import { tableModule } from "./capabilities";
import { hostsModule } from "./hostScope";
import type { SearchItem } from "./LiveCommandPalette.svelte";
import { portalHref, portalLinkAvailable } from "./portalRoutes";
import { viewHref } from "./viewSlugs";

export interface LiveNavInput {
	enabledModules: string[];
	roleCode?: string | null;
	isSuperadmin: boolean;
	institutionCategory?: string | null;
	scopeType?: string | null;
	unreadCount?: number;
	pendingApprovals?: number;
	/** Modul yang tampil pada domain modul/grup ini; kosong = semua modul aktif. */
	hostModules?: string[];
	/**
	 * K-51: tautan inti ber-kapabilitas. `false` menyembunyikan tautan bila tidak ada
	 * isi yang bisa dikelola (mis. belum ada format nomor, dataset, atau merek);
	 * `undefined`/`true` tetap menampilkan (bawaan bagi konteks yang sudah berisi).
	 */
	hasNumbering?: boolean;
	hasMobileBranding?: boolean;
	hasSharing?: boolean;
	/**
	 * Izin efektif peran aktif dari server (`/auth/me`). Bila terisi, menjadi sumber
	 * kebenaran menu; peta peran demo hanya cadangan saat izin belum dimuat.
	 */
	permissions?: string[];
	/** Override "Akses fitur" peran aktif (`module/table`); `can_view=false` menyembunyikan menu. */
	featureGrants?: FeatureGrant[];
	/**
	 * Menu web modul aktif dari manifest server (`/apps/ui`). Registri lokal menang
	 * untuk modul yang dikenalnya; sisanya (paket `.pmod`) memakai menu ini.
	 */
	serverModules?: ModuleUi[];
}

/**
 * Izin menu manifest (`<modul>.<aksi>`). Peta izin per peran untuk paket pihak
 * ketiga belum ada, jadi hanya aksi `manage` yang disaring di menu; API modul
 * tetap menegakkan izinnya sendiri.
 */
export function serverMenuAllowed(
	permission: string | null | undefined,
	canManage: boolean,
): boolean {
	if (!permission) return true;
	return permission.split(".")[1] !== "manage" || canManage;
}

/** Menu modul aktif yang tidak dikenal registri lokal, dari manifest server. */
export function serverModuleLinks(
	modules: readonly ModuleUi[],
	active: ReadonlySet<string>,
	canManage: boolean,
	hostModules?: string[],
): (NavLink & { children: NavLink[] })[] {
	return modules
		.filter(
			(m) =>
				active.has(m.code) &&
				!moduleByCode(m.code) &&
				hostsModule(hostModules, m.code),
		)
		.map((m) => {
			const base = `/modules/${m.code}`;
			const home = m.menu.find((item) => item.route === base);
			return {
				label: home?.label ?? m.name,
				href: base,
				icon: home?.icon ?? "box",
				children: m.menu
					.filter(
						(item) =>
							item.route !== base &&
							serverMenuAllowed(item.permission, canManage),
					)
					.map((item) => ({ label: item.label, href: item.route })),
			};
		});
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
	// K-60: layar akademik operasional hanya untuk lembaga; data dasar akademik
	// tidak ber-`scopes` sehingga tetap tampil di yayasan dan lembaga.
	if (view.scopes?.length) {
		if (!scopeType || !view.scopes.some((scope) => scope === scopeType)) {
			return false;
		}
	}
	if (!view.units?.length) return true;
	if (scopeType === "FOUNDATION") return true;
	const cat = normCategory(category);
	return !cat || view.units.includes(cat);
}

/**
 * K-61: data dasar akademik yang ditetapkan Yayasan hanya dibaca oleh lembaga
 * yang terhubung Yayasan. Yayasan dan lembaga mandiri tidak terkena.
 */
export function foundationManagedInContext(
	view: ViewConfig | undefined,
	scopeType?: string | null,
	foundationId?: string | null,
): boolean {
	return Boolean(
		view?.foundationManaged && scopeType === "INSTITUTION" && foundationId,
	);
}

export function liveViewLabel(
	view: ViewConfig,
	category?: string | null,
): string {
	const cat = normCategory(category);
	return (cat && view.labels?.[cat]) || view.label;
}

/** Peran boleh membaca tampilan ini? `view.read` kosong = terbuka bagi staf. */
export function canReadView(
	role: ReturnType<typeof roleByCode>,
	view: ViewConfig,
): boolean {
	if (!view.read) return true;
	const needed = Array.isArray(view.read) ? view.read : [view.read];
	return needed.some((permission) => role.grants.includes(permission));
}

/** Tabel layar dimiliki modul yang aktif? (layar lintas modul seperti Kitab di Akademik). */
export function ownedByActiveModule(
	view: ViewConfig,
	active: Set<string>,
): boolean {
	const owner = tableModule(view.table);
	return !owner || active.has(owner);
}

/**
 * Layar modul induk yang datanya kini milik modul faset (mis. Tahfidz di Boarding)
 * tampil di menu fasetnya, bukan di menu induk. Tautan lama tetap terbuka.
 */
export function shownUnderFacet(view: ViewConfig): boolean {
	return !view.dataModule && facetOfTable(view.table) !== undefined;
}

/** Menu portal disaring modul aktif; `enabledModules` kosong/undefined = tanpa saringan. */
function availableLinks<T extends { href: string }>(
	links: T[],
	enabledModules?: readonly string[],
): T[] {
	if (!enabledModules) return links;
	return links.filter((link) => portalLinkAvailable(link.href, enabledModules));
}

/** Bilah bawah portal memuat 5 item; isi ulang dari "lainnya" bila ada yang tersaring. */
function balancePortalNav(
	nav: { primary: PortalItem[]; more: PortalItem[] },
	enabledModules?: readonly string[],
): { primary: PortalItem[]; more: PortalItem[] } {
	const primary = availableLinks(nav.primary, enabledModules);
	const more = availableLinks(nav.more, enabledModules);
	const primaryHrefs = new Set(primary.map((item) => item.href));
	const rest = more.filter((item) => !primaryHrefs.has(item.href));
	while (primary.length < 5 && rest.length > 0) {
		const next = rest.shift();
		if (next) primary.push(next);
	}
	return { primary, more: rest };
}

/**
 * K-51: modul operasional lembaga yang hanya berlaku di skala lembaga. Cermin
 * `INSTITUTION_ONLY` di `tools/analysis/gen_module_manifests.py`; uji
 * `moduleNav.test.ts` memastikan daftar ini sama dengan manifest `applies_to.scopes`.
 */
export const INSTITUTION_ONLY_MODULES: ReadonlySet<string> = new Set([
	"attendance",
	"boarding",
	"cbt",
	"counseling",
	"courses",
	"elearning",
	"evote",
	"student_affairs",
	"teaching_modules",
	"library",
	"pos",
	"inventory",
	"assets",
	"industry",
	"id_cards",
	// 63 modul: faset modul induk lembaga dan layanan operasional lembaga.
	"tahfidz",
	"permits",
	"health",
	"question_bank",
	"discipline",
	"alumni",
	"parent_shop",
	"guest_house",
	"kiosk",
	"transport",
	"front_office",
]);

/** Apakah modul boleh tampil di skala ruang kerja ini (yayasan hanya data dasar/pengguna). */
export function moduleAllowedForScope(
	code: string,
	scopeType?: string | null,
): boolean {
	return scopeType !== "FOUNDATION" || !INSTITUTION_ONLY_MODULES.has(code);
}

export function buildLiveNav(input: LiveNavInput): NavSection[] {
	const active = new Set(input.enabledModules);
	const baseRole = roleByCode(
		input.roleCode ?? (input.isSuperadmin ? "FOUNDATION_ADMIN" : "STAFF"),
	);
	// Izin server menang atas peta peran demo (peran kustom, perubahan ROLE_GRANTS).
	const serverGrants =
		input.permissions && input.permissions.length > 0
			? input.permissions
			: null;
	const role = serverGrants
		? { ...baseRole, grants: serverGrants as typeof baseRole.grants }
		: baseRole;
	const canManage = canManageWorkspace({
		isSuperadmin: input.isSuperadmin,
		roleCode: input.roleCode,
		permissions: input.permissions,
	});
	const canApprove = input.isSuperadmin || role.grants.includes("APPROVE");

	const topLinks: NavLink[] = [
		{ label: "Beranda", href: "/", icon: "home", exact: true },
	];
	if (active.has("approvals") && canApprove) {
		topLinks.push({
			// K-53 P2-3: "Persetujuan masuk" (antrean keputusan), modulnya sendiri
			// bernama "Persetujuan" — tidak lagi memakai istilah ketiga "Kotak persetujuan".
			label: "Persetujuan masuk",
			href: viewHref("approvals", "kotak-masuk"),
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
			{ label: rolesLabel(true), href: "/roles", icon: "shield" },
			{ label: "Katalog modul", href: "/apps", icon: "box" },
			{ label: "Domain", href: "/domain", icon: "globe" },
		);
		// K-51: tautan inti hanya tampil bila ada isi yang bisa dikelola.
		if (input.hasNumbering !== false) {
			workspaceLinks.push({
				label: "Nomor induk",
				href: "/numbering",
				icon: "hash",
			});
		}
		workspaceLinks.push({
			label: "Kop & cetak",
			href: "/print-settings",
			icon: "printer",
		});
		if (input.hasMobileBranding !== false) {
			workspaceLinks.push({
				label: "Aplikasi mobile",
				href: "/mobile",
				icon: "smartphone",
			});
		}
		if (input.hasSharing !== false) {
			workspaceLinks.push({
				label: "Berbagi data",
				href: "/sharing",
				icon: "share",
			});
		}
		if (input.isSuperadmin) {
			workspaceLinks.push({ label: "Server", href: "/server", icon: "server" });
		}
		workspaceLinks.push(
			{ label: "Log audit", href: "/audit", icon: "history" },
			{ label: "Pengaturan", href: "/settings", icon: "settings" },
		);
	} else {
		workspaceLinks.push({
			label: rolesLabel(false),
			href: "/roles",
			icon: "shield",
		});
	}
	// `/reports` adalah alat tingkat lembaga (K-51); `/operations` sudah dialihkan ke modul (P2-3).
	if (input.scopeType !== "FOUNDATION") {
		if (active.has("academic")) {
			workspaceLinks.push({
				label: "Periode rapor",
				href: "/reports",
				icon: "file-text",
			});
		}
		// K-53 P2-3: "Operasional massal" (`/operations`) dihapus dari menu — aksinya ada di
		// modul Penggajian, Akuntansi, dan Feeder PDDIKTI masing-masing.
	}

	// Portal siswa/wali hanya untuk konteks siswa/wali (guard area mengalihkan staf),
	// jadi tidak ditawarkan di menu admin. Ruang pengajar tampil bila ada layanan
	// pengajar yang modulnya aktif (lebih dari Beranda + Notifikasi).
	const teacherSections = buildTeacherNav(
		input.institutionCategory,
		0,
		input.enabledModules,
	);
	const portalsSection: NavSection = {
		title: "Ruang & portal",
		links:
			input.scopeType !== "FOUNDATION" && teacherSections.length > 1
				? [{ label: "Ruang pengajar", href: "/teacher", icon: "school" }]
				: [],
	};

	const moduleSections: NavSection[] = modulesByCategory(active)
		.map((group) => ({
			title: `${group.tier} · ${group.category}`,
			links: group.modules
				.filter(
					(m) =>
						// Domain modul/grup hanya menampilkan anggotanya.
						hostsModule(input.hostModules, m.code) &&
						// K-51: yayasan tidak menampilkan modul operasional lembaga.
						moduleAllowedForScope(m.code, input.scopeType) &&
						moduleAllowedInContext(
							m,
							input.institutionCategory,
							input.scopeType,
						) &&
						(canManage || !role.modules || role.modules.includes(m.code)),
				)
				.map((m): NavLink & { children: NavLink[] } => {
					const views = m.views.filter(
						(v) =>
							!v.hidden &&
							viewAllowedInContext(
								v,
								input.institutionCategory,
								input.scopeType,
							) &&
							canReadView(role, v) &&
							// Admin bisa mencabut akses lihat per layar lewat tab "Akses fitur";
							// menu ikut hilang supaya tidak berujung 403 saat dibuka.
							featureAllows(input.featureGrants, v.module, v.table, "view") !==
								false &&
							// Layar yang tabelnya milik modul nonaktif tidak ditawarkan:
							// API-nya pasti 403 (`MODULE_NOT_ENABLED`).
							ownedByActiveModule(v, active) &&
							!shownUnderFacet(v),
					);
					return {
						label: m.label,
						href: `/modules/${m.code}`,
						icon: m.icon,
						badge:
							m.code === "approvals" && canApprove && input.pendingApprovals
								? input.pendingApprovals
								: undefined,
						children: views.map((v) => ({
							label: liveViewLabel(v, input.institutionCategory),
							href: viewHref(m.code, v.key),
						})),
					};
				})
				.filter((l) => l.children.length > 0),
		}))
		.filter((s) => s.links.length > 0);

	const extraLinks = serverModuleLinks(
		(input.serverModules ?? []).filter((m) =>
			moduleAllowedForScope(m.code, input.scopeType),
		),
		active,
		canManage,
		input.hostModules,
	);
	if (extraLinks.length > 0) {
		moduleSections.push({
			title: "Plugin · Modul tambahan",
			links: extraLinks,
		});
	}

	return [
		{ links: topLinks },
		{ title: "Ruang kerja", links: workspaceLinks },
		...(portalsSection.links.length > 0 ? [portalsSection] : []),
		...moduleSections,
	];
}

/**
 * Menu ruang pengajar. Dengan `enabledModules`, tautan yang modul pemiliknya tidak
 * aktif disembunyikan dan bagian yang menjadi kosong dibuang.
 */
export function buildTeacherNav(
	category?: string | null,
	unreadCount?: number,
	enabledModules?: readonly string[],
): NavSection[] {
	return buildTeacherNavAll(category, unreadCount)
		.map((section) => ({
			...section,
			links: availableLinks(section.links, enabledModules),
		}))
		.filter((section) => section.links.length > 0);
}

function buildTeacherNavAll(
	category?: string | null,
	unreadCount?: number,
): NavSection[] {
	const cat = normCategory(category) ?? "FORMAL";
	const t = getTerminology(cat);
	const base: NavSection = {
		links: [
			{ label: "Beranda", href: "/teacher", icon: "home", exact: true },
			{
				label: "Notifikasi",
				href: portalHref("/teacher/notifications"),
				icon: "bell",
				badge: unreadCount || undefined,
			},
		],
	};
	const staff: NavSection = {
		title: "Kepegawaian saya",
		links: [
			{
				label: "Presensi saya",
				href: portalHref("/teacher/my-attendance"),
				icon: "map-pin",
			},
			{
				label: "Cuti & izin",
				href: portalHref("/teacher/leave"),
				icon: "calendar-off",
			},
			{
				label: "Klaim biaya",
				href: portalHref("/teacher/claims"),
				icon: "wallet-card",
			},
			{
				label: "Slip gaji",
				href: portalHref("/teacher/payslips"),
				icon: "banknote",
			},
			{
				label: "Penilaian kinerja",
				href: portalHref("/teacher/performance"),
				icon: "award",
			},
			{
				label: "Ajukan surat",
				href: portalHref("/teacher/letters"),
				icon: "file-signature",
			},
			{
				label: "Kartu digital",
				href: portalHref("/teacher/cards"),
				icon: "id-card",
			},
		],
	};
	if (cat === "PESANTREN" || cat === "DINIYAH") {
		return [
			base,
			{
				title: "Mengajar diniyah",
				links: [
					{
						label: "Jadwal ngaji",
						href: portalHref("/teacher/schedule"),
						icon: "calendar",
					},
					{
						label: "Kelas diniyah",
						href: portalHref("/teacher/classes"),
						icon: "users",
					},
					{
						label: "Presensi diniyah",
						href: portalHref("/teacher/attendance"),
						icon: "clipboard-check",
					},
					{
						label: "Nilai diniyah",
						href: portalHref("/teacher/grades"),
						icon: "table",
					},
					{
						label: "Progres kitab",
						href: portalHref("/teacher/kitab"),
						icon: "book-open",
					},
				],
			},
			...(cat === "PESANTREN"
				? [
						{
							title: "Tahfidz",
							links: [
								{
									label: "Halaqah & setoran",
									href: portalHref("/teacher/halaqah"),
									icon: "book",
								},
							],
						},
					]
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
					{
						label: "Jadwal kuliah",
						href: portalHref("/teacher/schedule"),
						icon: "calendar",
					},
					{
						label: "Kelas kuliah",
						href: portalHref("/teacher/classes"),
						icon: "users",
					},
					{
						label: "Presensi & BAP",
						href: portalHref("/teacher/attendance"),
						icon: "clipboard-check",
					},
					{
						label: "Nilai mata kuliah",
						href: portalHref("/teacher/grades"),
						icon: "table",
					},
					{
						label: "Kelas daring (LMS)",
						href: portalHref("/teacher/lms"),
						icon: "monitor",
					},
					{
						label: "Ujian (CBT)",
						href: portalHref("/teacher/exams"),
						icon: "clipboard",
					},
				],
			},
			{
				title: "Dosen PA",
				links: [
					{
						label: "Perwalian KRS",
						href: portalHref("/teacher/advising"),
						icon: "clipboard-check",
					},
				],
			},
			staff,
		];
	}
	if (cat === "NON_FORMAL") {
		return [
			base,
			{
				title: "Melatih",
				links: [
					{
						label: "Jadwal sesi",
						href: portalHref("/teacher/schedule"),
						icon: "calendar",
					},
					{
						label: "Angkatan saya",
						href: portalHref("/teacher/classes"),
						icon: "users",
					},
					{
						label: "Presensi & jurnal sesi",
						href: portalHref("/teacher/attendance"),
						icon: "clipboard-check",
					},
					{
						label: "Penilaian kompetensi",
						href: portalHref("/teacher/grades"),
						icon: "table",
					},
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
				{
					label: "Jadwal mengajar",
					href: portalHref("/teacher/schedule"),
					icon: "calendar",
				},
				{
					label: `${t.group} saya`,
					href: portalHref("/teacher/classes"),
					icon: "users",
				},
				{
					label: "Presensi kelas",
					href: portalHref("/teacher/attendance"),
					icon: "clipboard-check",
				},
				{
					label: "Penilaian",
					href: portalHref("/teacher/grades"),
					icon: "table",
				},
				{
					label: "Kelas daring (LMS)",
					href: portalHref("/teacher/lms"),
					icon: "monitor",
				},
				{
					label: "Ujian (CBT)",
					href: portalHref("/teacher/exams"),
					icon: "clipboard",
				},
				{
					label: "Modul ajar",
					href: portalHref("/teacher/lesson-plans"),
					icon: "book-open",
				},
			],
		},
		{
			title: "Wali kelas & kesiswaan",
			links: [
				{
					label: "Rapor",
					href: portalHref("/teacher/report-cards"),
					icon: "file-text",
				},
				{
					label: "Usulan kenaikan kelas",
					href: portalHref("/teacher/promotions"),
					icon: "trophy",
				},
				{
					label: "Poin pelanggaran",
					href: portalHref("/teacher/student-affairs"),
					icon: "flag",
				},
			],
		},
		staff,
	];
}

export function buildStudentPortalNav(
	category?: string | null,
	enabledModules?: readonly string[],
): { primary: PortalItem[]; more: PortalItem[] } {
	return balancePortalNav(studentPortalNavAll(category), enabledModules);
}

function studentPortalNavAll(category?: string | null): {
	primary: PortalItem[];
	more: PortalItem[];
} {
	const cat = normCategory(category) ?? "FORMAL";
	if (cat === "PESANTREN") {
		return {
			primary: [
				{ label: "Beranda", href: "/student", icon: "home", exact: true },
				{
					label: "Tahfidz",
					href: portalHref("/student/memorization"),
					icon: "book",
				},
				{
					label: "Diniyah",
					href: portalHref("/student/grades"),
					icon: "award",
				},
				{
					label: "Ibadah",
					href: portalHref("/student/prayer"),
					icon: "clipboard-check",
				},
				{
					label: "Uang saku",
					href: portalHref("/student/wallet"),
					icon: "wallet",
				},
			],
			more: [
				{
					label: "Jadwal ngaji",
					href: portalHref("/student/schedule"),
					icon: "calendar",
				},
				{
					label: "Asrama & izin",
					href: portalHref("/student/dormitory"),
					icon: "home",
				},
				{
					label: "Pelanggaran",
					href: portalHref("/student/student-affairs"),
					icon: "flag",
				},
				{
					label: "Syahriah",
					href: portalHref("/student/invoices"),
					icon: "receipt",
				},
				{
					label: "Ajuan surat",
					href: portalHref("/student/letters"),
					icon: "file-signature",
				},
				{
					label: "Kartu santri",
					href: portalHref("/student/cards"),
					icon: "id-card",
				},
			],
		};
	}
	if (cat === "HIGHER_ED") {
		return {
			primary: [
				{ label: "Beranda", href: "/student", icon: "home", exact: true },
				{
					label: "KRS",
					href: portalHref("/student/study-plan"),
					icon: "clipboard-check",
				},
				{
					label: "KHS",
					href: portalHref("/student/transcripts"),
					icon: "file-text",
				},
				{
					label: "Jadwal",
					href: portalHref("/student/schedule"),
					icon: "calendar",
				},
				{
					label: "UKT",
					href: portalHref("/student/invoices"),
					icon: "receipt",
				},
			],
			more: [
				{
					label: "Kelas daring",
					href: portalHref("/student/classes"),
					icon: "monitor",
				},
				{
					label: "Ujian",
					href: portalHref("/student/exams"),
					icon: "clipboard",
				},
				{
					label: "Presensi kuliah",
					href: portalHref("/student/attendance"),
					icon: "clock",
				},
				{
					label: "Perpustakaan",
					href: portalHref("/student/library"),
					icon: "library",
				},
				{
					label: "Ajuan surat",
					href: portalHref("/student/letters"),
					icon: "file-signature",
				},
				{
					label: "Dompet",
					href: portalHref("/student/wallet"),
					icon: "wallet",
				},
				{ label: "KTM", href: portalHref("/student/cards"), icon: "id-card" },
			],
		};
	}
	if (cat === "NON_FORMAL") {
		return {
			primary: [
				{ label: "Beranda", href: "/student", icon: "home", exact: true },
				{
					label: "Jadwal sesi",
					href: portalHref("/student/schedule"),
					icon: "calendar",
				},
				{
					label: "Kompetensi",
					href: portalHref("/student/competencies"),
					icon: "award",
				},
				{
					label: "Presensi",
					href: portalHref("/student/attendance"),
					icon: "clock",
				},
				{
					label: "Biaya",
					href: portalHref("/student/invoices"),
					icon: "receipt",
				},
			],
			more: [
				{
					label: "Ajuan surat",
					href: portalHref("/student/letters"),
					icon: "file-signature",
				},
				{
					label: "Kartu peserta",
					href: portalHref("/student/cards"),
					icon: "id-card",
				},
			],
		};
	}
	return {
		primary: [
			{ label: "Beranda", href: "/student", icon: "home", exact: true },
			{ label: "Kelas", href: portalHref("/student/classes"), icon: "monitor" },
			{ label: "Ujian", href: portalHref("/student/exams"), icon: "clipboard" },
			{ label: "Nilai", href: portalHref("/student/grades"), icon: "award" },
			{ label: "Dompet", href: portalHref("/student/wallet"), icon: "wallet" },
		],
		more: [
			{
				label: "Jadwal",
				href: portalHref("/student/schedule"),
				icon: "calendar",
			},
			{
				label: "Presensi",
				href: portalHref("/student/attendance"),
				icon: "clock",
			},
			{
				label: "Rapor",
				href: portalHref("/student/report-cards"),
				icon: "file-text",
			},
			{
				label: "Perpustakaan",
				href: portalHref("/student/library"),
				icon: "library",
			},
			{
				label: "Tagihan",
				href: portalHref("/student/invoices"),
				icon: "receipt",
			},
			{ label: "E-Vote", href: portalHref("/student/evote"), icon: "vote" },
			{
				label: "Konseling",
				href: portalHref("/student/counseling"),
				icon: "heart",
			},
			{
				label: "Poin pelanggaran",
				href: portalHref("/student/student-affairs"),
				icon: "flag",
			},
			{
				label: "PKL",
				href: portalHref("/student/internship"),
				icon: "briefcase",
			},
			{
				label: "Ajuan surat",
				href: portalHref("/student/letters"),
				icon: "file-signature",
			},
			{ label: "Kartu", href: portalHref("/student/cards"), icon: "id-card" },
		],
	};
}

export function buildGuardianPortalNav(
	category?: string | null,
	enabledModules?: readonly string[],
): { primary: PortalItem[]; more: PortalItem[] } {
	return balancePortalNav(guardianPortalNavAll(category), enabledModules);
}

function guardianPortalNavAll(category?: string | null): {
	primary: PortalItem[];
	more: PortalItem[];
} {
	const pondok = normCategory(category) === "PESANTREN";
	return {
		primary: pondok
			? [
					{ label: "Beranda", href: "/guardian", icon: "home", exact: true },
					{
						label: "Tahfidz",
						href: portalHref("/guardian/memorization"),
						icon: "book",
					},
					{
						label: "Ibadah",
						href: portalHref("/guardian/prayer"),
						icon: "clipboard-check",
					},
					{
						label: "Syahriah",
						href: portalHref("/guardian/invoices"),
						icon: "receipt",
					},
					{
						label: "Uang saku",
						href: portalHref("/guardian/wallet"),
						icon: "wallet",
					},
				]
			: [
					{ label: "Beranda", href: "/guardian", icon: "home", exact: true },
					{
						label: "Tagihan",
						href: portalHref("/guardian/invoices"),
						icon: "receipt",
					},
					{
						label: "Kehadiran",
						href: portalHref("/guardian/attendance"),
						icon: "clock",
					},
					{
						label: "Nilai",
						href: portalHref("/guardian/grades"),
						icon: "award",
					},
					{
						label: "Dompet",
						href: portalHref("/guardian/wallet"),
						icon: "wallet",
					},
				],
		more: pondok
			? [
					{
						label: "Izin pulang",
						href: portalHref("/guardian/leave-permits"),
						icon: "door",
					},
					{
						label: "Sambang",
						href: portalHref("/guardian/visits"),
						icon: "calendar",
					},
					{
						label: "Asrama",
						href: portalHref("/guardian/dormitory"),
						icon: "home",
					},
					{
						label: "Nilai diniyah",
						href: portalHref("/guardian/grades"),
						icon: "award",
					},
					{
						label: "Kedisiplinan",
						href: portalHref("/guardian/student-affairs"),
						icon: "flag",
					},
					{
						label: "Ajuan surat",
						href: portalHref("/guardian/letters"),
						icon: "file-text",
					},
					{
						label: "Rapor",
						href: portalHref("/guardian/report-cards"),
						icon: "file-text",
					},
					{
						label: "Pengumuman",
						href: portalHref("/guardian/announcements"),
						icon: "megaphone",
					},
				]
			: [
					{
						label: "Izin",
						href: portalHref("/guardian/leave-permits"),
						icon: "door",
					},
					{
						label: "Konseling",
						href: portalHref("/guardian/counseling"),
						icon: "heart",
					},
					{
						label: "Poin pelanggaran",
						href: portalHref("/guardian/student-affairs"),
						icon: "flag",
					},
					{
						label: "Ajuan surat",
						href: portalHref("/guardian/letters"),
						icon: "file-text",
					},
					{
						label: "Rapor",
						href: portalHref("/guardian/report-cards"),
						icon: "file-text",
					},
					{
						label: "Pengumuman",
						href: portalHref("/guardian/announcements"),
						icon: "megaphone",
					},
				],
	};
}

export function flattenLiveSearchLinks(sections: NavSection[]): SearchItem[] {
	const items: SearchItem[] = [];
	for (const s of sections) {
		for (const l of s.links) {
			items.push({
				label: l.label,
				sub: s.title ?? "Menu utama",
				href: l.href,
				icon: l.icon,
			});
			if (l.children) {
				for (const c of l.children) {
					items.push({
						label: c.label,
						sub: l.label,
						href: c.href,
						icon: l.icon,
					});
				}
			}
		}
	}
	return items;
}

export { MODULES };
