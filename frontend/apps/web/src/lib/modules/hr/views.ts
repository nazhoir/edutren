import type { ModuleUi } from "../types";
import { appraisals } from "./appraisals";
import { employees } from "./employees";
import { payroll } from "./payroll";
import { recruitment } from "./recruitment";
import { timeOff } from "./time_off";

export { GENDER } from "./common";

export const HR_MODULES: ModuleUi[] = [
	employees,
	appraisals,
	payroll,
	recruitment,
	timeOff,
];
