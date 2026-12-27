import type { ModuleUi } from "../types";
import { approvals } from "./approvals";
import { idCards } from "./id_cards";
import { letters } from "./letters";
import { sign } from "./sign";

export { STAGE_LABELS } from "./common";

export const GOVERNANCE_MODULES: ModuleUi[] = [
	approvals,
	idCards,
	letters,
	sign,
];
