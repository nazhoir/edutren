// What a printed payslip says, worked out from a `mod_payslips` row (amounts in sen).
import type { Row } from "../../shared/core/index";

export interface PayslipLine {
	label: string;
	minor: number;
}

export interface PayslipText {
	earnings: PayslipLine[];
	deductions: PayslipLine[];
	gross: number;
	deducted: number;
	net: number;
	/** Paid by the employer on top of the salary, so it is told but not subtracted. */
	employerBpjs: number;
	alphaDays: number;
}

export function payslipText(row: Row): PayslipText {
	const amount = (column: string) => Number(row[column] ?? 0);
	const base = amount("base_minor");
	const expenses = amount("expenses_minor");
	const gross = amount("gross_minor");
	const net = amount("net_minor");
	const teaching = amount("teaching_hours");
	const substitute = amount("substitute_hours");
	const hours = [
		teaching ? `${teaching} jam` : "",
		substitute ? `${substitute} jam pengganti` : "",
	].filter(Boolean);
	// The row keeps only the hours; the fee is what remains of the gross pay.
	const fee = gross - base - expenses;
	return {
		earnings: [
			{ label: "Gaji pokok", minor: base },
			...(fee || hours.length
				? [
						{
							label: `Honor mengajar${hours.length ? ` (${hours.join(", ")})` : ""}`,
							minor: fee,
						},
					]
				: []),
			...(expenses ? [{ label: "Penggantian biaya", minor: expenses }] : []),
		],
		deductions: [
			{ label: "BPJS pegawai", minor: amount("employee_bpjs_minor") },
			{ label: "PPh 21", minor: amount("pph21_minor") },
		],
		gross,
		deducted: amount("employee_bpjs_minor") + amount("pph21_minor"),
		net,
		employerBpjs: amount("employer_bpjs_minor"),
		alphaDays: amount("alpha_days"),
	};
}
