// Values shared by the governance module configurations.
import { enumLabel } from "../../shared/core/labels";

/** Approver roles known to the approval flow (see `mod_approval_steps`). */
export const APPROVER_ROLES = [
	"PRINCIPAL",
	"TREASURER",
	"INSTITUTION_ADMIN",
	"FOUNDATION_ADMIN",
	"HR",
].map((v) => ({ value: v, label: enumLabel(v) }));

/**
 * Indonesian labels for approval stage/action codes, in line with `stage_label` in
 * `edutren-core`. Requests from generic CRUD store a lowercase action
 * (`edit`), while module flows store uppercase codes (`SK_REVIEW`);
 * both are mapped so "Tahap" does not show as a raw code.
 */
/** What a request asks for, in the words the approver reads. */
export const STAGE_LABELS = [
	["SK_REVIEW", "SK pegawai"],
	["EXPENSE_CLAIM", "klaim biaya"],
	["REVIEW", "klaim biaya"],
	["LEAVE", "cuti"],
	["ADJUSTMENT", "penyesuaian tagihan"],
	["INVOICE_ADJUSTMENT", "penyesuaian tagihan"],
	["POS_VOID", "pembatalan penjualan"],
	["VOID", "pembatalan penjualan"],
	["create", "penambahan data"],
	["edit", "perubahan data"],
	["delete", "penghapusan data"],
].map(([value, label]) => ({ value, label }));

/** The same words on their own in a table cell. */
export const STAGE_OPTIONS = STAGE_LABELS.map(({ value, label = "" }) => ({
	value,
	label: label.charAt(0).toUpperCase() + label.slice(1),
}));
