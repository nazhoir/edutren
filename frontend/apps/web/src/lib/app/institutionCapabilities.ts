/** T-280: kapabilitas operasional lembaga yang dapat dipilih admin. */
export const CAPABILITY_OPTIONS: { value: string; label: string }[] = [
	{ value: "boarding", label: "Asrama / boarding" },
	{ value: "vocational", label: "Kejuruan / PKL (DU-DI)" },
	{ value: "siakad_pt", label: "SIAKAD perguruan tinggi (KRS/KHS)" },
	{ value: "online_course", label: "Kursus daring" },
	{ value: "hybrid_admission", label: "Admisi daring + luring" },
];
