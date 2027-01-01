<script lang="ts">
// K-66 Stage 4: the tabbed employee detail page (biodata, assignments, SKs, history).
//
// All data is fetched from the staffing module API; classification is shown as
// five separate attributes, SKs are never changed after issuance (replace/revoke),
// and write actions only show for HR_WRITE holders.
import { onMount } from "svelte";
import { session } from "#lib";
import { page } from "$app/state";
import ActAsButton from "../../../lib/app/people/ActAsButton.svelte";
import ProfilePhoto from "../../../lib/app/people/ProfilePhoto.svelte";
import FunctionalRoleSelect from "../../../lib/app/data/FunctionalRoleSelect.svelte";
import EducationPanel from "../../../lib/modules/hr/panels/EducationPanel.svelte";
import {
	categoryOfGtk,
	FUNCTIONAL_POSITION_HINT,
} from "../../../lib/shared/core/functionalRoles";
import { dateId, dateTimeId, isoDate } from "../../../lib/shared/core/format";
import {
	controlClass,
	fieldLabelClass,
	fieldLabelTextClass,
} from "../../../lib/shared/ui/form/control";
import {
	auditActionLabel,
	enumLabel,
} from "../../../lib/shared/core/labels";
import {
	Banner,
	Button,
		Dialog,
	Icon,
	PageHeader,
	StatusBadge,
	Tabs,
} from "../../../lib/shared/ui/index";

type Employee = {
	id: string;
	person_id: string | null;
	scope_type: string;
	scope_id: string;
	nik: string;
	full_name: string;
	birth_place: string | null;
	birth_date: string;
	gender: string | null;
	marital_status: string | null;
	spouse_name: string | null;
	education: string | null;
	position: string | null;
	gtk_type: string | null;
	employment_type: string | null;
	member_number: string | null;
	nip: string | null;
	nuptk: string | null;
	nidn: string | null;
	nidk: string | null;
	nup: string | null;
	employee_class: string | null;
	workforce_category: string | null;
	employment_status: string | null;
	functional_role: string | null;
	started_on: string | null;
	appointed_on: string | null;
	satminkal_type: string | null;
	satminkal_id: string | null;
	satminkal_name: string | null;
	functional_position: string | null;
	phone: string | null;
	email: string | null;
	status: string;
	data_verification_status: string;
};

type Assignment = {
	id: string;
	position_id: string;
	position_name: string;
	sk_id: string | null;
	sk_number: string | null;
	assignment_kind: string | null;
	unit_type: string | null;
	unit_id: string | null;
	unit_label: string | null;
	workforce_category: string | null;
	employment_status: string | null;
	starts_on: string;
	ends_on: string | null;
	tmt: string | null;
	decided_on: string | null;
	status: string;
	notes: string | null;
};

type SkDocument = {
	id: string;
	purpose: string;
	decree_kind: string;
	issuer_type: string;
	issuer_name: string | null;
	number: string | null;
	issued_on: string | null;
	effective_on: string | null;
	ends_on: string | null;
	title: string;
	notes: string | null;
	has_file: boolean;
	status: string;
	supersedes_id: string | null;
	revoked_at: string | null;
	revocation_reason: string | null;
};

type StatusHistory = {
	id: string;
	status: string;
	effective_on: string;
	ends_on: string | null;
	reason: string | null;
	sk_id: string | null;
	created_at: string;
};

type AuditEntry = {
	id: string;
	action: string;
	created_at: string;
};

type History = {
	status_history: StatusHistory[];
	sk_documents: SkDocument[];
	assignments: Assignment[];
	audit: AuditEntry[];
};

type Position = { id: string; name: string; status: string };
type OrgUnit = {
	id: string;
	name: string;
	code: string;
	kind: string;
	institution_id: string | null;
};

const id = $derived(page.params.id ?? "");
/** The Foundation reads the employees of its institutions; each institution changes its own. */
const ownRow = $derived.by(() => {
	const active = session.activeContext;
	if (!employee || !active) return true;
	return (
		employee.scope_id ===
		(active.scope_type === "INSTITUTION"
			? active.institution_id
			: active.foundation_id)
	);
});
const canWrite = $derived(
	ownRow &&
		session.featureAccess("employees", undefined, "edit") !== false &&
		(session.isSuperadmin || session.permissions.includes("HR_WRITE")),
);

let tab = $state("biodata");
let loading = $state(true);
let busy = $state(false);
let error = $state<string | null>(null);
let notice = $state<string | null>(null);

let employee = $state<Employee | null>(null);
let assignments = $state<Assignment[]>([]);
let skDocuments = $state<SkDocument[]>([]);
let history = $state<History | null>(null);
let positions = $state<Position[]>([]);
let orgUnits = $state<OrgUnit[]>([]);
/** Institutions to choose the Satminkal from; an institution workspace only has itself. */
let institutions = $state<{ id: string; label: string }[]>([]);
const ownInstitution = $derived(
	session.activeContext?.scope_type === "INSTITUTION"
		? session.activeContext
		: null,
);

const EMPLOYEE_CLASSES = [
	{ value: "YAYASAN", label: "Yayasan" },
	{ value: "SATUAN_PENDIDIKAN", label: "Satuan pendidikan" },
	{ value: "PERGURUAN_TINGGI", label: "Perguruan tinggi" },
	{ value: "LAINNYA", label: "Lainnya" },
];
const EMPLOYMENT_STATUSES = [
	"GTY",
	"PTY",
	"GTT",
	"PTT",
	"DPK",
	"DIPERKERJAKAN",
	"PNS",
	"PPPK",
	"HONORER",
	"KONTRAK",
	"MAGANG",
	"LAINNYA",
];
const LIFECYCLE_STATUSES = [
	"PENDING_SK",
	"ACTIVE",
	"INACTIVE",
	"LEAVE",
	"SUSPENDED",
	"RETIRED",
	"TERMINATED",
	"DECEASED",
];
const ASSIGNMENT_KINDS = ["UTAMA", "TAMBAHAN", "RANGKAP", "SEMENTARA"];
const UNIT_TYPES = ["FOUNDATION", "INSTITUTION", "UNIT"];
const SK_PURPOSES = [
	{ value: "APPOINTMENT", label: "Pengangkatan" },
	{ value: "ASSIGNMENT", label: "Penugasan" },
	{ value: "TRANSFER", label: "Mutasi" },
	{ value: "PROMOTION", label: "Promosi" },
	{ value: "TERMINATION", label: "Pemberhentian" },
	{ value: "OTHER", label: "Lainnya" },
];
const DECREE_KINDS = [
	{ value: "SK_YAYASAN", label: "SK Yayasan" },
	{ value: "SK_LEMBAGA", label: "SK Lembaga" },
	{ value: "SK_PNS", label: "SK PNS" },
	{ value: "SK_KEMENAG", label: "SK Kemenag" },
	{ value: "SK_DINAS", label: "SK Dinas" },
	{ value: "SK_PT", label: "SK Perguruan Tinggi" },
	{ value: "LAINNYA", label: "Lainnya" },
];
function skPurposeLabel(code: string): string {
	return SK_PURPOSES.find((item) => item.value === code)?.label ?? code;
}
function decreeKindLabel(code: string): string {
	return DECREE_KINDS.find((item) => item.value === code)?.label ?? code;
}
function missingForIssue(row: SkDocument): string[] {
	const missing: string[] = [];
	if (!row.number?.trim()) missing.push("Nomor SK");
	if (!row.issued_on) missing.push("Tanggal penetapan");
	if (row.issuer_type === "EXTERNAL" && !row.issuer_name?.trim()) {
		missing.push("Nama instansi penerbit");
	}
	return missing;
}
const ISSUER_TYPES = [
	{ value: "FOUNDATION", label: "Yayasan" },
	{ value: "INSTITUTION", label: "Lembaga" },
	{ value: "EXTERNAL", label: "Instansi eksternal" },
];
const VERIFICATION_LABEL: Record<string, string> = {
	UNVERIFIED: "Belum diverifikasi",
	NEEDS_REVIEW: "Perlu ditinjau",
	VERIFIED: "Terverifikasi",
};

