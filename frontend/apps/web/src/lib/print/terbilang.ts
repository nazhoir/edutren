// Amounts in words, as Indonesian receipts spell them out.
const DIGITS = [
	"",
	"satu",
	"dua",
	"tiga",
	"empat",
	"lima",
	"enam",
	"tujuh",
	"delapan",
	"sembilan",
	"sepuluh",
	"sebelas",
];
const SCALES = [
	{ value: 1_000_000_000_000, name: "triliun" },
	{ value: 1_000_000_000, name: "miliar" },
	{ value: 1_000_000, name: "juta" },
	{ value: 1_000, name: "ribu" },
];

const join = (...parts: string[]) => parts.filter(Boolean).join(" ");

function spell(value: number): string {
	if (value < 12) return DIGITS[value];
	if (value < 20) return `${DIGITS[value - 10]} belas`;
	if (value < 100)
		return join(DIGITS[Math.floor(value / 10)], "puluh", spell(value % 10));
	if (value < 200) return join("seratus", spell(value - 100));
	if (value < 1000)
		return join(DIGITS[Math.floor(value / 100)], "ratus", spell(value % 100));
	if (value < 2000) return join("seribu", spell(value - 1000));
	for (const scale of SCALES)
		if (value >= scale.value)
			return join(
				spell(Math.floor(value / scale.value)),
				scale.name,
				spell(value % scale.value),
			);
	return "";
}

/** `150000000` (minor units) → "Satu juta lima ratus ribu rupiah". */
export function terbilang(minor: number): string {
	const total = Math.abs(Math.trunc(minor));
	const words = join(
		spell(Math.floor(total / 100)) || "nol",
		"rupiah",
		total % 100 ? `${spell(total % 100)} sen` : "",
	);
	return words.charAt(0).toUpperCase() + words.slice(1);
}
