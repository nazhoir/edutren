// Public site menu per Host (navigation audit Phase 4). Items only show when
// their owning module is active in the Host's workspace (`public_modules` from
// `/public/host-context`). Document verification is always present because its link
// is printed on the QR codes of documents already in circulation.

export interface PublicNavItem {
	label: string;
	href: string;
	/** The module that must be active; null = always shown. */
	module: string | null;
}

export const PUBLIC_NAV: readonly PublicNavItem[] = [
	{ label: "Beranda", href: "/", module: null },
	{ label: "Berita", href: "/news", module: "website" },
	{ label: "Pendaftaran", href: "/admission", module: "students" },
	{ label: "Repositori", href: "/repository", module: "repository" },
	{ label: "Jurnal", href: "/journals", module: "journal" },
	{ label: "Verifikasi dokumen", href: "/verify", module: null },
];

/** Public pages with the site shell (not the admin/portal shell). */
export const PUBLIC_PAGE_PREFIXES = [
	"/news",
	"/admission",
	"/repository",
	"/journals",
	"/verify",
] as const;

export function isPublicPage(path: string): boolean {
	return PUBLIC_PAGE_PREFIXES.some(
		(prefix) => path === prefix || path.startsWith(`${prefix}/`),
	);
}

/** `admission`: an institution takes applications here, also when its Foundation owns the address. */
export function publicNav(
	publicModules: readonly string[],
	admission = false,
): PublicNavItem[] {
	return PUBLIC_NAV.filter(
		(item) =>
			item.module === null ||
			publicModules.includes(item.module) ||
			(admission && item.href === "/admission"),
	);
}

/** Active item: `/` only matches exactly, others match by prefix. */
export function isActiveNav(href: string, path: string): boolean {
	return href === "/"
		? path === "/"
		: path === href || path.startsWith(`${href}/`);
}
