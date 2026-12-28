import type { ModuleUi } from "../types";
import { aiAssistant } from "./ai_assistant";
import { alumni } from "./alumni";
import { cooperative } from "./cooperative";
import { dapodikEmis } from "./dapodik_emis";
import { frontOffice } from "./front_office";
import { googleWorkspace } from "./google_workspace";
import { guestHouse } from "./guest_house";
import { installments } from "./installments";
import { kiosk } from "./kiosk";
import { obe } from "./obe";
import { openApi } from "./open_api";
import { parentShop } from "./parent_shop";
import { transport } from "./transport";
import { whatsapp } from "./whatsapp";
import { ziswaf } from "./ziswaf";

export const SERVICE_MODULES: ModuleUi[] = [
	alumni,
	installments,
	ziswaf,
	cooperative,
	parentShop,
	guestHouse,
	kiosk,
	transport,
	frontOffice,
	obe,
	openApi,
	dapodikEmis,
	whatsapp,
	aiAssistant,
	googleWorkspace,
];
