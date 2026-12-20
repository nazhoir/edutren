import { redirect } from "@sveltejs/kit";
import { session } from "#lib";

// K-53 P2-3: `/operations` dulu menduplikasi aksi modul (buka periode gaji, balik jurnal,
// kirim job feeder). Aksi itu kini hidup di modulnya masing-masing: buka periode gaji di
// Penggajian, pembalikan jurnal di Akuntansi (`actions.ts`), pengiriman job di Feeder
// PDDIKTI. Alamat lama dialihkan ke modul operasional pertama yang aktif.
const OPERATIONAL_MODULES = [
	"payroll",
	"accounting",
	"pddikti_connector",
] as const;

export function load() {
	const target =
		OPERATIONAL_MODULES.find((code) => session.enabledModules.includes(code)) ??
		"payroll";
	redirect(307, `/modules/${target}`);
}
