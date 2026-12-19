// Quasar CLI injects these client-side router/server flags (app-vite v3).
// They replace the old `process.env.SERVER` / `VUE_ROUTER_*` values.
interface ImportMetaEnv {
  readonly QUASAR_SERVER: boolean;
  readonly QUASAR_VUE_ROUTER_MODE: 'hash' | 'history' | 'abstract';
  readonly QUASAR_VUE_ROUTER_BASE: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
