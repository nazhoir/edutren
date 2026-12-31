// Opens the exam room: the attempt starts on the server first, unless it is already running.
import { session } from "#lib";
import { goto } from "$app/navigation";

export async function startExam(
	home: string,
	sessionId: string,
	token: string | null,
	running = false,
): Promise<void> {
	if (!running)
		await session.client.apiWrite(
			`/portal/cbt/sessions/${encodeURIComponent(sessionId)}/attempts`,
			{ method: "POST", body: JSON.stringify(token ? { token } : {}) },
		);
	await goto(`${home}/exams/${sessionId}`);
}
