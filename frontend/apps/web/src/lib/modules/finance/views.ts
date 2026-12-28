import type { ModuleUi } from "../types";
import { accounting } from "./accounting";
import { expenses } from "./expenses";
import { invoicing } from "./invoicing";
import { wallet } from "./wallet";

export const FINANCE_MODULES: ModuleUi[] = [
	invoicing,
	accounting,
	expenses,
	wallet,
];
