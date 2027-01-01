// Values shared by the finance module configurations.

export const notVoid = (r: Record<string, unknown>) =>
	r.status === "PAID" || r.status === "VOID" || r.status === "CREDITED"
		? "Tagihan yang lunas atau batal tidak dapat diubah. Gunakan Koreksi tagihan."
		: Number(r.paid_minor) > 0
			? "Tagihan yang sudah dibayar sebagian tidak dapat diubah."
			: null;
