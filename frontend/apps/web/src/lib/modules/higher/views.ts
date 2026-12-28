import type { ModuleUi } from "../types";
import { journal } from "./journal";
import { lppmActivities } from "./lppm_activities";
import { pddiktiConnector } from "./pddikti_connector";
import { qualityAssurance } from "./quality_assurance";
import { repository } from "./repository";

export const HIGHER_MODULES: ModuleUi[] = [
	pddiktiConnector,
	lppmActivities,
	journal,
	repository,
	qualityAssurance,
];
