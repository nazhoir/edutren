import { redirect } from "@sveltejs/kit";
import { session } from "#lib";

// K-53 P2-3: `/operations` used to duplicate module actions (open a pay period, reverse a journal,
// send a feeder job). Those actions now live in their own modules: opening a pay period in
// Payroll, journal reversal in Accounting (`actions.ts`), sending jobs in the PDDIKTI
// Feeder. The old address redirects to the first active operational module.
const OPERATIONAL_MODULES = [
	"payroll",
	"accounting",
	"pddikti_connector",
] as const;

export function load() {
	const target =
		OPERATIONAL_MODULES.find((code) => session.enabledModules.includes(code)) ??
		"payroll";
	redirect(307, `/modules/${target}`);
}
