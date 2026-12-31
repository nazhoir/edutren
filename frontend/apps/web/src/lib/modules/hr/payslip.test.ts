import { expect, test } from "bun:test";
import { payslipText } from "./payslip";

const row = {
	base_minor: 300_000_000,
	teaching_hours: 20,
	substitute_hours: 2,
	expenses_minor: 10_000_000,
	employee_bpjs_minor: 9_000_000,
	employer_bpjs_minor: 20_000_000,
	pph21_minor: 1_000_000,
	gross_minor: 420_000_000,
	net_minor: 410_000_000,
	alpha_days: 1,
};

test("rincian slip berjumlah sama dengan bruto dan gaji bersih", () => {
	const slip = payslipText(row);
	const sum = (lines: { minor: number }[]) =>
		lines.reduce((total, line) => total + line.minor, 0);
	expect(sum(slip.earnings)).toBe(slip.gross);
	expect(sum(slip.deductions)).toBe(slip.deducted);
	expect(slip.gross - slip.deducted).toBe(slip.net);
	expect(slip.earnings[1]).toEqual({
		label: "Honor mengajar (20 jam, 2 jam pengganti)",
		minor: 110_000_000,
	});
});

test("pegawai tanpa jam mengajar tidak punya baris honor", () => {
	const slip = payslipText({ base_minor: 100, gross_minor: 100, net_minor: 100 });
	expect(slip.earnings.map((line) => line.label)).toEqual(["Gaji pokok"]);
});
