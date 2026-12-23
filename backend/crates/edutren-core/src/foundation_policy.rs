//! What a Foundation admin may do inside module data.
//!
//! `FOUNDATION_ADMIN` satisfies the `ADMIN` role token, so on its own it would hold every
//! permission. A Foundation supervises: daily records belong to the institution's staff, and the
//! Foundation reads them and decides what is submitted to it. The rule is applied once, where
//! every staff module request passes (`module_guard`, the sidecar dispatcher, and the generic
//! `/rows` routes), so a handler cannot forget it.
//!
//! It also applies to the instance owner while the active role is `FOUNDATION_ADMIN`: the owner
//! switches to an institution role to do institution work. Core routes (users, settings, modules,
//! license) are not module routes and stay fully available.
//!
//! The UI mirror is `frontend/apps/web/src/lib/shared/core/foundationPolicy.ts`; a test there
//! compares it with [`MODULE_ACCESS`], [`DECISIONS`], and [`FOUNDATION_DATA`].

use axum::http::Method;
use edutren_shared::AppError;

use crate::{
    foundation_basic::is_foundation_basic_table,
    middleware::{AuthContext, ContextScopeType},
};

pub const FOUNDATION_ADMIN: &str = "FOUNDATION_ADMIN";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoundationAccess {
    /// Read, plus the module's decisions listed in [`DECISIONS`].
    View,
    /// Full access in the Foundation's own workspace; `View` inside an institution.
    Own,
    /// Sensitive personal notes: not even readable.
    Closed,
}

/// Modules without a row are `View`, so a new module starts with the safe choice.
pub const MODULE_ACCESS: &[(&str, FoundationAccess)] = &[
    ("accounting", FoundationAccess::Own),
    ("ai_assistant", FoundationAccess::Own),
    ("approvals", FoundationAccess::Own),
    ("blog", FoundationAccess::Own),
    ("cooperative", FoundationAccess::Own),
    ("counseling", FoundationAccess::Closed),
    ("employees", FoundationAccess::Own),
    ("google_workspace", FoundationAccess::Own),
    ("health", FoundationAccess::Closed),
    ("id_cards", FoundationAccess::Own),
    ("letters", FoundationAccess::Own),
    ("open_api", FoundationAccess::Own),
    ("sign", FoundationAccess::Own),
    ("website", FoundationAccess::Own),
    ("whatsapp", FoundationAccess::Own),
    ("ziswaf", FoundationAccess::Own),
];

/// Write routes a Foundation admin keeps in `View` modules: decisions on submitted records,
/// and requests about themselves. `(method, path under /api/v1)`; `{}` matches one segment.
pub const DECISIONS: &[(&str, &str)] = &[
    ("POST", "approvals/{}/decide"),
    ("POST", "expenses"),
    ("POST", "installments/{}/status"),
    ("POST", "letters/dispositions/{}/status"),
    ("POST", "letters/{}/sign"),
    ("POST", "lppm/activities/{}/status"),
    ("POST", "lppm/grants/{}/status"),
    ("POST", "payroll/runs/{}/post"),
    ("POST", "qa/accreditations/{}/status"),
    ("POST", "qa/cycles/{}/status"),
    ("POST", "qa/findings/{}/status"),
    ("POST", "qa/ptk/{}/verify"),
    ("POST", "recruitment/{}/stage"),
    ("POST", "sign/{}/sign"),
    ("PATCH", "students/ppdb-applications/{}"),
    ("POST", "students/transfers/{}/status"),
    ("POST", "time_off/requests"),
    ("POST", "time_off/requests/{}/decide"),
];

/// Write routes for the basic academic data the Foundation sets for its institutions. Open only
/// in the Foundation's own workspace. The generic path is matched by table, see
/// [`crate::foundation_basic::FOUNDATION_BASIC_TABLES`].
pub const FOUNDATION_DATA: &[(&str, &str)] = &[
    ("POST", "academic/years"),
    ("POST", "academic/years/{}/activate"),
    ("POST", "academic/periods"),
    ("PATCH", "academic/periods/{}"),
    ("POST", "academic/periods/{}/activate"),
    ("POST", "academic/subjects"),
    ("PUT", "academic/subjects/{}/institutions"),
    ("POST", "academic/subject-catalog/adopt"),
    ("POST", "academic/grade-levels"),
    ("POST", "academic/specializations"),
    ("POST", "academic/curricula"),
    ("POST", "academic/calendar-events"),
];

pub fn module_access(module: &str) -> FoundationAccess {
    MODULE_ACCESS
        .iter()
        .find(|(code, _)| *code == module)
        .map_or(FoundationAccess::View, |(_, access)| *access)
}

fn segments(path: &str) -> Vec<&str> {
    path.strip_prefix("/api/v1/")
        .unwrap_or(path)
        .split('/')
        .filter(|s| !s.is_empty())
        .collect()
}

fn listed(routes: &[(&str, &str)], method: &Method, path: &str) -> bool {
    let segments = segments(path);
    routes.iter().any(|(verb, pattern)| {
        let wanted: Vec<&str> = pattern.split('/').collect();
        method.as_str() == *verb
            && wanted.len() == segments.len()
            && wanted
                .iter()
                .zip(&segments)
                .all(|(want, got)| *want == "{}" || want == got)
    })
}

fn is_foundation_data(method: &Method, path: &str) -> bool {
    match segments(path).as_slice() {
        ["rows", module, table] | ["rows", module, table, _] => {
            is_foundation_basic_table(module, table)
        }
        _ => listed(FOUNDATION_DATA, method, path),
    }
}

