// Client-side errors are still logged to the console (for diagnosis) but users
// only see a generic message: the original message must not leak internal details.
export const handleError = ({
	error,
	status,
	message,
}: {
	error: unknown;
	status: number;
	message: string;
}) => {
	console.error(`[sveltekit] ${status} ${message}`, error);
	return { message: "Terjadi kesalahan di aplikasi. Muat ulang halaman atau hubungi admin." };
};
