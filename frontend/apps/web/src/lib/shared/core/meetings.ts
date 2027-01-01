// Weekly meetings of a lecture class.
import { minutesToClock } from "./format";
import { DAY_NAMES } from "./labels";

export interface Meeting {
	/** 1 is Monday. */
	day_of_week: number | null;
	/** Minutes since midnight. */
	starts_minute: number | null;
	ends_minute: number | null;
	/** Empty when it is the room of the class. */
	room?: string | null;
}

export const asMeetings = (value: unknown): Meeting[] =>
	Array.isArray(value) ? (value as Meeting[]) : [];

/** Rooms are typed as "101" and as "Ruang 101"; both read the same here. */
export const roomText = (room: string | null | undefined): string =>
	room ? (/^\p{L}{3}/u.test(room) ? room : `Ruang ${room}`) : "";

/** "Senin 08.00–09.40" */
export const meetingTime = (one: Meeting): string =>
	`${DAY_NAMES[Number(one.day_of_week) % 7]} ${minutesToClock(one.starts_minute)}–${minutesToClock(one.ends_minute)}`;

/** "Senin 08.00–09.40, Ruang 101" */
export const meetingText = (one: Meeting): string =>
	[meetingTime(one), roomText(one.room)].filter(Boolean).join(", ");

const missing = (value: unknown) =>
	value === null || value === undefined || value === "";

const empty = (one: Meeting) =>
	missing(one.day_of_week) &&
	missing(one.starts_minute) &&
	missing(one.ends_minute) &&
	!one.room?.trim();

/** Rows someone added and left empty are not meetings. */
export const filledMeetings = (value: unknown): Meeting[] =>
	asMeetings(value)
		.filter((one) => !empty(one))
		.map((one) => ({ ...one, room: one.room?.trim() || null }));

/** Why these further meetings cannot be saved; the first meeting of the week is number 1. */
export function meetingsProblem(value: unknown): string | null {
	for (const [index, one] of asMeetings(value).entries()) {
		if (empty(one)) continue;
		const label = `Pertemuan ke-${index + 2}`;
		if (
			missing(one.day_of_week) ||
			missing(one.starts_minute) ||
			missing(one.ends_minute)
		)
			return `${label}: isi hari, jam mulai, dan jam selesai, atau hapus barisnya.`;
		if (Number(one.ends_minute) <= Number(one.starts_minute))
			return `${label}: jam selesai harus setelah jam mulai.`;
	}
	return null;
}

export const meetingsClash = (a: Meeting, b: Meeting): boolean =>
	a.day_of_week === b.day_of_week &&
	Number(a.starts_minute) < Number(b.ends_minute) &&
	Number(b.starts_minute) < Number(a.ends_minute);
