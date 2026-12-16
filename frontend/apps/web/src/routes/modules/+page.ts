import { redirect } from "@sveltejs/kit";

// Tidak ada halaman indeks modul; katalog modul ada di `/apps`.
export function load() {
	redirect(308, "/apps");
}
