// Talks to the server for an import: loads the reference lists, checks, and stores the rows.

import { EdutrenApiError } from "@edutren/api-client";
import { num } from "../../shared/core/format";
import { moduleByCode, viewForTable } from "../../shared/modules/index";
import { readEndpointForTable, referenceEndpointForTable } from "../adapter";
import { tableModule } from "../capabilities";
import { type ReferenceList, referenceOptions } from "./references";
import { type ImportPlan, type ImportRow, labelOf } from "./sheet";

/** The parts of the session this module needs; replaced in tests. */
export interface ImportSession {
	enabledModules: readonly string[];
	client: {
		apiList<T>(path: string, query?: string): Promise<T>;
		apiWrite<T>(
			path: string,
			init?: RequestInit,
		): Promise<{ status: number; data: T }>;
	};
}

/** Rows per request on batch endpoints (one transaction each). */
export const BATCH_SIZE = 500;
/** Simultaneous requests for tables stored row by row. */
const PARALLEL = 4;
const PAGE = 100;
/** Longer lists are cut; the template says so. */
const MAX_REFERENCES = 10_000;

interface ListBody {
	data?: Record<string, unknown>[] | { items?: Record<string, unknown>[] };
	meta?: { next_cursor?: string | null };
}

function messageOf(error: unknown): string {
	return error instanceof Error && error.message
		? error.message
		: "Permintaan gagal.";
}

async function loadReference(
	session: ImportSession,
	table: string,
	label: string,
): Promise<ReferenceList> {
	const list: ReferenceList = {
		table,
		title: viewForTable(table)?.view.label ?? label,
		options: [],
	};
	const owner = tableModule(table);
	if (owner && !session.enabledModules.includes(owner)) {
		list.problem = `Modul ${moduleByCode(owner)?.label ?? owner} belum aktif.`;
		return list;
	}
	const base = referenceEndpointForTable(table) ?? readEndpointForTable(table);
	if (!base) {
		list.problem = "Daftar ini belum tersedia.";
		return list;
	}
	const rows = new Map<string, Record<string, unknown>>();
	let cursor: string | null = null;
	try {
		do {
			const query = new URLSearchParams({ limit: String(PAGE) });
			if (cursor) query.set("cursor", cursor);
			const body: ListBody = await session.client.apiList<ListBody>(
				base,
				query.toString(),
			);
			const page = Array.isArray(body.data)
				? body.data
				: (body.data?.items ?? []);
			const before = rows.size;
			for (const row of page) {
				if (row.archived_at == null) rows.set(String(row.id), row);
			}
			cursor = body.meta?.next_cursor ?? null;
			// A list that ignores the cursor would repeat its first page forever.
			if (
				page.length &&
				rows.size === before &&
				page.every((row) => row.archived_at == null)
			)
				break;
		} while (cursor && rows.size < MAX_REFERENCES);
	} catch (error) {
		list.problem = messageOf(error);
		return list;
	}
	if (cursor && rows.size >= MAX_REFERENCES) {
		list.problem = `Hanya ${num(MAX_REFERENCES)} data pertama yang dimuat.`;
	}
	list.options = referenceOptions([...rows.values()]);
	return list;
}

export function loadReferences(
	session: ImportSession,
	plan: ImportPlan,
): Promise<ReferenceList[]> {
	const tables = new Map<string, string>();
	for (const { kind, ref, label } of plan.columns) {
		if (kind === "reference" && ref && !tables.has(ref)) tables.set(ref, label);
	}
	return Promise.all(
		[...tables].map(([table, label]) => loadReference(session, table, label)),
	);
}

interface BatchReport {
	inserted_rows: number;
	issues: { line: number; field: string; message: string }[];
}

async function sendBatch(
	session: ImportSession,
	plan: ImportPlan,
	rows: ImportRow[],
	dryRun: boolean,
): Promise<BatchReport> {
	const { data } = await session.client.apiWrite<BatchReport>(
		`${plan.spec.batch}?dry_run=${dryRun}`,
		{
			method: "POST",
			headers: {
				"idempotency-key": dryRun
					? crypto.randomUUID()
					: `${rows[0].key}:${rows.length}`,
			},
			body: JSON.stringify({ rows: rows.map((row) => row.body) }),
		},
	);
	for (const issue of data.issues) {
		rows[issue.line - 1]?.issues.push({
			column: labelOf(plan, issue.field),
			message: issue.message,
		});
	}
	return data;
}

const chunks = (rows: ImportRow[]): ImportRow[][] =>
	Array.from({ length: Math.ceil(rows.length / BATCH_SIZE) }, (_, i) =>
		rows.slice(i * BATCH_SIZE, (i + 1) * BATCH_SIZE),
	);

