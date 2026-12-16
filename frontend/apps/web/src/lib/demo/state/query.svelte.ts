// Pengambil data demo dengan semua kondisi: memuat, kosong, galat, tanpa izin, luring,
// modul nonaktif, lambat. Kondisi dipaksa lewat parameter URL `?kondisi=`.
import { page } from "$app/state";
import type { Scenario, Tone } from "../core/types";
import { demo } from "./demo.svelte";

export class ApiError extends Error {
	status: number;
	code: string;
	ruleRef?: string;
	fieldErrors?: Record<string, string>;

	constructor(status: number, code: string, message: string, extra: { ruleRef?: string; fieldErrors?: Record<string, string> } = {}) {
		super(message);
		this.status = status;
		this.code = code;
		this.ruleRef = extra.ruleRef;
		this.fieldErrors = extra.fieldErrors;
	}
}

export const SCENARIOS: { value: Scenario; label: string; description: string }[] = [
	{ value: "normal", label: "Normal", description: "Data contoh lengkap." },
	{ value: "memuat", label: "Memuat", description: "Kerangka (skeleton) saat data belum tiba." },
	{ value: "kosong", label: "Kosong", description: "Belum ada data / hasil pencarian kosong." },
	{ value: "galat", label: "Galat server", description: "Respons 500; tombol Coba lagi." },
	{ value: "terlarang", label: "Tanpa izin", description: "Respons 403 untuk peran saat ini." },
	{ value: "offline", label: "Luring", description: "Koneksi terputus." },
	{ value: "nonaktif", label: "Modul nonaktif", description: "Modul belum dipasang di ruang kerja." },
	{ value: "lambat", label: "Jaringan lambat", description: "Respons 2,5 detik." },
];

export function scenarioOf(): Scenario {
	try {
		const value = page.url.searchParams.get("kondisi");
		return SCENARIOS.some((s) => s.value === value) ? (value as Scenario) : "normal";
	} catch {
		return "normal";
	}
}

export function toApiError(error: unknown): ApiError {
	if (error instanceof ApiError) return error;
	if (error instanceof Error) {
		const [code, message] = error.message.includes("|") ? (error.message.split("|", 2) as [string, string]) : ["UNEXPECTED", error.message];
		return new ApiError(422, code, message);
	}
	return new ApiError(500, "UNEXPECTED", String(error));
}

export function scenarioError(scenario: Scenario): ApiError | null {
	switch (scenario) {
		case "galat":
			return new ApiError(500, "INTERNAL_ERROR", "Server sedang mengalami gangguan. Data Anda aman; coba lagi beberapa saat lagi.");
		case "terlarang":
			return new ApiError(403, "PERMISSION_DENIED", "Peran Anda tidak memiliki izin untuk data ini. Hubungi admin lembaga bila Anda memerlukan akses.");
		case "offline":
			return new ApiError(0, "NETWORK_OFFLINE", "Perangkat tidak terhubung ke internet. Periksa jaringan lalu coba lagi.");
		case "nonaktif":
			return new ApiError(403, "MODULE_NOT_ACTIVE", "Modul ini belum dipasang di ruang kerja. Admin dapat memasangnya dari Katalog modul.");
		default:
			return null;
	}
}

function emptied<T>(value: T): T {
	if (Array.isArray(value)) return [] as T;
	if (value && typeof value === "object" && "items" in (value as Record<string, unknown>)) return { ...(value as object), items: [], total: 0 } as T;
	return null as T;
}

function defaultEmpty(value: unknown): boolean {
	if (value === null || value === undefined) return true;
	if (Array.isArray(value)) return value.length === 0;
	if (typeof value === "object" && "items" in (value as Record<string, unknown>)) return ((value as { items: unknown[] }).items ?? []).length === 0;
	return false;
}

export type QueryStatus = "loading" | "success" | "empty" | "error";

export interface Query<T> {
	readonly status: QueryStatus;
	readonly data: T | undefined;
	readonly error: ApiError | null;
	readonly refreshing: boolean;
	refetch(): void;
}

/**
 * Ambil data secara sinkron saat SSR/hidrasi (agar HTML server = klien), lalu dengan
 * latensi simulasi setelah aplikasi siap (pindah halaman, ganti filter, muat ulang).
 */
