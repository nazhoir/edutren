//! OpenAPI gabungan inti + modul yang terpasang (T-202).
//!
//! Modul tidak memakai anotasi `utoipa`, jadi kontraknya dibangkitkan dari kode
//! oleh `tools/analysis/gen_module_openapi.py` (per operasi: path, metode,
//! `x-edutren-module`, `x-edutren-permission`) dan dibekukan di
//! `module_openapi_paths.json`. Gateway hanya menyajikan modul yang diminta,
//! bukan seluruh katalog.

use std::collections::BTreeSet;

use edutren_shared::ModuleCode;
use serde_json::{Map, Value};
use utoipa::OpenApi;

use crate::CoreApiDoc;

const MODULE_PATHS: &str = include_str!("module_openapi_paths.json");

/// Dokumen OpenAPI `/api/docs/openapi.json`: path inti + modul `installed`.
///
/// `installed` adalah modul yang dilayani proses ini. Modul yang tidak
/// terpasang tidak menyumbang path maupun tag.
pub fn merged(installed: &[ModuleCode]) -> Value {
    let mut document = serde_json::to_value(CoreApiDoc::openapi())
        .expect("OpenAPI inti harus dapat diserialisasi");
    let catalog: Value =
        serde_json::from_str(MODULE_PATHS).expect("module_openapi_paths.json rusak");
    let selected: BTreeSet<&str> = installed.iter().map(|module| module.as_str()).collect();

    let core_tags = document
        .get("tags")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut tags: Vec<Value> = core_tags;
    let paths = document
        .get_mut("paths")
        .and_then(Value::as_object_mut)
        .expect("OpenAPI inti selalu punya paths");

    if let Some(modules) = catalog.get("modules").and_then(Value::as_object) {
        for (id, module) in modules {
            if !selected.contains(id.as_str()) {
                continue;
            }
            if let Some(module_paths) = module.get("paths").and_then(Value::as_object) {
                for (path, item) in module_paths {
                    // Path inti menang bila bertabrakan (mis. rute publik inti).
                    paths.entry(path.clone()).or_insert_with(|| item.clone());
                }
            }
            tags.push(serde_json::json!({
                "name": id,
                "description": module.get("prefix").and_then(Value::as_str).unwrap_or(id),
            }));
        }
    }
    document["tags"] = Value::Array(tags);
    document
}

/// Kunci izin manifest yang dipakai satu operasi, untuk uji silang.
pub fn permission_of(operation: &Map<String, Value>) -> Option<&str> {
    operation.get("x-edutren-permission")?.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;
    use edutren_shared::ALL_MODULES;

    #[test]
    fn only_installed_modules_are_documented() {
        let with_academic = merged(&[ModuleCode::Academic]);
        let paths = with_academic["paths"].as_object().unwrap();
        assert!(paths.contains_key("/api/v1/academic/periods"));
        assert!(
            !paths
                .keys()
                .any(|path| path.starts_with("/api/v1/employees/"))
        );

        let core_only = merged(&[]);
        assert!(
            !core_only["paths"]
                .as_object()
                .unwrap()
                .contains_key("/api/v1/academic/periods")
        );
    }

    #[test]
    fn every_module_operation_declares_module_and_permission() {
        let document = merged(&ALL_MODULES);
        let paths = document["paths"].as_object().unwrap();
        let mut module_operations = 0;
        for (path, item) in paths {
            for operation in item.as_object().unwrap().values() {
                if let Some(module) = operation.get("x-edutren-module").and_then(Value::as_str) {
                    module_operations += 1;
                    assert!(ALL_MODULES.iter().any(|code| code.as_str() == module));
                    let permission = permission_of(operation.as_object().unwrap());
                    if path.starts_with("/api/v1/public/") {
                        // Permukaan publik bertanda tangan/terbit, bukan izin staf.
                        assert!(permission.is_none(), "rute publik {path} memakai izin");
                        continue;
                    }
                    assert!(
                        permission.is_some_and(|key| key.starts_with(&format!("{module}."))),
                        "operasi {module} tanpa izin manifest"
                    );
                }
            }
        }
        assert!(module_operations > 300, "operasi modul terlalu sedikit");
    }

    #[test]
    fn core_paths_survive_the_merge() {
        let document = merged(&ALL_MODULES);
        assert!(
            document["paths"]
                .as_object()
                .unwrap()
                .contains_key("/api/v1/auth/login")
        );
        let tags = document["tags"].as_array().unwrap();
        assert!(tags.iter().any(|tag| tag["name"] == "academic"));
    }
}
