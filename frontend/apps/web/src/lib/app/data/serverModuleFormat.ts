// Generic cell formatting for package module tables (`ServerModuleView`).
import { autoDateId, num } from "../../shared/core/format";

const ISO_DATE = /^\d{4}-\d{2}-\d{2}(T[\d:.]+(Z|[+-]\d{2}:?\d{2})?)?$/;

export function formatCell(value: unknown): string {
	if (value === null || value === undefined || value === "") return "—";
	if (typeof value === "boolean") return value ? "Ya" : "Tidak";
	if (typeof value === "number") return num(value);
	if (typeof value === "string") {
		if (ISO_DATE.test(value)) {
			const date = new Date(value);
			if (!Number.isNaN(date.getTime())) return autoDateId(value);
		}
		return value;
	}
	return JSON.stringify(value);
}
