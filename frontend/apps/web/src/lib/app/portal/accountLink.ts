// The account and the person behind it. Attendance, leave, payslips, and grades "of my own" need it.

const NOT_LINKED = new Set([
	"PERSON_NOT_LINKED",
	"EMPLOYEE_NOT_LINKED",
	"STUDENT_NOT_LINKED",
]);

/** The server knows the account but not whose records are its own. */
export function isNotLinked(code: string): boolean {
	return NOT_LINKED.has(code);
}
