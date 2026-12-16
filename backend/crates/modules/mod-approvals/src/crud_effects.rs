//! Efek keputusan approval untuk jalur CRUD generik.
//!
//! Perubahan data master lewat `/api/v1/rows` dapat ditahan menjadi permintaan
//! persetujuan (`mod_approval_policies`, balasan `202`). Saat permintaan itu disetujui,
//! payload asli diterapkan lewat [`postren_core::generic_crud::apply_staged_change`] —
//! logika allowlist dan audit tetap satu tempat di inti. Modul ini hanya menjadi
//! penghubung supaya inti tidak bergantung pada `mod-approvals` (GUIDELINE §5.4).
use postren_core::{
    generic_crud::apply_staged_change as apply_change, middleware::AuthContext, state::AppState,
};
use postren_shared::AppError;
use uuid::Uuid;

/// Terapkan perubahan yang ditahan: `action` = `create`/`edit`/`delete`.
///
/// Mengembalikan `true` bila baris berubah; `false` bila data sudah tidak ada atau
/// sudah berubah sehingga perubahan dilewati (mis. baris dihapus lebih dulu).
pub async fn apply_staged_change(
    state: &AppState,
    auth: &AuthContext,
    module_code: &str,
    table: &str,
    action: &str,
    entity_id: Uuid,
    payload: &serde_json::Value,
) -> Result<bool, AppError> {
    apply_change(state, auth, module_code, table, action, entity_id, payload).await
}