/** Let the server check the rows without storing them; problems are added to the rows. */
export async function checkOnServer(
	session: ImportSession,
	plan: ImportPlan,
	rows: ImportRow[],
	onProgress: (done: number) => void = () => {},
): Promise<void> {
	if (!plan.spec.batch) return;
	let done = 0;
	for (const batch of chunks(rows.filter((row) => !row.issues.length))) {
		await sendBatch(session, plan, batch, true);
		done += batch.length;
		onProgress(done);
	}
}

export interface ImportOutcome {
	stored: ImportRow[];
	/** Held by an approval policy; stored once someone approves. */
	pending: ImportRow[];
	failed: ImportRow[];
	/** Not sent because the upload stopped early. */
	unsent: ImportRow[];
	/** Why it stopped: connection lost, session expired, module inactive. */
	stopped?: string;
}

/** A rejection that concerns this row only; anything else stops the upload. */
function isRowRejection(error: unknown): error is EdutrenApiError {
	return (
		error instanceof EdutrenApiError &&
		([400, 404, 409, 422].includes(error.status) || isStorageError(error))
	);
}

/** The database refused the row, e.g. a text longer than its column. */
function isStorageError(error: unknown): boolean {
	return (
		error instanceof EdutrenApiError && error.body.code === "DATABASE_ERROR"
	);
}

/** This many storage errors mean the server is in trouble, not the rows. */
const MAX_STORAGE_ERRORS = 10;

/** Store the rows that have no problem. Rejected rows get the reason in their `issues`. */
export async function storeRows(
	session: ImportSession,
	plan: ImportPlan,
	rows: ImportRow[],
	onProgress: (done: number) => void = () => {},
): Promise<ImportOutcome> {
	const queue = rows.filter((row) => !row.issues.length);
	const outcome: ImportOutcome = {
		stored: [],
		pending: [],
		failed: [],
		unsent: [],
	};
	let done = 0;
	const progress = (count: number) => {
		done += count;
		onProgress(done);
	};
	if (plan.spec.batch) {
		const batches = chunks(queue);
		for (const [index, batch] of batches.entries()) {
			let sending = batch;
			try {
				await sendBatch(session, plan, sending, false);
				if (sending.some((row) => row.issues.length)) {
					// Someone registered the same person since the check: leave that row out.
					sending = batch.filter((row) => !row.issues.length);
					if (sending.length) await sendBatch(session, plan, sending, false);
				}
			} catch (error) {
				outcome.stopped = messageOf(error);
				outcome.failed.push(...batch.filter((row) => row.issues.length));
				outcome.unsent.push(
					...batch.filter((row) => !row.issues.length),
					...batches.slice(index + 1).flat(),
				);
				return outcome;
			}
			const rejected = sending.some((row) => row.issues.length);
			for (const row of batch) {
				if (row.issues.length) outcome.failed.push(row);
				else if (rejected) outcome.unsent.push(row);
				else outcome.stored.push(row);
			}
			progress(batch.length);
		}
		return outcome;
	}
	let next = 0;
	let storageErrors = 0;
	const worker = async () => {
		while (next < queue.length && !outcome.stopped) {
			const row = queue[next++];
			try {
				const { status } = await session.client.apiWrite(row.path, {
					method: "POST",
					headers: { "idempotency-key": row.key },
					body: JSON.stringify(row.body),
				});
				(status === 202 ? outcome.pending : outcome.stored).push(row);
			} catch (error) {
				if (isRowRejection(error)) {
					const details = error.body.field_errors ?? [];
					row.issues.push(
						...(details.length
							? details.map((detail) => {
									const label = labelOf(plan, detail.field);
									// Some endpoints put the refused value in `issue`; the message explains it.
									const echo = detail.issue === String(row.body[detail.field]);
									return {
										column: label,
										message: echo
											? messageOf(error).replace(detail.field, label)
											: detail.issue,
									};
								})
							: [
									{
										column: "",
										message: isStorageError(error)
											? "Ditolak server. Periksa isian yang terlalu panjang atau data yang sudah ada."
											: messageOf(error),
									},
								]),
					);
					outcome.failed.push(row);
					if (isStorageError(error) && ++storageErrors >= MAX_STORAGE_ERRORS) {
						outcome.stopped ??= messageOf(error);
					}
				} else {
					outcome.stopped ??= messageOf(error);
					outcome.unsent.push(row);
				}
			}
			progress(1);
		}
	};
	await Promise.all(Array.from({ length: PARALLEL }, worker));
	outcome.unsent.push(...queue.slice(next));
	return outcome;
}
