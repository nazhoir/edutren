// App-wide confirmation. Replaces the browser's `confirm()` so questions look the same on
// every page, follow the theme, and name the action on the button.

export interface ConfirmRequest {
	title: string;
	message?: string;
	/** The verb on the button, e.g. "Hapus". */
	confirmLabel?: string;
	cancelLabel?: string;
	tone?: "danger" | "primary";
}

interface Pending extends ConfirmRequest {
	resolve: (accepted: boolean) => void;
}

let pending = $state.raw<Pending | null>(null);

export const confirmState = {
	get current(): ConfirmRequest | null {
		return pending;
	},
};

export function confirmDialog(request: ConfirmRequest): Promise<boolean> {
	pending?.resolve(false);
	return new Promise((resolve) => {
		pending = { ...request, resolve };
	});
}

export function answerConfirm(accepted: boolean) {
	const current = pending;
	pending = null;
	current?.resolve(accepted);
}
