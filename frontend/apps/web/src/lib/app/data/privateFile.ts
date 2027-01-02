// Files of module records: stored privately on the server, kept in the row as `file:<id>`.
import { session } from "#lib";
import type { FilePurpose } from "../../shared/core/types";

const PREFIX = "file:";
/** Some browsers leave the type empty for these. */
const TYPE_BY_EXTENSION: Record<string, string> = {
	epub: "application/epub+zip",
	mp3: "audio/mpeg",
	pdf: "application/pdf",
};

export function isFileRef(value: unknown): value is string {
	return typeof value === "string" && value.startsWith(PREFIX);
}

export function mimeOf(file: { name: string; type: string }): string {
	const extension = file.name.split(".").pop()?.toLowerCase() ?? "";
	return TYPE_BY_EXTENSION[extension] ?? file.type;
}

export function readDataUrl(file: File): Promise<string> {
	return new Promise((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () => resolve(String(reader.result ?? ""));
		reader.onerror = () => reject(new Error("Berkas gagal dibaca."));
		reader.readAsDataURL(file);
	});
}

/** What an upload route reads. */
export const fileBody = async (file: File) => ({
	file_name: file.name,
	mime_type: mimeOf(file),
	content_base64: await readDataUrl(file),
});

/** Store a file and return the reference to keep in the row. */
export async function uploadFile(
	file: File,
	purpose: FilePurpose = "ACADEMIC_ATTACHMENT",
): Promise<string> {
	const stored = await session.client.uploadPrivateFile({
		purpose,
		...(await fileBody(file)),
	});
	return `${PREFIX}${stored.id}`;
}

/** Download through a link that is valid for a few minutes and recorded in the audit log. */
export async function downloadFile(ref: string): Promise<void> {
	const link = await session.client.privateFileLink(ref.slice(PREFIX.length));
	const anchor = document.createElement("a");
	anchor.href = link.url;
	anchor.download = "";
	anchor.click();
}
