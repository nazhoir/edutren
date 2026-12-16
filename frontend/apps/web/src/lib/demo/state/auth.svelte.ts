// Sesi demo: login wajib untuk area staf (admin/guru) dan portal (siswa/wali), seperti aplikasi
// nyata. Akun contoh, kata sandi, dan kondisi akun (belum aktif/terkunci) ada di satu tempat.
// Halaman publik, galeri kondisi, aktivasi, dan setup tetap dapat dibuka tanpa login.

export type DemoArea = "admin" | "guru" | "siswa" | "wali" | "publik";

/** Kata sandi semua akun contoh. Halaman masuk menampilkannya. */
export const DEMO_PASSWORD = "rahasia123";

export interface DemoContext {
	label: string;
	href: string;
	/** Peran admin yang dipilih setelah login (opsional). */
	role?: string;
	/** Lembaga aktif setelah login (opsional; "all" = seluruh yayasan). */
	unit?: string;
}

export interface DemoAccount {
	name: string;
	area: DemoArea;
	/** Akun yang tidak dapat masuk; halaman masuk menjelaskan sebabnya. */
	status?: "INVITED" | "LOCKED" | "PPDB";
	contexts?: DemoContext[];
}

export const DEMO_ACCOUNTS: Record<string, DemoAccount> = {
	"admin@alhikmah.sch.id": {
		name: "Siti Rahmawati, S.Pd.",
		area: "admin",
		contexts: [
			{ label: "Admin Lembaga — SMA Al-Hikmah", href: "/demo/admin", role: "INSTITUTION_ADMIN", unit: "unit-sma" },
			{ label: "Admin Yayasan — Yayasan Pendidikan Al-Hikmah", href: "/demo/admin", role: "FOUNDATION_ADMIN", unit: "all" },
			{ label: "Guru — SMP Al-Hikmah", href: "/demo/teacher", unit: "unit-smp" },
		],
	},
	"ahmad.fauzi@alhikmah.sch.id": { name: "Ahmad Fauzi", area: "guru" },
	"rizky@siswa.alhikmah.sch.id": { name: "Rizky Ramadhan", area: "siswa" },
	"hendra.wijaya@gmail.com": { name: "Hendra Wijaya", area: "wali" },
	"operator.baru@alhikmah.sch.id": { name: "Operator Baru", area: "admin", status: "INVITED" },
	"terkunci@alhikmah.sch.id": { name: "Akun Terkunci", area: "admin", status: "LOCKED" },
	"calon@gmail.com": { name: "Calon Peserta Didik", area: "publik", status: "PPDB" },
};

const STORAGE_KEY = "edutren-demo-auth-v1";
const HOME: Record<DemoArea, string> = {
	admin: "/demo/admin",
	guru: "/demo/teacher",
	siswa: "/demo/student",
	wali: "/demo/guardian",
	publik: "/demo/public",
};

/** Area yang menuntut login; publik, masuk, aktivasi, setup, dan galeri tetap terbuka. */
const PROTECTED: DemoArea[] = ["admin", "guru", "siswa", "wali"];

export function areaRoot(area: DemoArea): string {
	return HOME[area];
}

export function isProtectedDemoPath(path: string): boolean {
	return PROTECTED.some((area) => path === HOME[area] || path.startsWith(`${HOME[area]}/`));
}

/** Tujuan setelah login: halaman yang diminta bila boleh, selain itu beranda akun. */
export function landingFor(account: DemoAccount, requested: string | null): string {
	const home = HOME[account.area];
	if (!requested || !requested.startsWith("/demo/")) return home;
	if (account.area === "admin" && isProtectedDemoPath(requested)) return requested;
	if (requested === home || requested.startsWith(`${home}/`)) return requested;
	return home;
}

class DemoAuth {
	email = $state<string | null>(null);
	ready = $state(false);

	get account(): DemoAccount | null {
		return this.email ? (DEMO_ACCOUNTS[this.email] ?? null) : null;
	}

	get signedIn(): boolean {
		return this.account !== null && this.account.status === undefined;
	}

	restore(): void {
		if (typeof window === "undefined") return;
		try {
			const email = window.localStorage.getItem(STORAGE_KEY);
			if (email && DEMO_ACCOUNTS[email] && !DEMO_ACCOUNTS[email].status) {
				this.email = email;
			}
		} catch {
			// localStorage tidak tersedia (mode privat); sesi hanya berlaku di halaman ini.
		} finally {
			this.ready = true;
		}
	}

	/** Masuk dengan kata sandi contoh; false bila akun tidak dikenal/terkunci/sandi salah. */
	signIn(email: string, password: string): boolean {
		const normalized = email.trim().toLowerCase();
		const account = DEMO_ACCOUNTS[normalized];
		if (!account || account.status || password !== DEMO_PASSWORD) return false;
		this.email = normalized;
		try {
			window.localStorage.setItem(STORAGE_KEY, normalized);
		} catch {
			// abaikan
		}
		return true;
	}

	/** Kedaluwarsakan sesi (mis. tautan "sesi habis") tanpa mengubah data demo. */
	expire(): void {
		this.email = null;
		try {
			window.localStorage.removeItem(STORAGE_KEY);
		} catch {
			// abaikan
		}
	}

	signOut(): void {
		this.expire();
	}
}

export const demoAuth = new DemoAuth();