function messageOf(err: unknown): string {
	return err instanceof Error ? err.message : "Permintaan gagal.";
}

async function apiData<T>(path: string): Promise<T> {
	// `api()` already unwraps the `{ data }` envelope; do not wrap it again.
	return session.client.api<T>(`/api/v1${path}`);
}

async function apiSend<T>(
	path: string,
	method: string,
	payload?: unknown,
): Promise<T> {
	const res = await session.client.apiWrite<T>(`/api/v1${path}`, {
		method,
		body: payload === undefined ? undefined : JSON.stringify(payload),
	});
	return res.data;
}

async function load() {
	loading = true;
	error = null;
	try {
		const [profile, assignmentRows, skRows, historyRow] = await Promise.all([
			apiData<Employee>(`/employees/${encodeURIComponent(id)}`),
			apiData<Assignment[]>(`/employees/${encodeURIComponent(id)}/assignments`),
			apiData<SkDocument[]>(`/employees/${encodeURIComponent(id)}/sk`),
			apiData<History>(`/employees/${encodeURIComponent(id)}/history`),
		]);
		employee = profile;
		assignments = assignmentRows;
		skDocuments = skRows;
		history = historyRow;
		resetForms(profile);
	} catch (err) {
		error = messageOf(err);
	} finally {
		loading = false;
	}
}

/** The last education follows the history; unsaved fields on the profile form stay. */
async function refreshEducation() {
	try {
		const fresh = await apiData<Employee>(`/employees/${encodeURIComponent(id)}`);
		if (employee) employee = { ...employee, education: fresh.education };
	} catch {
		// The profile is read again with the next save.
	}
}

async function loadReferences() {
	try {
		const [positionRows, unitRows] = await Promise.all([
			apiData<Position[]>("/employees/positions"),
			apiData<OrgUnit[]>("/org-units"),
		]);
		positions = positionRows;
		orgUnits = unitRows;
		if (!ownInstitution)
			institutions = await apiData<typeof institutions>(
				"/refs/institutions?limit=100",
			);
	} catch {
		// Optional reference; the form can still be filled in manually.
	}
}

onMount(() => {
	void load();
	void loadReferences();
});

// ---------------------------------------------------------------- Biodata --
type ProfileForm = {
	full_name: string;
	birth_place: string;
	birth_date: string;
	gender: string;
	marital_status: string;
	spouse_name: string;
	position: string;
	gtk_type: string;
	employment_type: string;
	member_number: string;
	nip: string;
	nuptk: string;
	nidn: string;
	nidk: string;
	nup: string;
	employee_class: string;
	employment_status: string;
	functional_role: string;
	functional_position: string;
	started_on: string;
	appointed_on: string;
	satminkal_type: string;
	satminkal_id: string;
	satminkal_name: string;
	phone: string;
	email: string;
	data_verification_status: string;
};

let profileForm = $state<ProfileForm>(blankProfile());

function blankProfile(): ProfileForm {
	return {
		full_name: "",
		birth_place: "",
		birth_date: "",
		gender: "",
		marital_status: "",
		spouse_name: "",
		position: "",
		gtk_type: "",
		employment_type: "",
		member_number: "",
		nip: "",
		nuptk: "",
		nidn: "",
		nidk: "",
		nup: "",
		employee_class: "",
		employment_status: "",
		functional_role: "",
		functional_position: "",
		started_on: "",
		appointed_on: "",
		satminkal_type: "",
		satminkal_id: "",
		satminkal_name: "",
		phone: "",
		email: "",
		data_verification_status: "UNVERIFIED",
	};
}

function resetForms(row: Employee | null) {
	if (!row) return;
	profileForm = {
		full_name: row.full_name ?? "",
		birth_place: row.birth_place ?? "",
		birth_date: row.birth_date ?? "",
		gender: row.gender ?? "",
		marital_status: row.marital_status ?? "",
		spouse_name: row.spouse_name ?? "",
		position: row.position ?? "",
		gtk_type: row.gtk_type ?? "",
		employment_type: row.employment_type ?? "",
		member_number: row.member_number ?? "",
		nip: row.nip ?? "",
		nuptk: row.nuptk ?? "",
		nidn: row.nidn ?? "",
		nidk: row.nidk ?? "",
		nup: row.nup ?? "",
		employee_class: row.employee_class ?? "",
		employment_status: row.employment_status ?? "",
		functional_role: row.functional_role ?? "",
		functional_position: row.functional_position ?? "",
		started_on: row.started_on ?? "",
		appointed_on: row.appointed_on ?? "",
		// Older rows may name a Foundation, which is not a Satminkal.
		satminkal_type:
			row.satminkal_type === "FOUNDATION" ? "" : (row.satminkal_type ?? ""),
		satminkal_id: row.satminkal_id ?? "",
		satminkal_name: row.satminkal_name ?? "",
		phone: row.phone ?? "",
		email: row.email ?? "",
		data_verification_status: row.data_verification_status ?? "UNVERIFIED",
	};
}

