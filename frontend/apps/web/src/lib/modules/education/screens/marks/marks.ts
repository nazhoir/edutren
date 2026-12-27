// Shapes and small rules of a sheet that marks a whole class at once.
export interface MarkStudent {
	student_id: string;
	full_name: string;
	nis: string | null;
	mark: string | null;
	note: string | null;
}

export interface Sheet {
	title: string;
	students: MarkStudent[];
}

export interface Choice {
	value: string;
	label: string;
	/** Written on the button when the label is too long for it. */
	short?: string;
}

/** For screen readers: starts with what the button shows. */
export const spoken = ({ label, short }: Choice): string =>
	short ? `${short}, ${label}` : label;

export interface Entry {
	mark: string | null;
	note: string;
}

export type Entries = Record<string, Entry>;

/** One line of the save; without `mark` the stored one is removed. */
export interface MarkChange {
	student_id: string;
	mark: string | null;
	note: string | null;
}

export const entriesOf = (sheet: Sheet): Entries =>
	Object.fromEntries(
		sheet.students.map(({ student_id, mark, note }) => [
			student_id,
			{ mark, note: note ?? "" },
		]),
	);

/** Only what changed is sent, so two teachers can fill one class at the same time. */
export function changesOf(sheet: Sheet, entries: Entries): MarkChange[] {
	return sheet.students.flatMap((student) => {
		const entry = entries[student.student_id];
		if (!entry) return [];
		// A note belongs to its mark and goes with it.
		const note = entry.mark ? entry.note.trim() || null : null;
		return entry.mark === student.mark && note === (student.note || null)
			? []
			: [{ student_id: student.student_id, mark: entry.mark, note }];
	});
}

/** Gives every student without a mark the same one; marks already chosen stay. */
export const fillEmpty = (entries: Entries, mark: string): Entries =>
	Object.fromEntries(
		Object.entries(entries).map(([id, entry]) => [
			id,
			entry.mark ? entry : { ...entry, mark },
		]),
	);

export const filled = (entries: Entries): number =>
	Object.values(entries).filter(({ mark }) => mark).length;
