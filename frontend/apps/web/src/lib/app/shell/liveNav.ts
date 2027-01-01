// Navigation for all areas of the real app — 100% Indonesian labels,
// with real English URLs (`/apps`, `/onboarding`, `/users`, `/roles`, `/modules/<code>/<view>`, etc.).
import type { ModuleUi } from "@edutren/api-client";
import { getTerminology, type InstitutionCategory } from "@edutren/i18n-terms";
import type { NavLink, NavSection } from "../../shared/core/errors";
import { moduleAccess } from "../../shared/core/foundationPolicy";
import {
	canManageWorkspace,
	type FeatureGrant,
	featureAllows,
	roleByCode,
	rolesLabel,
} from "../../shared/core/index";
import type { ViewConfig } from "../../modules/index";
import {
	MODULES,
	moduleByCode,
	modulesByCategory,
	type RegisteredModule,
} from "../../modules/index";
import { facetOfTable } from "../../modules/facets";
import { managersOnly } from "../adapter";
import { readsRows } from "../data/writeAccess";
import { tableModule } from "../capabilities";
import { hostsModule } from "./hostScope";
import type { SearchItem } from "./LiveCommandPalette.svelte";
import { portalHref, portalLinkAvailable } from "./portalRoutes";
import { mayTeach, STAFF_HOME, STAFF_PAGES, STORE_MODULES } from "./routes";
import { viewHref } from "../viewSlugs";

export interface LiveNavInput {
	enabledModules: string[];
	roleCode?: string | null;
	isSuperadmin: boolean;
	institutionCategory?: string | null;
	scopeType?: string | null;
	unreadCount?: number;
	pendingApprovals?: number;
	/** Modules shown on this module/group domain; empty = all active modules. */
	hostModules?: string[];
	/**
	 * K-51: core links with capabilities. `false` hides the link when there is no
	 * content to manage (e.g. no number formats, datasets, or brands yet);
	 * `undefined`/`true` still shows it (the default for contexts that already have content).
	 */
	hasNumbering?: boolean;
	hasMobileBranding?: boolean;
	hasSharing?: boolean;
	/**
	 * Effective permissions of the active role from the server (`/auth/me`). When set, they are the
	 * menu's source of truth; the demo role map is only a fallback while permissions are not loaded.
	 */
	permissions?: string[];
	/** The active role's "Feature access" override (`module/table`); `can_view=false` hides the menu. */
	featureGrants?: FeatureGrant[];
	/**
	 * Web menus of active modules from the server manifest (`/apps/ui`). The local registry wins
	 * for modules it knows; the rest (`.pmod` packages) use this menu.
	 */
	serverModules?: ModuleUi[];
}

/**
 * Manifest menu permission (`<module>.<action>`). A per-role permission map for third-party
 * packages does not exist yet, so only the `manage` action is filtered in the menu; the module API
 * still enforces its own permissions.
 */
export function serverMenuAllowed(
	permission: string | null | undefined,
	canManage: boolean,
): boolean {
	if (!permission) return true;
	return permission.split(".")[1] !== "manage" || canManage;
}

/** Menus of active modules the local registry does not know, from the server manifest. */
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
	// K-60: operational academic screens are only for institutions; basic academic data
	// has no `scopes` so it still shows in foundations and institutions.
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
 * K-61: basic academic data set by the Foundation is only read by institutions
 * linked to a Foundation. Foundations and standalone institutions are not affected.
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

/** May the role read this view? An empty `view.read` = open to staff. */
export function canReadView(
	role: ReturnType<typeof roleByCode>,
	view: ViewConfig,
): boolean {
	// Custom screens bring their own endpoints.
	if (
		!view.custom &&
		managersOnly(view.table, view.module) &&
		!readsRows(role.grants, view.table)
	)
		return false;
	if (!view.read) return true;
	const needed = Array.isArray(view.read) ? view.read : [view.read];
	return needed.some((permission) => role.grants.includes(permission));
}

/** Is the screen's table owned by an active module? (cross-module screens like Kitab in Academic). */
export function ownedByActiveModule(
	view: ViewConfig,
	active: Set<string>,
): boolean {
	const owner = tableModule(view.table);
	return !owner || active.has(owner);
}

