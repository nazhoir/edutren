//! Approval decision effects for the generic CRUD path.
//!
//! Master data changes through `/api/v1/rows` can be held as approval
//! requests (`mod_approval_policies`, a `202` reply). When such a request is approved,
//! the original payload is applied through [`edutren_core::generic_crud::apply_staged_change`] —
//! the allowlist and audit logic stays in one place in the core. This module only acts as
//! the bridge so the core does not depend on `mod-approvals` (GUIDELINE §5.4).
use edutren_core::{
    generic_crud::apply_staged_change as apply_change, middleware::AuthContext, state::AppState,
};
use edutren_shared::AppError;
use uuid::Uuid;

/// Apply a held change: `action` = `create`/`edit`/`delete`.
///
/// Returns `true` when a row changed; `false` when the data no longer exists or
/// has already changed so the change is skipped (e.g. the row was deleted first).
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