async function saveProfile() {
	if (!employee || !canWrite) return;
	busy = true;
	error = null;
	notice = null;
	try {
		const payload: Record<string, unknown> = {};
		const current = profileForm;
		const original = employee;
		const pairs: Array<[keyof ProfileForm, keyof Employee]> = [
			["full_name", "full_name"],
			["birth_place", "birth_place"],
			["birth_date", "birth_date"],
			["gender", "gender"],
			["marital_status", "marital_status"],
			["spouse_name", "spouse_name"],
			["position", "position"],
			["gtk_type", "gtk_type"],
			["employment_type", "employment_type"],
			["member_number", "member_number"],
			["nip", "nip"],
			["nuptk", "nuptk"],
			["nidn", "nidn"],
			["nidk", "nidk"],
			["nup", "nup"],
			["employee_class", "employee_class"],
			["employment_status", "employment_status"],
			["functional_role", "functional_role"],
			["functional_position", "functional_position"],
			["started_on", "started_on"],
			["appointed_on", "appointed_on"],
			["phone", "phone"],
			["email", "email"],
		];
		for (const [formKey, rowKey] of pairs) {
			const next = current[formKey];
			const prev = (original[rowKey] as string | null | undefined) ?? "";
			if (next !== prev) payload[formKey] = next === "" ? null : next;
		}
		if (current.satminkal_type === "EXTERNAL") {
			if (!current.satminkal_name.trim()) {
				error = "Nama instansi wajib diisi untuk Satminkal eksternal.";
				return;
			}
			if (
				original.satminkal_type !== "EXTERNAL" ||
				current.satminkal_name.trim() !== original.satminkal_name
			) {
				payload.satminkal_type = "EXTERNAL";
				payload.satminkal_name = current.satminkal_name.trim();
			}
		} else if (current.satminkal_type === "INSTITUTION") {
			// The server reads the name from the institution itself.
			if (
				original.satminkal_type !== "INSTITUTION" ||
				(current.satminkal_id && current.satminkal_id !== original.satminkal_id)
			) {
				payload.satminkal_type = "INSTITUTION";
				payload.satminkal_id =
					(ownInstitution?.institution_id ?? current.satminkal_id) || null;
			}
		}
		if (
			current.data_verification_status !== original.data_verification_status
		) {
			// Verification can only be raised by HR staff through a data edit; send it explicitly.
			payload.data_verification_status = current.data_verification_status;
		}
		if (Object.keys(payload).length === 0) {
			notice = "Tidak ada perubahan untuk disimpan.";
			return;
		}
		await apiSend<Employee>(
			`/employees/${encodeURIComponent(id)}`,
			"PATCH",
			payload,
		);
		notice = "Data pegawai diperbarui.";
		await load();
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

// ------------------------------------------------------------ Assignments --
let assignmentForm = $state({
	position_id: "",
	assignment_kind: "",
	unit_type: "",
	unit_id: "",
	unit_label: "",
	starts_on: isoDate(new Date()),
	ends_on: "",
	tmt: "",
	decided_on: "",
	status: "ACTIVE",
	notes: "",
});
function submitForm(formId: string) {
	(document.getElementById(formId) as HTMLFormElement | null)?.requestSubmit();
}

let assignmentFormOpen = $state(false);

function openAssignmentForm() {
	assignmentForm = {
		position_id: "",
		assignment_kind: "",
		unit_type: "",
		unit_id: "",
		unit_label: "",
		starts_on: isoDate(new Date()),
		ends_on: "",
		tmt: "",
		decided_on: "",
		status: "ACTIVE",
		notes: "",
	};
	error = null;
	assignmentFormOpen = true;
}

async function createAssignment() {
	if (!canWrite) return;
	busy = true;
	error = null;
	notice = null;
	try {
		const payload: Record<string, unknown> = {
			position_id: assignmentForm.position_id,
			starts_on: assignmentForm.starts_on,
			status: assignmentForm.status,
		};
		for (const key of [
			"assignment_kind",
			"unit_type",
			"unit_id",
			"unit_label",
			"ends_on",
			"tmt",
			"decided_on",
			"notes",
		] as const) {
			const value = assignmentForm[key];
			if (value) payload[key] = value;
		}
		await apiSend<Assignment>(
			`/employees/${encodeURIComponent(id)}/assignments`,
			"POST",
			payload,
		);
		assignmentFormOpen = false;
		notice = "Penugasan dicatat.";
		await load();
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

let endDate = $state("");

async function endAssignment(row: Assignment) {
	if (!canWrite) return;
	if (!endDate) {
		error = "Isi tanggal selesai sebelum mengakhiri penugasan.";
		return;
	}
	busy = true;
	error = null;
	notice = null;
	try {
		await apiSend<Assignment>(
			`/employees/${encodeURIComponent(id)}/assignments/${row.id}`,
			"PATCH",
			{ status: "ENDED", ends_on: endDate },
		);
		endDate = "";
		notice = "Penugasan diakhiri.";
		await load();
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

// -------------------------------------------------------------------- SK --
type SkForm = {
	id: string | null;
	purpose: string;
	decree_kind: string;
	issuer_type: string;
	issuer_name: string;
	number: string;
	issued_on: string;
	effective_on: string;
	ends_on: string;
	title: string;
	notes: string;
	file_key: string;
	file_name: string;
	mime_type: string;
	size_bytes: number;
	submit_for_approval: boolean;
};

function blankSk(): SkForm {
	return {
		id: null,
		purpose: "ASSIGNMENT",
		decree_kind: "SK_YAYASAN",
		issuer_type: "FOUNDATION",
		issuer_name: "",
		number: "",
		issued_on: "",
		effective_on: "",
		ends_on: "",
		title: "",
		notes: "",
		file_key: "",
		file_name: "",
		mime_type: "",
		size_bytes: 0,
		submit_for_approval: false,
	};
}

let skForm = $state<SkForm>(blankSk());
let skFormMode = $state<"create" | "edit" | "supersede">("create");
let skFormOpen = $state(false);
let revokeSkId = $state<string | null>(null);
let revokeReason = $state("");

function openSkForm(mode: "create" | "edit" | "supersede" = "create", base?: SkDocument) {
	skFormMode = mode;
	skForm = base
		? {
				id: base.id,
				purpose: base.purpose,
				decree_kind: base.decree_kind,
				issuer_type: base.issuer_type,
				issuer_name: base.issuer_name ?? "",
				number: mode === "edit" ? (base.number ?? "") : "",
				issued_on: mode === "edit" ? (base.issued_on ?? "") : "",
				effective_on: base.effective_on ?? "",
				ends_on: base.ends_on ?? "",
				title: base.title,
				notes: mode === "edit" ? (base.notes ?? "") : "",
				file_key: "",
				file_name: "",
				mime_type: "",
				size_bytes: 0,
				submit_for_approval: false,
			}
		: blankSk();
	error = null;
	skFormOpen = true;
}

async function onSkFile(event: Event) {
	const input = event.currentTarget as HTMLInputElement;
	const file = input.files?.[0];
	if (!file) {
		skForm.file_key = "";
		skForm.file_name = "";
		skForm.mime_type = "";
		skForm.size_bytes = 0;
		return;
	}
	if (file.size > 2 * 1024 * 1024) {
		error = "Berkas SK maksimum 2 MB.";
		input.value = "";
		return;
	}
	const dataUrl = await new Promise<string>((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(String(reader.result ?? ""));
		reader.onerror = () =>
			reject(reader.error ?? new Error("Berkas gagal dibaca."));
		reader.readAsDataURL(file);
	});
	skForm.file_key = dataUrl;
	skForm.file_name = file.name;
	skForm.mime_type = file.type || "application/octet-stream";
	skForm.size_bytes = file.size;
}

async function saveSk() {
	if (!canWrite) return;
	busy = true;
	error = null;
	notice = null;
	try {
		const payload: Record<string, unknown> = {
			purpose: skForm.purpose,
			decree_kind: skForm.decree_kind,
			issuer_type: skForm.issuer_type,
		};
		for (const key of [
			"issuer_name",
			"number",
			"issued_on",
			"effective_on",
			"ends_on",
			"title",
			"notes",
		] as const) {
			const value = skForm[key];
			if (value) payload[key] = value;
		}
		if (skForm.file_key) {
			payload.file_key = skForm.file_key;
			payload.file_name = skForm.file_name;
			payload.mime_type = skForm.mime_type;
			payload.size_bytes = skForm.size_bytes;
		}
		if (skForm.id && skFormMode === "edit") {
			for (const key of [
				"issuer_name",
				"number",
				"issued_on",
				"effective_on",
				"ends_on",
				"notes",
			] as const) {
				payload[key] = skForm[key] || null;
			}
			payload.title = skForm.title;
			await apiSend<SkDocument>(
				`/employees/${encodeURIComponent(id)}/sk/${skForm.id}`,
				"PATCH",
				payload,
			);
			notice = "Draf SK diperbarui. Jika nomor dan tanggal penetapan sudah lengkap, klik Terbitkan.";
		} else if (skForm.id && skFormMode === "supersede") {
			await apiSend<SkDocument>(
				`/employees/${encodeURIComponent(id)}/sk/${skForm.id}/supersede`,
				"POST",
				payload,
			);
			notice = "Draf SK pengganti dibuat; lengkapi nomor/tanggal lalu klik Terbitkan setelah diperiksa.";
		} else {
			payload.submit_for_approval = skForm.submit_for_approval;
			await apiSend<SkDocument | { pending: boolean }>(
				`/employees/${encodeURIComponent(id)}/sk`,
				"POST",
				payload,
			);
			notice = skForm.submit_for_approval
				? "SK diajukan dan menunggu persetujuan."
				: "Draf SK dicatat. Lengkapi nomor dan tanggal penetapan, lalu klik Terbitkan.";
		}
		skFormOpen = false;
		await load();
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

async function issueSk(row: SkDocument) {
	if (!canWrite) return;
	busy = true;
	error = null;
	notice = null;
	try {
		const result = await apiSend<SkDocument | { pending: boolean }>(
			`/employees/${encodeURIComponent(id)}/sk/${row.id}/issue`,
			"POST",
		);
		notice =
			result && typeof result === "object" && "pending" in result
				? "SK menunggu persetujuan."
				: "SK diterbitkan.";
		await load();
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

async function revokeSk() {
	if (!canWrite || !revokeSkId) return;
	busy = true;
	error = null;
	notice = null;
	try {
		await apiSend<SkDocument>(
			`/employees/${encodeURIComponent(id)}/sk/${revokeSkId}/revoke`,
			"POST",
			{ reason: revokeReason },
		);
		revokeSkId = null;
		revokeReason = "";
		notice = "SK dicabut.";
		await load();
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

async function downloadSk(row: SkDocument) {
	try {
		// F1.06: private files arrive as 10-minute download links;
		// `data_url` is only for old SKs whose content is still in the database.
		const file = await apiData<{
			file_name: string | null;
			data_url: string | null;
			download_url: string | null;
		}>(`/employees/${encodeURIComponent(id)}/sk/${row.id}/file`);
		const href = file.download_url ?? file.data_url;
		if (!href) return;
		const link = document.createElement("a");
		link.href = href;
		link.download = file.file_name ?? "sk";
		link.click();
	} catch (err) {
		error = messageOf(err);
	}
}

// -------------------------------------------------------- Status hidup ----
let statusForm = $state({
	status: "",
	effective_on: "",
	reason: "",
	sk_id: "",
});
let statusFormOpen = $state(false);

function openStatusForm() {
	statusForm = {
		status: employee?.status ?? "ACTIVE",
		effective_on: isoDate(new Date()),
		reason: "",
		sk_id: "",
	};
	error = null;
	statusFormOpen = true;
}

async function saveStatus() {
	if (!canWrite) return;
	busy = true;
	error = null;
	notice = null;
	try {
		const payload: Record<string, unknown> = {
			status: statusForm.status,
			effective_on: statusForm.effective_on,
		};
		if (statusForm.reason) payload.reason = statusForm.reason;
		if (statusForm.sk_id) payload.sk_id = statusForm.sk_id;
		await apiSend<Employee>(
			`/employees/${encodeURIComponent(id)}/status`,
			"POST",
			payload,
		);
		statusFormOpen = false;
		notice = "Status hidup pegawai diperbarui.";
		await load();
	} catch (err) {
		error = messageOf(err);
	} finally {
		busy = false;
	}
}

const fmtDate = dateId;
const fmtDateTime = dateTimeId;

const issuedAssignments = $derived(
	assignments.filter((row) => row.status === "ACTIVE"),
);
</script>

<PageHeader
	title={employee?.full_name ?? "Detail pegawai"}
	description={employee
		? `${employee.nik} · ${employee.member_number ?? "tanpa nomor anggota"} · ${employee.position ?? "belum ada jabatan"}`
		: "Memuat data pegawai…"}
	crumbs={[
		{ label: "Beranda", href: "/" },
		{ label: "Pegawai (GTK)", href: "/modules/employees/employees" },
		{ label: employee?.full_name ?? "Detail" },
	]}
	icon="users"
>
	{#snippet actions()}
		<Button variant="secondary" href="/modules/employees/employees" icon="arrow-left">Daftar</Button>
		{#if employee?.person_id}
			<ActAsButton personId={employee.person_id} name={employee.full_name} />
		{/if}
		{#if canWrite && employee}
			<Button variant="secondary" icon="refresh" onclick={openStatusForm}>Ubah status</Button>
		{/if}
	{/snippet}
</PageHeader>

{#if error}
	<div class="mb-4"><Banner tone="danger" title="Gagal">{error}</Banner></div>
{/if}
{#if notice}
	<div class="mb-4"><Banner tone="success" title="Berhasil">{notice}</Banner></div>
{/if}

{#if loading}
	<div class="rounded-xl border border-slate-200 bg-white p-8 text-center text-sm text-slate-500">
		Memuat data pegawai…
	</div>
{:else if employee}
	{#if !ownRow}
		<div class="mb-4">
			<Banner tone="info" icon="lock">
				Pegawai ini dikelola lembaganya. Yayasan hanya dapat melihat datanya.
			</Banner>
		</div>
	{/if}
	{#if employee.person_id}
		<section class="mb-5 rounded-xl border border-slate-200 bg-white p-4" aria-label="Foto profil">
			<ProfilePhoto personId={employee.person_id} name={employee.full_name} editable={canWrite} />
		</section>
	{/if}
	<section class="mb-5 grid grid-cols-2 gap-3 rounded-xl border border-slate-200 bg-white p-4 lg:grid-cols-4">
		<div>
			<p class="text-xs text-slate-500">Status hidup</p>
			<div class="mt-1"><StatusBadge value={employee.status} /></div>
		</div>
		<div>
			<p class="text-xs text-slate-500">Verifikasi data</p>
			<p class="mt-1 text-sm font-medium text-slate-900">
				{VERIFICATION_LABEL[employee.data_verification_status] ?? employee.data_verification_status}
			</p>
		</div>
		<div>
			<p class="text-xs text-slate-500">Penugasan aktif</p>
			<p class="mt-1 text-sm font-medium text-slate-900">{issuedAssignments.length}</p>
		</div>
		<div>
			<p class="text-xs text-slate-500">SK tercatat</p>
			<p class="mt-1 text-sm font-medium text-slate-900">{skDocuments.length}</p>
		</div>
	</section>

	<Tabs
		tabs={[
			{ key: "biodata", label: "Biodata & klasifikasi" },
			{ key: "pendidikan", label: "Riwayat pendidikan" },
			{ key: "penugasan", label: "Penugasan", count: assignments.length },
			{ key: "sk", label: "SK", count: skDocuments.length },
			{ key: "riwayat", label: "Riwayat" },
		]}
		active={tab}
		onChange={(key) => (tab = key)}
	/>

	{#if tab === "biodata"}
		<form
			class="space-y-4"
			onsubmit={(event) => {
				event.preventDefault();
				void saveProfile();
			}}
		>
			<section class="rounded-xl border border-slate-200 bg-white p-5">
				<h2 class="text-base font-semibold text-slate-900">Identitas</h2>
				<p class="mt-1 text-sm text-slate-600">
					NIK tidak diubah dari sini; koreksi identitas mengikuti prosedur data orang.
				</p>
				<dl class="mt-3 grid grid-cols-2 gap-3 lg:grid-cols-3">
					<div><dt class="text-xs text-slate-500">NIK</dt><dd class="text-sm text-slate-900">{employee.nik}</dd></div>
					<div><dt class="text-xs text-slate-500">Tanggal lahir</dt><dd class="text-sm text-slate-900">{fmtDate(employee.birth_date)}</dd></div>
					<div><dt class="text-xs text-slate-500">Jenis kelamin</dt><dd class="text-sm text-slate-900">{employee.gender === "L" ? "Laki-laki" : employee.gender === "P" ? "Perempuan" : "—"}</dd></div>
					<div><dt class="text-xs text-slate-500">Anggota sejak</dt><dd class="text-sm text-slate-900">{fmtDate(employee.started_on)}</dd></div>
					<div><dt class="text-xs text-slate-500">SK terbit</dt><dd class="text-sm text-slate-900">{fmtDateTime((employee as unknown as { sk_issued_at?: string }).sk_issued_at)}</dd></div>
					<div><dt class="text-xs text-slate-500">Satminkal</dt><dd class="text-sm text-slate-900">{employee.satminkal_name ?? "—"}</dd></div>
				</dl>
			</section>

			<section class="rounded-xl border border-slate-200 bg-white p-5">
				<h2 class="text-base font-semibold text-slate-900">Klasifikasi kepegawaian</h2>
				<p class="mt-1 text-sm text-slate-600">
					Kategori tenaga kerja mengikuti Jenis GTK. Status hidup diubah lewat tombol Ubah
					status.
				</p>
				<div class="mt-4 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis pegawai</span>
						<select class={controlClass} bind:value={profileForm.employee_class} disabled={!canWrite}>
							<option value="">— Belum ditetapkan —</option>
							{#each EMPLOYEE_CLASSES as option (option.value)}
								<option value={option.value}>{option.label}</option>
							{/each}
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis GTK</span>
						<select class={controlClass} bind:value={profileForm.gtk_type} disabled={!canWrite}>
							<option value="">Tidak diisi</option>
							<option value="GURU">Guru</option>
							<option value="TENDIK">Tenaga kependidikan</option>
						</select>
						{#if profileForm.gtk_type}
							<span class="text-xs font-normal text-slate-500">
								Kategori tenaga kerja: {enumLabel(categoryOfGtk(profileForm.gtk_type))}
							</span>
						{/if}
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Status kepegawaian</span>
						<select class={controlClass} bind:value={profileForm.employment_status} disabled={!canWrite}>
							<option value="">— Belum ditetapkan —</option>
							{#each EMPLOYMENT_STATUSES as option (option)}
								<option value={option}>{enumLabel(option)}</option>
							{/each}
						</select>
					</label>
					<FunctionalRoleSelect bind:value={profileForm.functional_role} gtkType={profileForm.gtk_type} disabled={!canWrite} />
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jabatan fungsional</span>
						<input class={controlClass} bind:value={profileForm.functional_position} disabled={!canWrite} />
						<span class="text-xs font-normal text-slate-500">{FUNCTIONAL_POSITION_HINT}</span>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Mulai bekerja</span>
						<input type="date" class={controlClass} bind:value={profileForm.started_on} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tanggal penetapan</span>
						<input type="date" class={controlClass} bind:value={profileForm.appointed_on} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis Satminkal</span>
						<select class={controlClass} bind:value={profileForm.satminkal_type} disabled={!canWrite}>
							{#if !profileForm.satminkal_type}<option value="">Belum ditetapkan</option>{/if}
							<option value="INSTITUTION">Lembaga</option>
							<option value="EXTERNAL">Instansi eksternal</option>
						</select>
					</label>
					{#if profileForm.satminkal_type === "EXTERNAL"}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Nama instansi Satminkal</span>
							<input class={controlClass} maxlength="200" bind:value={profileForm.satminkal_name} disabled={!canWrite} />
						</label>
					{:else if profileForm.satminkal_type === "INSTITUTION" && canWrite && !ownInstitution}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Satminkal</span>
							<select class={controlClass} bind:value={profileForm.satminkal_id}>
								<option value="">— Pilih lembaga —</option>
								{#each institutions as row (row.id)}
									<option value={row.id}>{row.label}</option>
								{/each}
							</select>
						</label>
					{:else if profileForm.satminkal_type === "INSTITUTION"}
						<label class={fieldLabelClass}>
							<span class={fieldLabelTextClass}>Satminkal</span>
							<input
								class={controlClass}
								value={employee.satminkal_type === "INSTITUTION"
									? (employee.satminkal_name ?? "")
									: (ownInstitution?.workspace_name ?? "")}
								disabled
							/>
							<span class="text-xs font-normal text-slate-500">Terisi otomatis dari lembaga.</span>
						</label>
					{/if}
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Verifikasi data</span>
						<select class={controlClass} bind:value={profileForm.data_verification_status} disabled={!canWrite}>
							<option value="UNVERIFIED">Belum diverifikasi</option>
							<option value="NEEDS_REVIEW">Perlu ditinjau</option>
							<option value="VERIFIED">Terverifikasi</option>
						</select>
					</label>
				</div>
			</section>

			<section class="rounded-xl border border-slate-200 bg-white p-5">
				<h2 class="text-base font-semibold text-slate-900">Biodata & kontak</h2>
				<div class="mt-4 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama lengkap</span>
						<input class={controlClass} bind:value={profileForm.full_name} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tempat lahir</span>
						<input class={controlClass} bind:value={profileForm.birth_place} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Tanggal lahir</span>
						<input type="date" class={controlClass} bind:value={profileForm.birth_date} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jenis kelamin</span>
						<select class={controlClass} bind:value={profileForm.gender} disabled={!canWrite}>
							<option value="">Tidak diisi</option>
							<option value="L">Laki-laki</option>
							<option value="P">Perempuan</option>
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Status perkawinan</span>
						<select class={controlClass} bind:value={profileForm.marital_status} disabled={!canWrite}>
							<option value="">Tidak diisi</option>
							<option value="BELUM KAWIN">Belum kawin</option>
							<option value="KAWIN">Kawin</option>
							<option value="CERAI HIDUP">Cerai hidup</option>
							<option value="CERAI MATI">Cerai mati</option>
						</select>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nama pasangan</span>
						<input class={controlClass} bind:value={profileForm.spouse_name} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Jabatan (data lama)</span>
						<input class={controlClass} bind:value={profileForm.position} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Pendidikan terakhir</span>
						<input class={controlClass} value={employee.education ?? "—"} disabled />
						<span class="text-xs font-normal text-slate-500">Diambil dari tab Riwayat pendidikan.</span>
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Telepon</span>
						<input class={controlClass} bind:value={profileForm.phone} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Email</span>
						<input type="email" class={controlClass} bind:value={profileForm.email} disabled={!canWrite} />
					</label>
				</div>
				<div class="mt-4 grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NIP</span>
						<input class={controlClass} bind:value={profileForm.nip} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NUPTK</span>
						<input class={controlClass} bind:value={profileForm.nuptk} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NIDN</span>
						<input class={controlClass} bind:value={profileForm.nidn} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NIDK</span>
						<input class={controlClass} bind:value={profileForm.nidk} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>NUP</span>
						<input class={controlClass} bind:value={profileForm.nup} disabled={!canWrite} />
					</label>
					<label class={fieldLabelClass}>
						<span class={fieldLabelTextClass}>Nomor anggota</span>
						<input class={controlClass} bind:value={profileForm.member_number} disabled={!canWrite} />
					</label>
				</div>
				{#if canWrite}
					<div class="mt-4 flex justify-end">
						<Button variant="primary" type="submit" loading={busy} icon="save">Simpan perubahan</Button>
					</div>
				{/if}
			</section>
		</form>
	{:else if tab === "pendidikan"}
		<EducationPanel employeeId={id} {canWrite} onChange={() => void refreshEducation()} />
	{:else if tab === "penugasan"}
		<section class="rounded-xl border border-slate-200 bg-white">
			<div class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 px-5 py-3">
				<div>
					<h2 class="text-base font-semibold text-slate-900">Penugasan jabatan & unit</h2>
					<p class="text-sm text-slate-600">
						Riwayat penugasan tidak dihapus; akhiri dengan tanggal selesai. Wali kelas
						diatur di Penempatan rombel dan jabatan mengajar di Penjadwalan mapel.
					</p>
				</div>
				{#if canWrite}
					<Button size="sm" icon="plus" onclick={openAssignmentForm}>Tambah penugasan</Button>
				{/if}
			</div>
			{#if assignments.length === 0}
				<p class="px-5 py-6 text-sm text-slate-500">Belum ada penugasan tercatat.</p>
			{:else}
				<div class="divide-y divide-slate-100">
					{#each assignments as row (row.id)}
						<div class="flex flex-wrap items-start justify-between gap-3 px-5 py-4">
							<div>
								<p class="text-sm font-medium text-slate-900">{row.position_name}</p>
								<p class="mt-0.5 text-xs text-slate-600">
									{row.unit_label ?? (row.unit_type ? enumLabel(row.unit_type) : "tanpa unit")} · {fmtDate(row.starts_on)} –
									{row.ends_on ? fmtDate(row.ends_on) : "sekarang"}
									{row.assignment_kind ? ` · ${enumLabel(row.assignment_kind)}` : ""}
								</p>
								{#if row.sk_number}
									<p class="mt-0.5 text-xs text-slate-500">SK {row.sk_number}</p>
								{/if}
							</div>
							<div class="flex items-center gap-2">
								<StatusBadge value={row.status} />
								{#if canWrite && row.status !== "ENDED"}
									<input
										type="date"
										class="min-h-9 rounded-md border border-slate-300 px-2 text-xs"
										bind:value={endDate}
										aria-label={`Tanggal selesai ${row.position_name}`}
									/>
									<Button size="sm" variant="danger" onclick={() => void endAssignment(row)}>
										Akhiri
									</Button>
								{/if}
							</div>
						</div>
					{/each}
				</div>
			{/if}
		</section>
	{:else if tab === "sk"}
		<section class="rounded-xl border border-slate-200 bg-white">
			<div class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 px-5 py-3">
				<div>
					<h2 class="text-base font-semibold text-slate-900">Surat Keputusan</h2>
					<p class="text-sm text-slate-600">
						SK terbit tidak diubah. Koreksi dilakukan dengan SK pengganti atau pencabutan.
					</p>
				</div>
				{#if canWrite}
					<Button size="sm" icon="plus" onclick={() => openSkForm("create")}>Catat draf SK</Button>
				{/if}
			</div>
			<div class="border-b border-slate-200 bg-teal-50/60 px-5 py-3 text-xs text-teal-950">
				<p class="font-semibold text-teal-900">Tahapan SK</p>
				<ol class="mt-1 grid gap-1.5 sm:grid-cols-3">
					<li><strong>1. Catat draf:</strong> isi tujuan, jenis, penerbit, dan judul SK.</li>
					<li><strong>2. Persetujuan (bila berlaku):</strong> aktifkan opsi pengajuan. Untuk lembaga di bawah yayasan, tahap ini otomatis.</li>
					<li><strong>3. Terbitkan:</strong> lengkapi nomor &amp; tanggal penetapan (klik <em>Ubah draf</em> bila belum lengkap), lalu klik <em>Terbitkan</em>.</li>
				</ol>
			</div>
			{#if skDocuments.length === 0}
				<p class="px-5 py-6 text-sm text-slate-500">Belum ada SK tercatat.</p>
			{:else}
				<div class="divide-y divide-slate-100">
					{#each skDocuments as row (row.id)}
						<div class="flex flex-wrap items-start justify-between gap-3 px-5 py-4">
							<div class="min-w-0">
								<div class="flex flex-wrap items-center gap-2">
									<p class="text-sm font-medium text-slate-900">{row.title}</p>
									<StatusBadge value={row.status} />
								</div>
								<p class="mt-0.5 text-xs text-slate-600">
									{skPurposeLabel(row.purpose)} · {decreeKindLabel(row.decree_kind)}
									{row.issuer_name ? ` · ${row.issuer_name}` : ""}
									{row.number ? ` · No. ${row.number}` : ""}
								</p>
								<p class="mt-0.5 text-xs text-slate-500">
									SK {fmtDate(row.issued_on)} · berlaku {fmtDate(row.effective_on)}
									{#if row.ends_on} · berakhir {fmtDate(row.ends_on)}{/if}
								</p>
								{#if (row.status === "DRAFT" || row.status === "SUBMITTED" || row.status === "APPROVED") && missingForIssue(row).length > 0}
									<p class="mt-1 text-xs font-medium text-amber-800">
										Belum siap diterbitkan. Lengkapi: {missingForIssue(row).join(", ")}.
									</p>
								{/if}
								{#if row.revocation_reason}
									<p class="mt-1 text-xs text-rose-700">Dicabut: {row.revocation_reason}</p>
								{/if}
								{#if row.supersedes_id}
									<p class="mt-1 text-xs text-slate-500">Menggantikan SK sebelumnya.</p>
								{/if}
							</div>
							<div class="flex flex-wrap items-center gap-2">
								{#if row.has_file}
									<Button size="sm" variant="secondary" icon="download" onclick={() => void downloadSk(row)}>
										Berkas
									</Button>
								{/if}
								{#if canWrite && (row.status === "DRAFT" || row.status === "SUBMITTED")}
									<Button size="sm" variant="secondary" onclick={() => openSkForm("edit", row)}>Ubah draf</Button>
								{/if}
								{#if canWrite && (row.status === "DRAFT" || row.status === "SUBMITTED" || row.status === "APPROVED")}
									<Button size="sm" variant="primary" onclick={() => void issueSk(row)}>Terbitkan</Button>
								{/if}
								{#if canWrite && row.status === "ISSUED"}
									<Button size="sm" variant="secondary" onclick={() => openSkForm("supersede", row)}>Ganti</Button>
									<Button size="sm" variant="danger" onclick={() => (revokeSkId = row.id)}>Cabut</Button>
								{/if}
							</div>
						</div>
					{/each}
				</div>
			{/if}
		</section>
	{:else if tab === "riwayat"}
		<div class="grid gap-4 lg:grid-cols-2">
			<section class="rounded-xl border border-slate-200 bg-white p-5">
				<h2 class="text-base font-semibold text-slate-900">Riwayat status</h2>
				{#if !history || history.status_history.length === 0}
					<p class="mt-3 text-sm text-slate-500">Belum ada riwayat status.</p>
				{:else}
					<ol class="mt-3 space-y-3">
						{#each history.status_history as row (row.id)}
							<li class="border-l-2 border-teal-600 pl-3">
								<div class="flex flex-wrap items-center gap-2">
									<StatusBadge value={row.status} />
									<span class="text-xs text-slate-500">{fmtDate(row.effective_on)}</span>
								</div>
								{#if row.reason}
									<p class="mt-1 text-sm text-slate-700">{row.reason}</p>
								{/if}
							</li>
						{/each}
					</ol>
				{/if}
			</section>
			<section class="rounded-xl border border-slate-200 bg-white p-5">
				<h2 class="text-base font-semibold text-slate-900">Jejak audit</h2>
				{#if !history || history.audit.length === 0}
					<p class="mt-3 text-sm text-slate-500">Belum ada catatan audit.</p>
				{:else}
					<ul class="mt-3 divide-y divide-slate-100">
						{#each history.audit as row (row.id)}
							<li class="flex items-center justify-between gap-3 py-2 text-sm">
								<span class="font-medium text-slate-800">{auditActionLabel(row.action)}</span>
								<span class="text-xs text-slate-500">{fmtDateTime(row.created_at)}</span>
							</li>
						{/each}
					</ul>
				{/if}
			</section>
		</div>
	{:else if tab === "status"}
		<p class="text-sm text-slate-500">Tab tidak dikenal.</p>
	{/if}

{:else}
	<div class="rounded-xl border border-slate-200 bg-white p-8 text-center">
		<Icon name="users" size={28} class="mx-auto text-slate-400" />
		<p class="mt-2 text-sm text-slate-600">Pegawai tidak ditemukan atau tidak dapat dibaca.</p>
		<Button class="mt-3" href="/modules/employees/employees">Kembali ke daftar</Button>
	</div>
{/if}

<Dialog open={assignmentFormOpen} size="lg" title="Tambah penugasan" onClose={() => (assignmentFormOpen = false)}>
	<form
		id="assignment-form"
		class="grid gap-4 sm:grid-cols-2"
		onsubmit={(event) => {
			event.preventDefault();
			void createAssignment();
		}}
	>
		{#if error}<div class="sm:col-span-2"><Banner tone="danger">{error}</Banner></div>{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jabatan</span>
			<select class={controlClass} bind:value={assignmentForm.position_id} required>
				<option value="">Pilih jabatan</option>
				{#each positions.filter((p) => p.status === "ACTIVE") as position (position.id)}
					<option value={position.id}>{position.name}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jenis penugasan</span>
			<select class={controlClass} bind:value={assignmentForm.assignment_kind}>
				<option value="">Tidak diisi</option>
				{#each ASSIGNMENT_KINDS as kind (kind)}
					<option value={kind}>{enumLabel(kind)}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jenis unit</span>
			<select class={controlClass} bind:value={assignmentForm.unit_type}>
				<option value="">Tidak diisi</option>
				{#each UNIT_TYPES as type (type)}
					<option value={type}>{enumLabel(type)}</option>
				{/each}
			</select>
		</label>
		{#if assignmentForm.unit_type === "UNIT"}
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Unit kerja</span>
				<select class={controlClass} bind:value={assignmentForm.unit_id}>
					<option value="">Pilih unit</option>
					{#each orgUnits as unit (unit.id)}
						<option value={unit.id}>{unit.name} ({unit.code})</option>
					{/each}
				</select>
			</label>
		{:else}
			<label class={fieldLabelClass}>
				<span class={fieldLabelTextClass}>Label unit</span>
				<input class={controlClass} bind:value={assignmentForm.unit_label} placeholder="mis. SD Yayasan" />
			</label>
		{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Mulai</span>
			<input type="date" class={controlClass} bind:value={assignmentForm.starts_on} required />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Selesai</span>
			<input type="date" class={controlClass} bind:value={assignmentForm.ends_on} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>TMT</span>
			<input type="date" class={controlClass} bind:value={assignmentForm.tmt} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Tanggal keputusan</span>
			<input type="date" class={controlClass} bind:value={assignmentForm.decided_on} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Status</span>
			<select class={controlClass} bind:value={assignmentForm.status}>
				<option value="PLANNED">Direncanakan</option>
				<option value="ACTIVE">Aktif</option>
				<option value="ENDED">Berakhir</option>
			</select>
		</label>
		<label class={`${fieldLabelClass} sm:col-span-2`}>
			<span class={fieldLabelTextClass}>Catatan</span>
			<input class={controlClass} bind:value={assignmentForm.notes} />
		</label>
	</form>
	{#snippet footer()}
		<Button disabled={busy} onclick={() => (assignmentFormOpen = false)}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => submitForm("assignment-form")}>Simpan</Button>
	{/snippet}
</Dialog>

<Dialog open={skFormOpen} size="lg" title={skFormMode === "supersede" ? "SK pengganti" : skFormMode === "edit" ? "Ubah draf SK" : "Catat draf SK"} onClose={() => (skFormOpen = false)}>
	<form
		id="sk-form"
		class="grid gap-4 sm:grid-cols-2"
		onsubmit={(event) => {
			event.preventDefault();
			void saveSk();
		}}
	>
		{#if error}<div class="sm:col-span-2"><Banner tone="danger">{error}</Banner></div>{/if}
		{#if skFormMode === "supersede" && skForm.id}
			<div class={`${fieldLabelClass} sm:col-span-2`}>
				<Banner tone="info" title="SK pengganti">
					Draf baru akan menggantikan SK terpilih saat diterbitkan.
				</Banner>
			</div>
		{:else if skFormMode === "edit" && skForm.id}
			<div class={`${fieldLabelClass} sm:col-span-2`}>
				<Banner tone="info" title="Ubah draf SK">
					Lengkapi nomor SK, tanggal penetapan, atau berkas sebelum menekan Terbitkan.
				</Banner>
			</div>
		{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Tujuan SK</span>
			<select class={controlClass} bind:value={skForm.purpose}>
				{#each SK_PURPOSES as option (option.value)}
					<option value={option.value}>{option.label}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Jenis SK</span>
			<select class={controlClass} bind:value={skForm.decree_kind}>
				{#each DECREE_KINDS as kind (kind.value)}
					<option value={kind.value}>{kind.label}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Penerbit</span>
			<select class={controlClass} bind:value={skForm.issuer_type}>
				{#each ISSUER_TYPES as option (option.value)}
					<option value={option.value}>{option.label}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Nama penerbit <span class="text-xs font-normal text-slate-500">(wajib jika eksternal)</span></span>
			<input class={controlClass} bind:value={skForm.issuer_name} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Nomor SK <span class="text-xs font-normal text-slate-500">(wajib sebelum terbit)</span></span>
			<input class={controlClass} bind:value={skForm.number} placeholder="Contoh: 001/SK/YYS/2026" />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Tanggal penetapan SK <span class="text-xs font-normal text-slate-500">(wajib sebelum terbit)</span></span>
			<input type="date" class={controlClass} bind:value={skForm.issued_on} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Berlaku sejak</span>
			<input type="date" class={controlClass} bind:value={skForm.effective_on} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Berakhir</span>
			<input type="date" class={controlClass} bind:value={skForm.ends_on} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Judul SK</span>
			<input class={controlClass} bind:value={skForm.title} required />
		</label>
		<label class={`${fieldLabelClass} sm:col-span-2`}>
			<span class={fieldLabelTextClass}>Catatan</span>
			<input class={controlClass} bind:value={skForm.notes} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Berkas SK (PDF/gambar, maks. 2 MB)</span>
			<input
				type="file"
				accept="application/pdf,image/*"
				class="block w-full text-sm text-slate-700"
				onchange={onSkFile}
			/>
			{#if skForm.file_name}
				<span class="mt-1 block text-xs text-slate-500">{skForm.file_name}</span>
			{/if}
		</label>
		{#if !skForm.id}
			<label class="flex items-center gap-2 text-sm text-slate-700 sm:col-span-2">
				<input type="checkbox" bind:checked={skForm.submit_for_approval} />
				Ajukan persetujuan setelah dicatat
			</label>
		{/if}
	</form>
	{#snippet footer()}
		<Button disabled={busy} onclick={() => (skFormOpen = false)}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => submitForm("sk-form")}>{skFormMode === "edit" ? "Simpan perubahan" : "Simpan draf"}</Button>
	{/snippet}
</Dialog>

<Dialog open={Boolean(revokeSkId)} size="sm" title="Cabut SK" description="SK yang dicabut tidak berlaku lagi, tetapi tetap tercatat." onClose={() => (revokeSkId = null)}>
	<form
		id="sk-revoke-form"
		class="grid gap-4 "
		onsubmit={(event) => {
			event.preventDefault();
			void revokeSk();
		}}
	>
		{#if error}<div class=""><Banner tone="danger">{error}</Banner></div>{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Alasan pencabutan</span>
			<input class={controlClass} bind:value={revokeReason} required />
		</label>
	</form>
	{#snippet footer()}
		<Button disabled={busy} onclick={() => (revokeSkId = null)}>Batal</Button>
		<Button variant="danger" loading={busy} onclick={() => submitForm("sk-revoke-form")}>Cabut SK</Button>
	{/snippet}
</Dialog>

<Dialog open={statusFormOpen} size="sm" title="Ubah status pegawai" onClose={() => (statusFormOpen = false)}>
	<form
		id="status-form"
		class="grid gap-4 "
		onsubmit={(event) => {
			event.preventDefault();
			void saveStatus();
		}}
	>
		{#if error}<div class=""><Banner tone="danger">{error}</Banner></div>{/if}
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Status baru</span>
			<select class={controlClass} bind:value={statusForm.status}>
				{#each LIFECYCLE_STATUSES as option (option)}
					<option value={option}>{enumLabel(option)}</option>
				{/each}
			</select>
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Berlaku sejak</span>
			<input type="date" class={controlClass} bind:value={statusForm.effective_on} required />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>Alasan</span>
			<input class={controlClass} bind:value={statusForm.reason} />
		</label>
		<label class={fieldLabelClass}>
			<span class={fieldLabelTextClass}>SK terkait (opsional)</span>
			<select class={controlClass} bind:value={statusForm.sk_id}>
				<option value="">Tidak diisi</option>
				{#each skDocuments.filter((row) => row.status === "ISSUED") as row (row.id)}
					<option value={row.id}>{row.title}</option>
				{/each}
			</select>
		</label>
	</form>
	{#snippet footer()}
		<Button disabled={busy} onclick={() => (statusFormOpen = false)}>Batal</Button>
		<Button variant="primary" loading={busy} onclick={() => submitForm("status-form")}>Simpan</Button>
	{/snippet}
</Dialog>
