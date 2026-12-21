//! Combined runtime unit: one process for several modules with the
//! same trust tier. The service list is read from `EDUTREN_MODULE_SERVICES`
//! (comma-separated), e.g. `mod-accounting,mod-invoicing,mod-expenses`.

fn main() {
    edutren_module_host::run_from_env();
}
