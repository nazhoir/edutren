// "Mulai ulang layanan" on the Server and module catalog pages.

interface RestartClient {
	restartServer(): Promise<unknown>;
	getModulePlacements(): Promise<unknown>;
}

const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

/** Restarts the API and resolves once it answers again: `false` when it still does not after a
 *  minute. Throws when the restart itself is refused. */
export async function restartAndWait(
	client: RestartClient,
	pause: (ms: number) => Promise<void> = wait,
): Promise<boolean> {
	await client.restartServer();
	// It stops after one second and is started again three seconds later.
	await pause(3000);
	for (let attempt = 0; attempt < 30; attempt++) {
		try {
			await client.getModulePlacements();
			return true;
		} catch {
			await pause(2000);
		}
	}
	return false;
}

export const RESTARTED = "Layanan sudah berjalan kembali.";
export const RESTART_SLOW =
	"Layanan belum menjawab setelah satu menit. Periksa di server: journalctl -u edutren -n 50";
