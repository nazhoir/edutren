import type { ModuleUi } from "../types";
import { academic } from "./academic";
import { attendance } from "./attendance";
import { boarding } from "./boarding";
import { ACADEMIC_INSTITUTION_VIEWS } from "./common";
import { counseling } from "./counseling";
import { discipline } from "./discipline";
import { industry } from "./industry";
import { studentAffairs } from "./student_affairs";
import { students } from "./students";
import { teachingModules } from "./teaching_modules";

export { GENDER } from "./common";

export const EDUCATION_MODULES: ModuleUi[] = [
	students,
	academic,
	attendance,
	counseling,
	boarding,
	industry,
	studentAffairs,
	discipline,
	teachingModules,
];

// K-60: mark operational academic screens as institution-only. Basic academic
// data stays without `scopes` so it shows in foundations and institutions.
for (const module of EDUCATION_MODULES) {
	if (module.code !== "academic") continue;
	for (const view of module.views) {
		if (ACADEMIC_INSTITUTION_VIEWS.has(view.key)) {
			view.scopes = ["INSTITUTION"];
		}
	}
}