export function createQuery<T>(fetcher: () => T | Promise<T>, options: { isEmpty?: (value: T) => boolean } = {}): Query<T> {
	const state = $state<{ status: QueryStatus; data: T | undefined; error: ApiError | null; refreshing: boolean }>({
		status: "loading",
		data: undefined,
		error: null,
		refreshing: false,
	});
	let nonce = $state(0);
	let timer: ReturnType<typeof setTimeout> | undefined;
	const isEmpty = options.isEmpty ?? defaultEmpty;

	function settle(scenario: Scenario, compute: () => T | Promise<T>): void {
		if (scenario === "memuat") {
			state.status = "loading";
			state.refreshing = false;
			return;
		}
		const failure = scenarioError(scenario);
		if (failure) {
			state.error = failure;
			state.status = "error";
			state.refreshing = false;
			return;
		}
		const apply = (raw: T): void => {
			const value = scenario === "kosong" ? emptied(raw) : raw;
			state.data = value;
			state.error = null;
			state.status = isEmpty(value) ? "empty" : "success";
			state.refreshing = false;
		};
		const fail = (error: unknown): void => {
			state.error = toApiError(error);
			state.status = "error";
			state.refreshing = false;
		};
		try {
			const value = compute();
			// Siap untuk API nyata: fetcher boleh mengembalikan Promise (fetch ke /api/v1/...).
			if (value instanceof Promise) {
				state.status = state.data === undefined ? "loading" : state.status;
				(value as Promise<T>).then(apply, fail);
				return;
			}
			apply(value);
		} catch (error) {
			fail(error);
		}
	}

	function schedule(scenario: Scenario, compute: () => T | Promise<T>, keepData: boolean): void {
		if (timer) clearTimeout(timer);
		const delay = scenario === "lambat" ? 2500 : keepData ? Math.round(demo.latency / 2) : demo.latency;
		if (keepData && state.data !== undefined && state.status !== "error") state.refreshing = true;
		else state.status = "loading";
		timer = setTimeout(() => settle(scenario, compute), delay);
	}

	const initialScenario = scenarioOf();
	if (demo.ready && initialScenario !== "memuat") schedule(initialScenario, fetcher, false);
	else settle(initialScenario, fetcher);

	let first = true;
	$effect(() => {
		const scenario = scenarioOf();
		void nonce;
		let value: T | Promise<T> | undefined;
		let thrown: unknown;
		try {
			value = fetcher();
		} catch (error) {
			thrown = error;
		}
		if (first) {
			first = false;
			return;
		}
		const compute = (): T | Promise<T> => {
			if (thrown) throw thrown;
			return value as T | Promise<T>;
		};
		schedule(scenario, compute, true);
		return () => {
			if (timer) clearTimeout(timer);
		};
	});

	return {
		get status() {
			return state.status;
		},
		get data() {
			return state.data;
		},
		get error() {
			return state.error;
		},
		get refreshing() {
			return state.refreshing;
		},
		refetch() {
			state.status = "loading";
			state.data = undefined;
			nonce++;
		},
	};
}

export type Result<T> = { ok: true; value: T } | { ok: false; error: ApiError };

/** Jalankan aksi tulis dengan latensi + kondisi demo; tampilkan toast sukses/gagal. */
export async function perform<T>(
	fn: () => T,
	opts: { success?: string | ((value: T) => string); successTone?: Tone; silentError?: boolean } = {},
): Promise<Result<T>> {
	const scenario = scenarioOf();
	await new Promise((resolve) => setTimeout(resolve, scenario === "lambat" ? 2500 : demo.latency));
	const failure = scenarioError(scenario);
	if (failure) {
		if (!opts.silentError) demo.toast("Aksi gagal", "danger", failure.message);
		return { ok: false, error: failure };
	}
	try {
		const value = fn();
		const message = typeof opts.success === "function" ? opts.success(value) : opts.success;
		if (message) demo.toast(message, opts.successTone ?? "success");
		return { ok: true, value };
	} catch (error) {
		const apiError = toApiError(error);
		if (!opts.silentError) demo.toast(apiError.fieldErrors ? "Periksa kembali isian form" : "Aksi gagal", "danger", apiError.fieldErrors ? undefined : `${apiError.message} (${apiError.code})`);
		return { ok: false, error: apiError };
	}
}
