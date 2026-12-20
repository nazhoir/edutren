/** Nomor statistik lembaga yang relevan menurut jenis lembaga. */
export type InstitutionCategory =
	| "FORMAL"
	| "PESANTREN"
	| "DINIYAH"
	| "NON_FORMAL"
	| "HIGHER_ED";

export type DiniyahType = "PDF" | "MDT" | "SPM";

export type IdentifierKey = "npsn" | "nsm" | "nspp" | "nsmd";

export interface IdentityInput {
	category: InstitutionCategory;
	/** Jenis lembaga terkontrol (`core_institution_types.code`), mis. `MI`. */
	subType?: string | null;
	diniyahType?: DiniyahType | null;
}

export interface IdentityFields {
	npsn: boolean;
	nsm: boolean;
	nspp: boolean;
	nsmd: boolean;
}

export interface IdentifierField {
	key: IdentifierKey;
	label: string;
	placeholder: string;
}

export const IDENTIFIER_FIELDS: Record<IdentifierKey, IdentifierField> = {
	npsn: {
		key: "npsn",
		label: "NPSN",
		placeholder: "Nomor Pokok Sekolah Nasional",
	},
	nsm: {
		key: "nsm",
		label: "NSM",
		placeholder: "Nomor Statistik Madrasah",
	},
	nspp: {
		key: "nspp",
		label: "NSPP",
		placeholder: "Nomor Statistik Pondok Pesantren",
	},
	nsmd: {
		key: "nsmd",
		label: "NSMD",
		placeholder: "Nomor Statistik Madrasah Diniyah",
	},
};

const MADRASAH_TYPES = new Set(["MI", "MTS", "MA"]);

/** Madrasah formal memakai NPSN sekaligus NSM; sekolah formal hanya NPSN. */
function isMadrasah(subType?: string | null): boolean {
	return subType ? MADRASAH_TYPES.has(subType.toUpperCase()) : false;
}

/**
 * Nomor statistik yang perlu ditampilkan untuk sebuah jenis lembaga.
 *
 * - Sekolah formal: NPSN; madrasah (MI/MTs/MA) juga NSM.
 * - Pondok pesantren: NSPP.
 * - Pendidikan diniyah: PDF/SPM memakai NSM, MDT memakai NSMD.
 * - Kursus/non-formal dan perguruan tinggi: NPSN.
 */
export function identityFields(input: IdentityInput): IdentityFields {
	const subType = input.subType ?? null;
	const diniyahType = input.diniyahType ?? "MDT";
	switch (input.category) {
		case "FORMAL":
			return {
				npsn: true,
				nsm: isMadrasah(subType),
				nspp: false,
				nsmd: false,
			};
		case "PESANTREN":
			return { npsn: false, nsm: false, nspp: true, nsmd: false };
		case "DINIYAH":
			return diniyahType === "MDT"
				? { npsn: false, nsm: false, nspp: false, nsmd: true }
				: { npsn: false, nsm: true, nspp: false, nsmd: false };
		case "NON_FORMAL":
		case "HIGHER_ED":
			return { npsn: true, nsm: false, nspp: false, nsmd: false };
	}
}

/** Nomor statistik yang terlihat, terurut seperti di formulir. */
export function visibleIdentifiers(input: IdentityInput): IdentifierField[] {
	const fields = identityFields(input);
	return (["npsn", "nsm", "nspp", "nsmd"] as const)
		.filter((key) => fields[key])
		.map((key) => IDENTIFIER_FIELDS[key]);
}

export type IdentifierValues = Record<IdentifierKey, string>;

/**
 * Hanya nomor statistik yang relevan yang dikirim ke server; nilai pada field
 * tersembunyi tidak boleh ikut tersimpan saat jenis lembaga berganti.
 */
export function identityPayload(
	input: IdentityInput,
	values: IdentifierValues,
): Record<IdentifierKey, string | undefined> {
	const fields = identityFields(input);
	const clean = (key: IdentifierKey) => {
		const value = fields[key] ? values[key].trim().toUpperCase() : "";
		return value.length > 0 ? value : undefined;
	};
	return {
		npsn: clean("npsn"),
		nsm: clean("nsm"),
		nspp: clean("nspp"),
		nsmd: clean("nsmd"),
	};
}
