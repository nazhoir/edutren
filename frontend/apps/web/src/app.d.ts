// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
  namespace App {
    // interface Error {}
    interface Locals {
      /** Ada cookie sesi (access/refresh); belum tentu sah. Diisi `hooks.server.ts`. */
      sessionHint: boolean;
    }
    interface PageData {
      /** Lihat `Locals.sessionHint`; dipakai sebelum hidrasi sesi selesai. */
      sessionHint?: boolean;
    }
    // interface PageState {}
    // interface Platform {}
  }
}

export {};
