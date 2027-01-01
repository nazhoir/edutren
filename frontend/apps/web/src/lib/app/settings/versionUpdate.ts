// Updating Edutren from the Server page (`GET|POST /system/update`, K-124). Pure, so the wording
// and the steps can be tested without rendering.

export type UpdateMethod = "SYSTEMD" | "WEBHOOK" | "MANUAL";

export interface UpdateRun {
	id: string;
	method: string;
	from_version: string;
	target_version: string;
	status: "RUNNING" | "SUCCEEDED" | "FAILED";
	message: string | null;
	requested_by_name: string | null;
	requested_at: string;
	finished_at: string | null;
}

export interface UpdateInfo {
	method: UpdateMethod;
	blocked_reason: string | null;
	command: string | null;
	step: string | null;
	log: string | null;
	runs: UpdateRun[];
}

export interface UpdateStep {
	code: string;
	label: string;
	state: "done" | "current" | "waiting";
}

const STEPS = [
	{ code: "CHECK", label: "Memeriksa kesiapan server" },
	{ code: "DOWNLOAD", label: "Mengunduh dan memeriksa paket" },
	{ code: "BACKUP", label: "Mencadangkan database dan web" },
	{ code: "INSTALL", label: "Memasang dan memulai ulang layanan" },
];

/** Progress of `update.sh`. Before its first step the request is still being picked up. */
export function updateSteps(step: string | null): UpdateStep[] {
	const at = STEPS.findIndex((item) => item.code === step);
	return STEPS.map((item, index) => ({
		...item,
		state: index < at ? "done" : index === at ? "current" : "waiting",
	}));
}

/** `v0.2.0` and `0.2.0` are the same release; people see it without the `v`. */
export function versionText(version: string | null | undefined): string {
	return (version ?? "").replace(/^v(?=\d)/, "");
}

export function runningUpdate(info: UpdateInfo | null): UpdateRun | null {
	const newest = info?.runs[0];
	return newest?.status === "RUNNING" ? newest : null;
}

/** What happens after the button is pressed, said before it is pressed. */
export function updateNotes(method: UpdateMethod): string[] {
	const pause =
		"Edutren tidak bisa dibuka beberapa saat ketika layanan dimulai ulang. Jangan memperbarui saat ujian berlangsung atau kasir sedang melayani.";
	if (method === "WEBHOOK") {
		return [
			"Panel server mengunduh versi baru, lalu memulai ulang Edutren.",
			"Panel tidak mencadangkan database dan tidak kembali ke versi lama bila gagal.",
			pause,
		];
	}
	return [
		"Database dan web dicadangkan lebih dulu ke server ini.",
		"Paket diunduh dari rilis resmi dan diperiksa sebelum dipasang.",
		pause,
		"Bila versi baru tidak berjalan, server kembali ke versi sekarang.",
	];
}
