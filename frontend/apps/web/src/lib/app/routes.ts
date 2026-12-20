// Kelas akses halaman web dan tujuan pendaratan setelah masuk. Dipakai bersama
// oleh guard server (`hooks.server.ts`) dan guard klien (`+layout.svelte`) supaya
// keduanya tidak pernah berbeda pendapat.
//
// - `public`    : dapat dibuka tanpa login (beranda tamu, situs lembaga, verifikasi
//                 dokumen, PPDB, berita, repositori, jurnal, karier).
// - `guest`     : khusus tamu (masuk, aktivasi, penyiapan awal, daftar PPDB). Pengguna
//                 yang sudah masuk dialihkan ke area kerjanya.
// - `protected` : sisanya. Deny-by-default: halaman baru otomatis butuh sesi.

export type RouteAccess = "public" | "guest" | "protected";

/** Minimal field konteks yang dibutuhkan untuk menentukan area kerja. */
export interface ContextLike {
	scope_type: string;
	role_code: string;
}

/**
 * Aturan akses per prefiks; prefiks terpanjang menang. `/` hanya cocok persis.
 * `/public` adalah alias lama: `hooks.server.ts` mengalihkannya (308) ke `/`.
 */
export const ROUTE_RULES: readonly (readonly [string, RouteAccess])[] = [
	["/login", "guest"],
	["/activate", "guest"],
	["/setup", "guest"],
	// K-53 P2-3: langkah 2 wizard (buat ruang kerja pertama) hanya untuk pengguna
	// yang sudah masuk — setelah `/setup` membuat akun admin instans.
	["/setup/workspace", "protected"],
	["/admission/register", "guest"],
	["/admission/status", "protected"],
	["/admission", "public"],
	["/sites", "public"],
	["/verify", "public"],
	["/news", "public"],
	["/repository", "public"],
	["/journals", "public"],
	["/public", "public"],
	// Proksi API menegakkan autentikasinya sendiri.
	["/api", "public"],
] as const;

const SORTED_RULES = [...ROUTE_RULES].sort((a, b) => b[0].length - a[0].length);

export function matchesPrefix(path: string, prefix: string): boolean {
	return path === prefix || path.startsWith(`${prefix}/`);
}

/** Aset statis (`/favicon.png`, `/robots.txt`) tidak pernah dijaga. */
function isAssetPath(path: string): boolean {
	const last = path.slice(path.lastIndexOf("/") + 1);
	return path.startsWith("/_app/") || /\.[a-z0-9]{2,12}$/i.test(last);
}

export function routeAccess(path: string): RouteAccess {
	if (path === "/" || path === "") return "public";
	if (isAssetPath(path)) return "public";
	for (const [prefix, access] of SORTED_RULES) {
		if (matchesPrefix(path, prefix)) return access;
	}
	return "protected";
}

export const isGuestOnlyPath = (path: string) => routeAccess(path) === "guest";
export const isPublicPath = (path: string) => routeAccess(path) === "public";

/** Area kerja: menentukan halaman beranda dan batas `next` yang boleh dituju. */
export type Area = "admin" | "teacher" | "student" | "guardian" | "applicant";

const AREA_PREFIXES: readonly (readonly [string, Area])[] = [
	["/teacher", "teacher"],
	["/student", "student"],
	["/guardian", "guardian"],
	["/admission/status", "applicant"],
];

/** Halaman milik akun (bukan ruang kerja) yang boleh dibuka dari area mana pun. */
const ACCOUNT_PREFIXES = ["/profile", "/notifications", "/sso"];

export function areaOfPath(path: string): Area {
	for (const [prefix, area] of AREA_PREFIXES) {
		if (matchesPrefix(path, prefix)) return area;
	}
	return "admin";
}

