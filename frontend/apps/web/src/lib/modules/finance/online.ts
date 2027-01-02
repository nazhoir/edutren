// Online payments: the school's own providers, which way to pay goes through whom, and the
// payment page of one bill.

import { enumLabel } from "../../shared/core/labels";

export type ProviderCode = "MIDTRANS" | "XENDIT" | "DOKU";
export type GroupCode = "QRIS" | "VA" | "EWALLET" | "RETAIL" | "CARD";

export interface GatewayConnection {
	mode: "TEST" | "LIVE";
	key_hint: string;
	status: "ACTIVE" | "ERROR";
	last_error: string | null;
	checked_at: string;
	/** When the provider last reported a payment here. */
	notified_at: string | null;
	/** Empty when this server has no public address. */
	notify_url: string | null;
	open_payments: number;
}

export interface ProviderStatus {
	provider: ProviderCode;
	label: string;
	connection: GatewayConnection | null;
}

export interface ChannelSetting {
	method: string;
	label: string;
	group: GroupCode;
	providers: ProviderCode[];
	/** Who it goes through now; empty while it is off. */
	provider: ProviderCode | null;
}

export interface OnlineChannel {
	method: string;
	label: string;
	group: GroupCode;
	provider: string;
	test: boolean;
}

/** `GET /api/v1/invoicing/gateways` */
export interface GatewaySettings {
	providers: ProviderStatus[];
	channels: ChannelSetting[];
	from_foundation: OnlineChannel[];
}

/** One payment page of a bill. */
export interface Charge {
	id: string;
	method: string | null;
	channel: GroupCode;
	amount_minor: number;
	status: "PENDING" | "PAID" | "EXPIRED" | "FAILED" | "UNAPPLIED";
	payment_url: string | null;
	expires_at: string | null;
	note: string | null;
}

export const GROUPS: { code: GroupCode; label: string; hint: string }[] = [
	{ code: "QRIS", label: "QRIS", hint: "Pindai dengan aplikasi bank atau e-wallet apa pun" },
	{ code: "VA", label: "Virtual account", hint: "Transfer ke nomor khusus lewat bank yang dipilih" },
	{ code: "EWALLET", label: "E-wallet", hint: "Bayar dari aplikasi dompet digital" },
	{ code: "RETAIL", label: "Minimarket", hint: "Tunjukkan kode bayar di kasir" },
	{ code: "CARD", label: "Kartu", hint: "Kartu kredit atau debit" },
];

const withLabels = (codes: readonly string[]) =>
	codes.map((value) => ({ value, label: enumLabel(value) }));

/** Stored as plain codes, so lists need these to show a name. Same codes as `channels.rs`. */
export const PROVIDER_OPTIONS = withLabels(["MIDTRANS", "XENDIT", "DOKU"]);
export const METHOD_OPTIONS = withLabels([
	"QRIS",
	"VA_BCA",
	"VA_BRI",
	"VA_BNI",
	"VA_MANDIRI",
	"VA_BSI",
	"VA_PERMATA",
	"VA_CIMB",
	"VA_DANAMON",
	"VA_BTN",
	"VA_BJB",
	"VA_MUAMALAT",
	"GOPAY",
	"OVO",
	"DANA",
	"SHOPEEPAY",
	"LINKAJA",
	"ALFAMART",
	"INDOMARET",
	"CARD",
]);

/** The channels per group, without the groups that have none. */
export const grouped = <T extends { group: GroupCode }>(channels: readonly T[]) =>
	GROUPS.map((group) => ({
		...group,
		channels: channels.filter((channel) => channel.group === group.code),
	})).filter(({ channels: found }) => found.length > 0);

/** Which provider handles each way to pay; a way that is off is left out. */
export type Choice = Record<string, ProviderCode>;

export const choiceOf = (channels: readonly ChannelSetting[]): Choice =>
	Object.fromEntries(
		channels.flatMap(({ method, provider }) =>
			provider ? [[method, provider]] : [],
		),
	);

