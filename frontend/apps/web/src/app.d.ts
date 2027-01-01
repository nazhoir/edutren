// See https://svelte.dev/docs/kit/types#app.d.ts
// for information about these interfaces
declare global {
  namespace App {
    // interface Error {}
    interface Locals {
      /** There is a session cookie (access/refresh); not necessarily valid. Set by `hooks.server.ts`. */
      sessionHint: boolean;
    }
    interface PageData {
      /** See `Locals.sessionHint`; used before session hydration finishes. */
      sessionHint?: boolean;
    }
    // interface PageState {}
    // interface Platform {}
  }
  interface Window {
    /** The page answers its own events; set by the root layout, read by `app.html`. */
    edutrenReady?: boolean;
    /** A form sent before that moment, waiting to be sent. */
    edutrenEarlyForm?: HTMLFormElement;
  }
}

export {};