/// Checks one module request of the active role. Other roles pass untouched.
pub fn authorize(
    auth: &AuthContext,
    module: &str,
    method: &Method,
    path: &str,
) -> Result<(), AppError> {
    if !auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.eq_ignore_ascii_case(FOUNDATION_ADMIN))
    {
        return Ok(());
    }
    let access = module_access(module);
    if access == FoundationAccess::Closed {
        return Err(AppError::forbidden(
            "FOUNDATION_ADMIN_NO_ACCESS",
            Some("FR-CORE-01"),
            "Catatan konseling dan kesehatan bersifat rahasia dan hanya dapat dibuka petugas lembaga.",
        ));
    }
    if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
        return Ok(());
    }
    // Without a context type the token predates typed contexts; the scope columns still tell
    // whether an institution is open.
    let in_foundation = match auth.ctx_type {
        Some(ctx) => ctx == ContextScopeType::Foundation,
        None => auth.institution_id.is_none(),
    };
    if in_foundation && (access == FoundationAccess::Own || is_foundation_data(method, path)) {
        return Ok(());
    }
    if listed(DECISIONS, method, path) {
        return Ok(());
    }
    Err(AppError::forbidden(
        "FOUNDATION_ADMIN_READ_ONLY",
        Some("FR-CORE-01"),
        "Admin yayasan hanya dapat melihat dan menyetujui di modul ini. Pengisian dan perubahan data dilakukan petugas dengan peran yang sesuai, misalnya Admin Lembaga, Bendahara, atau SDM.",
    ))
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn auth(ctx: ContextScopeType, role: &str) -> AuthContext {
        let mut auth = AuthContext::system(Uuid::now_v7(), None, Some(Uuid::now_v7()));
        auth.ctx_type = Some(ctx);
        auth.role_code = Some(role.to_string());
        // The rule also binds the instance owner while this role is active.
        auth.is_superadmin = true;
        auth
    }

    fn allowed(ctx: ContextScopeType, module: &str, method: Method, path: &str) -> bool {
        authorize(&auth(ctx, FOUNDATION_ADMIN), module, &method, path).is_ok()
    }

    #[test]
    fn institution_records_are_read_only() {
        let foundation = ContextScopeType::Foundation;
        for (module, path) in [
            ("students", "/api/v1/students"),
            ("academic", "/api/v1/academic/study-groups"),
            ("invoicing", "/api/v1/invoicing"),
            ("payroll", "/api/v1/payroll/runs"),
            ("module_from_a_package", "/api/v1/module_from_a_package"),
        ] {
            assert!(allowed(foundation, module, Method::GET, path), "{module}");
            assert!(!allowed(foundation, module, Method::POST, path), "{module}");
        }
        assert!(!allowed(
            foundation,
            "students",
            Method::PATCH,
            "/api/v1/rows/students/mod_students/1"
        ));
    }

    #[test]
    fn basic_academic_data_is_written_in_the_foundation_workspace() {
        for (method, path) in [
            (Method::POST, "/api/v1/academic/subjects"),
            (Method::POST, "/api/v1/academic/years/7/activate"),
            (Method::PATCH, "/api/v1/academic/periods/7"),
            (Method::PATCH, "rows/academic/edu_subjects/7"),
            (Method::DELETE, "rows/academic/edu_grade_levels/7"),
        ] {
            let write = |ctx| allowed(ctx, "academic", method.clone(), path);
            assert!(write(ContextScopeType::Foundation), "{path}");
            assert!(!write(ContextScopeType::Institution), "{path}");
        }
        for path in [
            "rows/academic/edu_rooms",
            "rows/students/mod_students",
            "rows/students/edu_subjects",
        ] {
            assert!(
                !allowed(ContextScopeType::Foundation, "academic", Method::POST, path),
                "{path}"
            );
        }
    }

    #[test]
    fn decisions_stay_open() {
        let institution = ContextScopeType::Institution;
        assert!(allowed(
            institution,
            "payroll",
            Method::POST,
            "/api/v1/payroll/runs/7/post"
        ));
        assert!(!allowed(
            institution,
            "payroll",
            Method::POST,
            "/api/v1/payroll/runs/7/calculate"
        ));
        assert!(allowed(
            institution,
            "admissions",
            Method::PATCH,
            "/api/v1/students/ppdb-applications/7"
        ));
        assert!(allowed(
            institution,
            "approvals",
            Method::POST,
            "/api/v1/approvals/7/decide"
        ));
    }

    #[test]
    fn own_modules_are_full_only_in_the_foundation_workspace() {
        let path = "/api/v1/employees";
        assert!(allowed(
            ContextScopeType::Foundation,
            "employees",
            Method::POST,
            path
        ));
        assert!(!allowed(
            ContextScopeType::Institution,
            "employees",
            Method::POST,
            path
        ));
    }

    #[test]
    fn confidential_notes_are_closed() {
        for module in ["counseling", "health"] {
            assert!(!allowed(
                ContextScopeType::Institution,
                module,
                Method::GET,
                "/api/v1/counseling/cases"
            ));
        }
    }

    #[test]
    fn other_roles_are_untouched() {
        for role in ["INSTITUTION_ADMIN", "TREASURER", "HR"] {
            assert!(
                authorize(
                    &auth(ContextScopeType::Institution, role),
                    "students",
                    &Method::POST,
                    "/api/v1/students"
                )
                .is_ok()
            );
        }
    }

    #[test]
    fn listed_modules_exist() {
        for (code, _) in MODULE_ACCESS {
            assert!(
                edutren_shared::ModuleCode::parse(code).is_some(),
                "{code} bukan kode modul"
            );
        }
    }
}
