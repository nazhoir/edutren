// Values shared by the hr module configurations.

export const GENDER = [
	{ value: "L", label: "Laki-laki" },
	{ value: "P", label: "Perempuan" },
];

/** K-62: distinguishes teachers from education personnel; required for new records. */
export const GTK_TYPES = [
	{ value: "GURU", label: "Guru" },
	{ value: "TENDIK", label: "Tenaga kependidikan" },
];

export const MARITAL = [
	{ value: "BELUM KAWIN", label: "Belum kawin" },
	{ value: "KAWIN", label: "Kawin" },
	{ value: "CERAI HIDUP", label: "Cerai hidup" },
	{ value: "CERAI MATI", label: "Cerai mati" },
];

/** Education history level; values must be recognized by the backend `education_level_kind`. */
export const EDUCATION_LEVELS = [
	{ value: "SD/MI", label: "SD/MI" },
	{ value: "SMP/MTs", label: "SMP/MTs" },
	{ value: "SMA/SMK/MA", label: "SMA/SMK/MA" },
	{ value: "D3", label: "D3" },
	{ value: "S1", label: "S1" },
	{ value: "S2", label: "S2" },
	{ value: "S3", label: "S3" },
];

/** Stored in capitals; a balance only counts for requests of the same type. */
export const LEAVE_TYPES = [
	"Cuti tahunan",
	"Cuti sakit",
	"Cuti melahirkan",
	"Izin keperluan keluarga",
	"Cuti besar",
].map((label) => ({ value: label.toUpperCase(), label }));