/**
 * Parent module screens whose data now belongs to a facet module (e.g. Tahfidz in Boarding)
 * show in the facet's menu, not the parent's. Old links still open.
 */
export function shownUnderFacet(view: ViewConfig): boolean {
	return !view.dataModule && facetOfTable(view.table) !== undefined;
}

/** The portal menu is filtered by active modules; empty/undefined `enabledModules` = no filter. */
function availableLinks<T extends { href: string }>(
	links: T[],
	enabledModules?: readonly string[],
): T[] {
	if (!enabledModules) return links;
	return links.filter((link) => portalLinkAvailable(link.href, enabledModules));
}

/** The portal bottom bar holds 5 items; refill it from "lainnya" when some are filtered out. */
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
 * K-51: institution operational modules that only apply at the institution scale. Mirrors
 * `INSTITUTION_ONLY` in `tools/gen/gen_module_manifests.py`; the
 * `moduleNav.test.ts` test ensures this list matches the manifest `applies_to.scopes`.
 */
export const INSTITUTION_ONLY_MODULES: ReadonlySet<string> = new Set([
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
	// 63 modules: facets of institution parent modules and institution operational services.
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

/** May the module show at this workspace scale (foundations only get basic data/users). */
export function moduleAllowedForScope(
	code: string,
	scopeType?: string | null,
): boolean {
	return scopeType !== "FOUNDATION" || !INSTITUTION_ONLY_MODULES.has(code);
}

/** The active role with its effective permissions, and whether it runs the workspace. */
function roleOf(input: LiveNavInput) {
	const baseRole = roleByCode(
		input.roleCode ?? (input.isSuperadmin ? "FOUNDATION_ADMIN" : "STAFF"),
	);
	// Server permissions win over the demo role map (custom roles, ROLE_GRANTS changes).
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
	return { role, canManage };
}

/** The screens of a module this role may open here; both the sidebar and the module home use it. */
export function openViews(
	input: LiveNavInput,
	mod: RegisteredModule,
): ViewConfig[] {
	const { role } = roleOf(input);
	const active = new Set(input.enabledModules);
	return mod.views.filter(
		(v) =>
			!v.hidden &&
			viewAllowedInContext(v, input.institutionCategory, input.scopeType) &&
			canReadView(role, v) &&
			// The admin can revoke view access per screen through the "Akses fitur" tab;
			// the menu disappears too so it does not end in a 403 when opened.
			featureAllows(input.featureGrants, v.module, v.table, "view") !== false &&
			// Screens whose table belongs to a disabled module are not offered:
			// their API would certainly return 403 (`MODULE_NOT_ENABLED`).
			ownedByActiveModule(v, active),
	);
}

/** Every address a menu offers, so other screens link only to what the role can open. */
export function menuHrefs(sections: readonly NavSection[]): Set<string> {
	return new Set(
		sections.flatMap(({ links }) =>
			links.flatMap((link) => [
				link.href,
				...(link.children ?? []).map((child) => child.href),
			]),
		),
	);
}

/** Whether this role decides on requests; only then is the approval queue its to read. */
export const decides = (input: LiveNavInput): boolean =>
	Boolean(input.isSuperadmin) || roleOf(input).role.grants.includes("APPROVE");

export function buildLiveNav(input: LiveNavInput): NavSection[] {
	const active = new Set(input.enabledModules);
	const { role, canManage } = roleOf(input);
	const canApprove = decides(input);

	const topLinks: NavLink[] = [
		{ label: "Beranda", href: "/", icon: "home", exact: true },
	];
	if (active.has("approvals") && canApprove) {
		topLinks.push({
			// K-53 P2-3: "Persetujuan masuk" (the decision queue); the module itself is
			// named "Persetujuan" — the third term "Kotak persetujuan" is no longer used.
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
	topLinks.push({
		label: "Pengumuman",
		href: "/announcements",
		icon: "megaphone",
	});

	// The workspace profile is for whoever runs or leads the school.
	const workspaceLinks: NavLink[] =
		canManage || canApprove
			? [{ label: "Profil & lembaga", href: "/onboarding", icon: "building" }]
			: [];
	if (canManage) {
		workspaceLinks.push(
			{ label: "Pengguna & penugasan", href: "/users", icon: "users" },
			{ label: rolesLabel(true), href: "/roles", icon: "shield" },
			{ label: "Katalog modul", href: "/apps", icon: "box" },
			{ label: "Domain", href: "/domain", icon: "globe" },
		);
		// K-51: core links only show when there is content to manage.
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
	/** A built-in role with a job of its own only sees the modules of that job. */
	const hasJobIn = (code: string) =>
		canManage || !role.modules || role.modules.includes(code);
	// `/reports` is an institution-level tool (K-51); `/operations` has been redirected to the modules (P2-3).
	if (input.scopeType !== "FOUNDATION") {
		if (
			active.has("academic") &&
			hasJobIn("academic") &&
			(canManage || role.grants.includes("ACADEMIC_WRITE"))
		) {
			workspaceLinks.push({
				label: "Periode rapor",
				href: "/reports",
				icon: "file-text",
			});
		}
		// K-53 P2-3: "Operasional massal" (`/operations`) was removed from the menu — its actions live in
		// the Payroll, Accounting, and PDDIKTI Feeder modules respectively.
	}

	// The student/guardian portal is only for student/guardian contexts (the area guard redirects staff),
	// so it is not offered here. The teaching room is offered to teachers only (K-81); everyone
	// else finds their own attendance, leave, and payslips under "Kepegawaian saya".
	const personalLinks: NavLink[] = mayTeach({
		scope_type: input.scopeType ?? "",
		role_code: input.roleCode ?? "",
		permissions: input.permissions,
	})
		? [{ label: "Ruang pengajar", href: "/teacher", icon: "school" }]
		: input.scopeType === "FOUNDATION"
			? []
			: staffLinks(input.enabledModules);

	const moduleSections: NavSection[] = modulesByCategory(active)
		.map((group) => ({
			title: `${group.tier} · ${group.category}`,
			links: group.modules
				.filter(
					(m) =>
						// A module/group domain only shows its members.
						hostsModule(input.hostModules, m.code) &&
						moduleAccess(
							{
								role_code: input.roleCode ?? "",
								scope_type: input.scopeType ?? "",
							},
							m.code,
						) !== "closed" &&
						// K-51: foundations do not show institution operational modules.
						moduleAllowedForScope(m.code, input.scopeType) &&
						moduleAllowedInContext(
							m,
							input.institutionCategory,
							input.scopeType,
						) &&
						hasJobIn(m.code),
				)
				.map((m): NavLink & { children: NavLink[] } => {
					const views = openViews(input, m).filter((v) => !shownUnderFacet(v));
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
		...(personalLinks.length > 0
			? [{ title: "Untuk saya", links: personalLinks }]
			: []),
		...moduleSections,
	];
}

/**
 * Menu of the shop (`/store`): what a cashier or shop manager may open, one tap each. Shop staff
 * are often not teachers, so nothing of the school's other work is in it (K-81).
 */
export function buildStoreNav(input: LiveNavInput): NavSection[] {
	const active = new Set(input.enabledModules);
	const groups = new Map<string, NavLink[]>();
	for (const code of STORE_MODULES) {
		const mod = moduleByCode(code);
		if (!mod || !active.has(code)) continue;
		for (const view of openViews(input, mod)) {
			const group = view.group ?? mod.label;
			groups.set(group, [
				...(groups.get(group) ?? []),
				{
					label: liveViewLabel(view, input.institutionCategory),
					href: viewHref(code, view.key),
					icon: view.icon ?? mod.icon,
				},
			]);
		}
	}
	const own = staffLinks(input.enabledModules);
	return [
		{
			links: [
				{ label: "Beranda toko", href: "/store", icon: "home", exact: true },
				{
					label: "Notifikasi",
					href: "/notifications",
					icon: "bell",
					badge: input.unreadCount || undefined,
				},
			],
		},
		...[...groups].map(([title, links]) => ({ title, links })),
		...(own.length > 0 ? [{ title: "Untuk saya", links: own }] : []),
	];
}

const STAFF_SERVICES: Record<
	(typeof STAFF_PAGES)[number],
	{ label: string; icon: string }
> = {
	"my-attendance": { label: "Presensi saya", icon: "map-pin" },
	leave: { label: "Cuti & izin", icon: "calendar-off" },
	claims: { label: "Klaim biaya", icon: "wallet-card" },
	payslips: { label: "Slip gaji", icon: "banknote" },
	performance: { label: "Penilaian kinerja", icon: "award" },
	letters: { label: "Ajukan surat", icon: "file-signature" },
	cards: { label: "Kartu digital", icon: "id-card" },
};

/** An employee's own pages under `home`, only those whose module is active. */
export function staffServices(
	home: string,
	enabledModules?: readonly string[],
): (NavLink & { icon: string })[] {
	return availableLinks(
		STAFF_PAGES.map((page) => ({
			...STAFF_SERVICES[page],
			href: portalHref(`${home}/${page}`),
		})),
		enabledModules,
	);
}

/** One menu entry that opens to the employee's own pages. */
function staffLinks(enabledModules: readonly string[]): NavLink[] {
	const children = staffServices(STAFF_HOME, enabledModules);
	return children.length > 0
		? [
				{
					label: "Kepegawaian saya",
					href: STAFF_HOME,
					icon: "id-card",
					children,
				},
			]
		: [];
}

/**
 * Teaching room menu. With `enabledModules`, links whose owning module is not
 * active are hidden and sections that become empty are dropped.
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
			{
				label: "Pengumuman",
				href: portalHref("/teacher/announcements"),
				icon: "megaphone",
			},
		],
	};
	const staff: NavSection = {
		title: "Kepegawaian saya",
		links: staffServices("/teacher"),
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
					...(cat === "DINIYAH"
						? [
							{
								label: "Kitab & progresnya",
								href: portalHref("/teacher/kitab"),
								icon: "book-open",
							},
							]
						: []),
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
						href: portalHref("/teacher/lecture-schedule"),
						icon: "calendar",
					},
					{
						label: "Kelas kuliah",
						href: portalHref("/teacher/lectures"),
						icon: "users",
					},
					{
						label: "Presensi & BAP",
						href: portalHref("/teacher/attendance"),
						icon: "clipboard-check",
					},
					{
						label: "Nilai mata kuliah",
						href: portalHref("/teacher/course-grades"),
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
						label: "Sesi, presensi & jurnal",
						href: portalHref("/teacher/course-sessions"),
						icon: "calendar",
					},
					{
						label: "Angkatan",
						href: portalHref("/teacher/cohorts"),
						icon: "users",
					},
					{
						label: "Penilaian kompetensi",
						href: portalHref("/teacher/competency"),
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
					label: "Kenaikan kelas",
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
					label: "Pengumuman",
					href: portalHref("/student/announcements"),
					icon: "megaphone",
				},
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
					label: "Perpustakaan",
					href: portalHref("/student/library"),
					icon: "library",
				},
				{ label: "E-Vote", href: portalHref("/student/evote"), icon: "vote" },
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
					href: portalHref("/student/lecture-schedule"),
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
					label: "Pengumuman",
					href: portalHref("/student/announcements"),
					icon: "megaphone",
				},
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
				{ label: "E-Vote", href: portalHref("/student/evote"), icon: "vote" },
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
					label: "Pengumuman",
					href: portalHref("/student/announcements"),
					icon: "megaphone",
				},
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
					label: "Pengumuman",
					href: portalHref("/student/announcements"),
					icon: "megaphone",
				},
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
						label: "Toko",
						href: portalHref("/guardian/shop"),
						icon: "cart",
					},
					{
						label: "Kelas daring",
						href: portalHref("/guardian/classes"),
						icon: "monitor",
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
						label: "Toko",
						href: portalHref("/guardian/shop"),
						icon: "cart",
					},
					{
						label: "Kelas daring",
						href: portalHref("/guardian/classes"),
						icon: "monitor",
					},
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
