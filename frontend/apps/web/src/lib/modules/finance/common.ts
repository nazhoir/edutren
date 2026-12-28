// Values shared by the finance module configurations.

export const notVoid = (r: Record<string, unknown>) =>
	r.status === "PAID" || r.status === "VOID" || r.status === "CREDITED"
		? "Tagihan lunas/void tidak dapat diubah; gunakan credit note (BR-FIN-01)."
		: Number(r.paid_minor) > 0
			? "Tagihan yang sudah dibayar sebagian tidak dapat diubah."
			: null;
