//! Unit runtime gabungan (T-293): satu proses untuk beberapa modul dengan
//! tingkat kepercayaan sama. Daftar layanan dibaca dari `EDUTREN_MODULE_SERVICES`
//! (dipisah koma), mis. `mod-accounting,mod-invoicing,mod-expenses`.

fn main() {
    edutren_module_host::run_from_env();
}
