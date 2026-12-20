// Menu situs publik per Host (Fase 4 audit navigasi). Item hanya tampil bila
// modul pemiliknya aktif pada ruang kerja Host (`public_modules` dari
// `/public/host-context`). Verifikasi dokumen selalu ada karena tautannya
// tercetak di QR dokumen yang sudah beredar.

export interface PublicNavItem {
	label: string;
	href: string;
	/** Modul yang harus aktif; null = selalu tampil. */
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

/** Halaman publik ber-shell situs (bukan shell admin/portal). */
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

export function publicNav(publicModules: readonly string[]): PublicNavItem[] {
	return PUBLIC_NAV.filter(
		(item) => item.module === null || publicModules.includes(item.module),
	);
}

/** Item aktif: `/` hanya cocok persis, selainnya cocok awalan. */
export function isActiveNav(href: string, path: string): boolean {
	return href === "/"
		? path === "/"
		: path === href || path.startsWith(`${href}/`);
}
