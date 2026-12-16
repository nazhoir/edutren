//! Unit runtime gabungan (T-293): satu proses untuk beberapa modul dengan
//! tingkat kepercayaan sama. Daftar layanan dibaca dari `POSTREN_MODULE_SERVICES`
//! (dipisah koma), mis. `mod-accounting,mod-invoicing,mod-expenses`.

fn main() {
    postren_module_host::run_from_env();
}
