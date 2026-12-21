/**
 * The client address, or `undefined` when it cannot be determined.
 *
 * With `ADDRESS_HEADER` set, adapter-node throws when the request lacks that header
 * (for example when the server is opened directly by IP before a reverse proxy is in
 * place). The request must still go through; the API then falls back to the socket
 * address of this web server.
 */
export function safeClientAddress(
	getAddress: () => string,
): string | undefined {
	try {
		const address = getAddress().trim();
		return address || undefined;
	} catch {
		return undefined;
	}
}
