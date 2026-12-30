// What an employee does day to day. Stored as a code such as GURU_KELAS; people only see the
// name. Other roles are allowed, because schools name their own.
import { enumLabel } from "./labels";

export interface FunctionalRole {
	value: string;
	label: string;
}

export const FUNCTIONAL_ROLE_GROUPS: {
	title: string;
	roles: FunctionalRole[];
}[] = [
	{
		title: "Pendidik",
		roles: [
			{ value: "GURU_KELAS", label: "Guru kelas" },
			{ value: "GURU_MAPEL", label: "Guru mata pelajaran" },
			{ value: "GURU_BK", label: "Guru BK / konselor" },
			{ value: "GURU_TAHFIZ", label: "Guru tahfiz" },
			{ value: "GURU_PENDAMPING", label: "Guru pendamping" },
			{ value: "USTAZ", label: "Ustaz / ustazah" },
			{ value: "MUSYRIF", label: "Musyrif / musyrifah" },
			{ value: "DOSEN", label: "Dosen" },
			{ value: "INSTRUKTUR", label: "Instruktur / tutor" },
		],
	},
	{
		title: "Pimpinan",
		roles: [
			{ value: "KEPALA_SEKOLAH", label: "Kepala sekolah / madrasah" },
			{ value: "WAKIL_KEPALA", label: "Wakil kepala" },
			{ value: "PENGASUH", label: "Pengasuh pesantren" },
			{ value: "KEPALA_ASRAMA", label: "Kepala asrama" },
			{ value: "KEPALA_TATA_USAHA", label: "Kepala tata usaha" },
		],
	},
	{
		title: "Tenaga kependidikan",
		roles: [
			{ value: "TATA_USAHA", label: "Staf tata usaha" },
			{ value: "BENDAHARA", label: "Bendahara" },
			{ value: "OPERATOR", label: "Operator data" },
			{ value: "PUSTAKAWAN", label: "Pustakawan" },
			{ value: "LABORAN", label: "Laboran" },
			{ value: "TEKNISI", label: "Teknisi" },
			{ value: "PERAWAT", label: "Perawat / petugas UKS" },
			{ value: "JURU_MASAK", label: "Juru masak" },
			{ value: "PENGEMUDI", label: "Pengemudi" },
			{ value: "SATPAM", label: "Petugas keamanan" },
			{ value: "KEBERSIHAN", label: "Petugas kebersihan" },
		],
	},
];

/** `GURU` or `TENDIK` (K-62) and the workforce category that says the same thing (K-102). */
export const categoryOfGtk = (gtkType: string | null | undefined): string =>
	gtkType === "GURU"
		? "PENDIDIK"
		: gtkType === "TENDIK"
			? "TENAGA_KEPENDIDIKAN"
			: "";

/** Role groups for a GTK type; heads may be teachers or staff, so both see them. */
export const roleGroupsFor = (gtkType: string | null | undefined) => {
	const other =
		gtkType === "GURU"
			? "Tenaga kependidikan"
			: gtkType === "TENDIK"
				? "Pendidik"
				: "";
	return FUNCTIONAL_ROLE_GROUPS.filter((group) => group.title !== other);
};

/** Is the stored role one the GTK type offers? Roles typed by hand fit both. */
export const roleFits = (
	role: string,
	gtkType: string | null | undefined,
): boolean => {
	const known = knownRole(role);
	return (
		!known ||
		roleGroupsFor(gtkType).some((group) =>
			group.roles.some(({ value }) => value === known.value),
		)
	);
};

/** The two fields are easily mixed up, so the forms say what each one holds. */
export const ROLE_HINT =
	"Tugas yang dijalankan sehari-hari di lembaga, mis. guru kelas atau operator data.";
export const FUNCTIONAL_POSITION_HINT =
	"Jenjang karier resmi dari pemerintah yang tertulis di SK, mis. Guru Ahli Pertama atau Lektor. Kosongkan bila tidak punya.";

export const FUNCTIONAL_ROLES: FunctionalRole[] =
	FUNCTIONAL_ROLE_GROUPS.flatMap((group) => group.roles);

/** The column holds 40 characters. */
export const ROLE_NAME_LIMIT = 40;

/** A role typed by hand as the code it is stored under. */
export const functionalRoleCode = (name: string): string =>
	name
		.trim()
		.toUpperCase()
		.replace(/[^A-Z0-9]+/g, "_")
		.replace(/^_|_$/g, "")
		.slice(0, ROLE_NAME_LIMIT);

/** The known role behind a stored value; imports may have written it with spaces. */
export const knownRole = (value: string): FunctionalRole | undefined => {
	const code = functionalRoleCode(value);
	return FUNCTIONAL_ROLES.find((role) => role.value === code);
};

export function functionalRoleLabel(value: string | null | undefined): string {
	if (!value) return "—";
	return knownRole(value)?.label ?? enumLabel(value);
}