/** Connected providers that have this way to pay, in the order the server prefers them. */
export const candidates = (
	channel: ChannelSetting,
	connected: readonly ProviderCode[],
): ProviderCode[] =>
	channel.providers.filter((provider) => connected.includes(provider));

/** Switches every way to pay on that a connected provider has, and keeps what was chosen. */
export function allOn(
	channels: readonly ChannelSetting[],
	connected: readonly ProviderCode[],
	choice: Choice,
): Choice {
	const next = { ...choice };
	for (const channel of channels) {
		const [first] = candidates(channel, connected);
		if (first) next[channel.method] ??= first;
	}
	return next;
}

/** What was saved with the changes on top; `null` is off, and a provider that is gone is dropped. */
export const withEdits = (
	saved: Choice,
	edits: Record<string, ProviderCode | null>,
	connected: readonly ProviderCode[],
): Choice =>
	Object.fromEntries(
		Object.entries({ ...saved, ...edits }).flatMap(([method, provider]) =>
			provider && connected.includes(provider) ? [[method, provider]] : [],
		),
	);

export const sameChoice = (a: Choice, b: Choice): boolean => {
	const methods = Object.keys(a);
	return (
		methods.length === Object.keys(b).length &&
		methods.every((method) => a[method] === b[method])
	);
};

export const choiceBody = (choice: Choice) => ({
	channels: Object.entries(choice).map(([method, provider]) => ({
		method,
		provider,
	})),
});

interface KeyField {
	name: "client_id" | "secret" | "callback_token";
	label: string;
	placeholder?: string;
}

/** What a school copies from each provider's dashboard, and where it stands there. */
export const PROVIDER_GUIDE: Record<
	ProviderCode,
	{ dashboard: string; where: string; fields: KeyField[]; notify: string }
> = {
	MIDTRANS: {
		dashboard: "https://dashboard.midtrans.com",
		where: "Di dashboard Midtrans, pilih Sandbox atau Production, lalu buka Settings, Access Keys. Salin Server Key.",
		fields: [{ name: "secret", label: "Server Key" }],
		notify: "Alamat ini dikirim otomatis di setiap pembayaran, jadi tidak perlu diatur di Midtrans.",
	},
	XENDIT: {
		dashboard: "https://dashboard.xendit.co",
		where: "Di dashboard Xendit, pilih Test atau Live. Buat Secret Key di Settings, API Keys dengan izin Write untuk Money-in. Webhook Verification Token ada di Settings, Webhooks.",
		fields: [
			{ name: "secret", label: "Secret Key" },
			{ name: "callback_token", label: "Webhook Verification Token" },
		],
		notify: "Tempel alamat ini di dashboard Xendit: Settings, Webhooks, bagian Invoices paid. Tanpa itu pembayaran baru tercatat saat status diperiksa berkala.",
	},
	DOKU: {
		dashboard: "https://dashboard.doku.com",
		where: "Di dashboard DOKU, buka Integration, API Keys. Salin Client ID dan Secret Key.",
		fields: [
			{ name: "client_id", label: "Client ID", placeholder: "BRN-…" },
			{ name: "secret", label: "Secret Key" },
		],
		notify: "Alamat ini dikirim otomatis di setiap pembayaran, jadi tidak perlu diatur di DOKU.",
	},
};

/** The page can still be paid on; a minute is kept for getting there. */
export const isOpen = (charge: Charge | null, now = Date.now()): boolean =>
	charge?.status === "PENDING" &&
	Boolean(charge.payment_url) &&
	(!charge.expires_at || Date.parse(charge.expires_at) - now > 60_000);

/** Online payments take whole rupiah only. */
export function onlineProblem(
	amount: number,
	due: number,
	method: string,
): string | null {
	if (amount <= 0) return "Isi nominal yang dibayar.";
	if (amount > due) return "Nominal melebihi sisa tagihan.";
	if (amount % 100 !== 0) return "Isi rupiah bulat, tanpa sen.";
	return method ? null : "Pilih cara bayarnya.";
}
