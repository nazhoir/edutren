import type { ModuleUi } from "../types";
import { ADMIN } from "./common";

export const aiAssistant: ModuleUi = {
	code: "ai_assistant",
	label: "Asisten AI",
	icon: "sparkles",
	description:
		"Tahap rencana: pengaturan siapa yang boleh bertanya dan batas pertanyaan harian. Asisten belum tersambung.",
	views: [
		{
			key: "pengaturan",
			table: "ai_settings",
			label: "Pengaturan",
			singular: "Pengaturan",
			icon: "settings",
			columns: ["allow_staff", "allow_guardians", "daily_question_limit"],
			...ADMIN,
			form: [
				{
					title: "Pengaturan asisten",
					fields: ["allow_staff", "allow_guardians", "daily_question_limit"],
				},
			],
		},
	],
};
