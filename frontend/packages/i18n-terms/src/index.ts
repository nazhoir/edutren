export type InstitutionCategory =
	| "FORMAL"
	| "PESANTREN"
	| "DINIYAH"
	| "NON_FORMAL"
	| "HIGHER_ED";

export interface TerminologyDictionary {
	student: string;
	teacher: string;
	group: string;
	level: string;
	period: string;
	headmaster: string;
	idNumber: string;
}

const PRESET_TERMS: Record<InstitutionCategory, TerminologyDictionary> = {
	FORMAL: {
		student: "Siswa",
		teacher: "Guru",
		group: "Rombel",
		level: "Tingkat / Kelas",
		period: "Tahun Ajaran",
		headmaster: "Kepala Sekolah",
		idNumber: "NISN / NIPD",
	},
	PESANTREN: {
		student: "Santri",
		teacher: "Ustadz / Muhaffizh",
		group: "Halaqah & Kamar",
		level: "Marhalah",
		period: "Tahun Ajaran",
		headmaster: "Mudir / Pimpinan Pondok",
		idNumber: "NIS Pondok",
	},
	DINIYAH: {
		student: "Santri",
		teacher: "Ustadz / Ustadzah",
		group: "Kelas diniyah",
		level: "Jenjang",
		period: "Tahun Ajaran",
		headmaster: "Kepala Madrasah",
		idNumber: "NIS Diniyah",
	},
	NON_FORMAL: {
		student: "Peserta",
		teacher: "Instruktur / Tutor",
		group: "Batch / Gelombang",
		level: "Level Program",
		period: "Periode Batch",
		headmaster: "Direktur Lembaga",
		idNumber: "No. Registrasi",
	},
	HIGHER_ED: {
		student: "Mahasiswa",
		teacher: "Dosen",
		group: "Kelas Mata Kuliah",
		level: "Semester / Angkatan",
		period: "Semester Akademik",
		headmaster: "Rektor / Ketua / Mudir Ma'had",
		idNumber: "NIM",
	},
};

export function getTerminology(
	category?: string | null,
	overrides?: Partial<TerminologyDictionary>,
): TerminologyDictionary {
	const key: InstitutionCategory =
		category === "PESANTREN" ||
		category === "DINIYAH" ||
		category === "NON_FORMAL" ||
		category === "HIGHER_ED"
			? category
			: "FORMAL";
	return {
		...PRESET_TERMS[key],
		...overrides,
	};
}