export function areaFor(ctx: ContextLike | null | undefined): Area {
	if (!ctx) return "admin";
	if (ctx.scope_type === "STUDENT") return "student";
	if (ctx.scope_type === "GUARDIAN") return "guardian";
	const role = ctx.role_code.toUpperCase();
	if (role === "PPDB_APPLICANT") return "applicant";
	if (role === "TEACHER" || role === "GURU") return "teacher";
	// Alias lama peran portal pada konteks lembaga.
	if (role === "STUDENT" || role === "SISWA") return "student";
	if (role === "GUARDIAN" || role === "WALI") return "guardian";
	return "admin";
}

const AREA_HOME: Record<Area, string> = {
	admin: "/",
	teacher: "/teacher",
	student: "/student",
	guardian: "/guardian",
	applicant: "/admission/status",
};

/** Beranda area kerja konteks aktif. Tanpa konteks: `/` (pilih/buat ruang kerja). */
export function homeFor(ctx: ContextLike | null | undefined): string {
	return AREA_HOME[areaFor(ctx)];
}

/**
 * Normalisasi `?next=`: hanya path relatif di origin yang sama. Menolak `//host`,
 * `/\host`, skema (`javascript:`), karakter kontrol, dan halaman khusus tamu
 * (mencegah putaran `/login?next=/login`).
 */
export function safeNext(raw: string | null | undefined): string | null {
	if (!raw) return null;
	const value = raw;
	if (!value.startsWith("/") || value.startsWith("//")) return null;
	// biome-ignore lint/suspicious/noControlCharactersInRegex: memang menolak karakter kontrol.
	if (/[\\\u0000-\u001f\u007f]/.test(value)) return null;
	let parsed: URL;
	try {
		parsed = new URL(value, "http://edutren.invalid");
	} catch {
		return null;
	}
	if (parsed.origin !== "http://edutren.invalid") return null;
	if (routeAccess(parsed.pathname) === "guest") return null;
	return `${parsed.pathname}${parsed.search}${parsed.hash}`;
}

/** `next` hanya dipakai bila berada di area konteks aktif (atau halaman akun/publik). */
export function nextAllowedFor(
	next: string,
	ctx: ContextLike | null | undefined,
): boolean {
	const path = next.split(/[?#]/, 1)[0] ?? next;
	if (ACCOUNT_PREFIXES.some((prefix) => matchesPrefix(path, prefix)))
		return true;
	if (routeAccess(path) === "public") return true;
	const target = areaOfPath(path);
	const own = areaFor(ctx);
	if (target === own) return true;
	// Staf (admin/guru) boleh berpindah antar-area staf; portal tetap di areanya.
	return (
		(own === "admin" || own === "teacher") &&
		(target === "admin" || target === "teacher")
	);
}

/** Tujuan setelah sesi terbukti sah (masuk, aktivasi, tiket SSO, ganti konteks). */
export function landingAfterAuth(input: {
	next?: string | null;
	active?: ContextLike | null;
	availableCount?: number;
}): string {
	const next = safeNext(input.next);
	const active = input.active ?? null;
	if (next && nextAllowedFor(next, active)) return next;
	if (!active && input.availableCount === 0) return "/setup/workspace";
	return homeFor(active);
}

/** URL `/login` yang membawa kembali ke halaman saat ini. */
export function loginHref(path: string, search = ""): string {
	const next = safeNext(`${path}${search}`);
	return next && next !== "/"
		? `/login?next=${encodeURIComponent(next)}`
		: "/login";
}

/**
 * Halaman tamu yang tetap dibuka walau ada sesi: penukaran tiket SSO
 * (`/login?ticket=`) dan tautan aktivasi (`/activate?token=`) — akun undangan bisa
 * berbeda dengan akun yang sedang masuk; halaman menawarkan keluar lebih dulu.
 */
export function bypassGuestRedirect(url: {
	pathname: string;
	searchParams: { has(name: string): boolean };
}): boolean {
	if (url.pathname === "/login" && url.searchParams.has("ticket")) return true;
	if (url.pathname === "/activate" && url.searchParams.has("token"))
		return true;
	return false;
}
