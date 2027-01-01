mod class_members;
mod group_roster;
mod promotions;
pub mod report_extras;
pub mod report_publish;
pub mod setup;
pub mod subject_catalog;
pub mod timetable;
mod timetable_solver;

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, header::CONTENT_TYPE},
    response::Response,
    routing::{get, post},
};
use chrono::{DateTime, NaiveDate, Utc};
use edutren_core::permissions::{Permission, require_permission, require_read_permission};
use edutren_core::{
    classes, db::begin_tenant_tx, foundation_basic::ensure_foundation_basic_writable,
    middleware::AuthContext, registry::ScopeType, state::AppState,
};
use edutren_shared::{
    ApiResponse, AppError, DocumentPdfQrEngine, FieldError, KeysetQuery, PaginatedResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;

mod assessment;
mod grading;
mod periods;
mod portal;
mod report_cards;
mod report_periods;
mod schedules;
mod scope;
mod structure;
mod teaching_assignments;

pub use assessment::*;
pub use grading::*;
pub use periods::*;
pub use portal::*;
pub use report_cards::*;
pub use report_periods::*;
pub use schedules::*;
pub use scope::*;
pub use structure::*;
pub use teaching_assignments::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(setup::router())
        .merge(promotions::router())
        .merge(report_extras::router())
        .merge(report_publish::router())
        .merge(subject_catalog::router())
        .merge(timetable::router())
        .route("/periods", get(list_periods).post(create_period))
        .route("/periods/{id}", axum::routing::patch(update_period))
        .route("/periods/{id}/activate", post(activate_period))
        .route(
            "/grade-levels",
            get(list_grade_levels).post(create_grade_level),
        )
        .route(
            "/specializations",
            get(list_specializations).post(create_specialization),
        )
        .route("/curricula", get(list_curricula).post(create_curriculum))
        .route(
            "/study-groups",
            get(list_study_groups).post(create_study_group),
        )
        .route(
            "/study-groups/{id}/members",
            get(list_members)
                .post(join_group)
                .patch(class_members::save_class_members),
        )
        .route(
            "/study-groups/{id}/roster",
            get(class_members::show_class_roster),
        )
        .route(
            "/study-groups/{id}/members/{student_id}",
            axum::routing::delete(leave_group),
        )
        .route("/schedules", get(list_schedules).post(create_schedule))
        .route("/schedules/{id}/substitutions", post(create_substitution))
        .route(
            "/grade-components",
            get(list_components).post(create_component),
        )
        .route(
            "/grade-components/{id}",
            axum::routing::patch(update_component).delete(delete_component),
        )
        .route("/grade-rules", get(list_grade_rules).put(save_grade_rules))
        .route(
            "/learning-objectives",
            get(list_learning_objectives).post(create_learning_objective),
        )
        .route(
            "/learning-objectives/{id}",
            axum::routing::patch(update_learning_objective).delete(delete_learning_objective),
        )
        .route(
            "/grade-components/{id}/scores",
            get(list_scores).post(upsert_score),
        )
        .route(
            "/teaching-assignments",
            get(list_teaching_assignments).post(create_teaching_assignment),
        )
        .route("/teaching-assignments/mine", get(list_my_classes))
        .route(
            "/teaching-assignments/{id}/members",
            get(list_teaching_group_members).put(set_teaching_group_members),
        )
        .route(
            "/teaching-assignments/{id}/roster",
            get(group_roster::show_group_roster).put(group_roster::save_group_roster),
        )
        .route("/scores", get(list_all_scores))
        .route("/remedial-logs", get(list_remedial_logs))
        .route(
            "/report-templates",
            get(list_report_templates).post(create_report_template),
        )
        .route(
            "/report-cards",
            get(list_report_cards).post(create_report_card),
        )
        .route("/report-cards/{id}/dispensations", post(grant_dispensation))
        .route("/report-cards/{id}/print", get(report_card_print))
        .route(
            "/report-periods",
            get(list_report_periods).post(create_report_period),
        )
        .route(
            "/report-periods/{id}",
            get(get_report_period)
                .patch(update_report_period)
                .delete(delete_report_period),
        )
        .route("/report-periods/{id}/pdf", get(report_period_pdf))
}

/// Student & guardian portal routes: only own/children's grades, KHS, schedules, KRS, and report
/// cards. The actor identity always comes from the token.
pub fn portal_router() -> Router<AppState> {
    Router::new()
        .route("/grades", get(portal_grades))
        .route("/semesters", get(portal_semesters))
        .route("/schedules", get(portal_schedules))
        .route("/classes", get(portal_classes))
        .route("/krs", get(portal_krs))
        .route("/report-cards", get(portal_report_cards))
        .route("/report-cards/{id}/print", get(portal_report_card_print))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_bounds_text() {
        assert_eq!(clean_text("  VII A  ", 40), Some("VII A".to_string()));
        assert_eq!(clean_text("   ", 40), None);
        assert_eq!(clean_text(&"a".repeat(41), 40), None);
        assert_eq!(clean_text(&"é".repeat(40), 40).unwrap().chars().count(), 40);
    }

    #[test]
    fn parses_iso_dates_only() {
        assert_eq!(
            parse_date("2026-07-01", "starts_on").unwrap(),
            NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()
        );
        assert!(parse_date("01-07-2026", "starts_on").is_err());
    }

    #[test]
    fn normalizes_group_types() {
        assert_eq!(
            parse_group_type("primary_homeroom").unwrap(),
            "PRIMARY_HOMEROOM"
        );
        assert_eq!(
            parse_group_type("Elective_Moving_Class").unwrap(),
            "ELECTIVE_MOVING_CLASS"
        );
        assert!(parse_group_type("HOMEROOM").is_err());
    }

    #[test]
    fn parses_clock_times() {
        assert_eq!(parse_minutes("07:30", "starts_at").unwrap(), 450);
        assert_eq!(parse_minutes(" 23:59 ", "ends_at").unwrap(), 1439);
        assert!(parse_minutes("24:00", "starts_at").is_err());
        assert!(parse_minutes("7.30", "starts_at").is_err());
    }

    #[test]
    fn normalizes_framework_types() {
        assert_eq!(parse_framework_type(" merdeka ").unwrap(), "MERDEKA");
        assert_eq!(
            parse_framework_type("obe_higher_ed").unwrap(),
            "OBE_HIGHER_ED"
        );
        assert!(parse_framework_type("IB").is_err());
    }

    #[test]
    fn enforces_quota_range() {
        assert_eq!(parse_quota(None).unwrap(), 32);
        assert_eq!(parse_quota(Some(1)).unwrap(), 1);
        assert!(parse_quota(Some(0)).is_err());
        assert!(parse_quota(Some(201)).is_err());
    }

    #[test]
    fn remedial_policy_computes_final_score() {
        assert_eq!(final_score("HIGHEST", 75, &[60.0, 80.0]), 80.0);
        assert_eq!(final_score("HIGHEST_SCORE", 75, &[60.0, 80.0]), 80.0);
        assert_eq!(final_score("CAPPED_KKM", 75, &[60.0, 80.0]), 75.0);
        assert_eq!(final_score("CAPPED_AT_KKM", 75, &[60.0, 80.0]), 75.0);
        assert_eq!(final_score("CAPPED_KKM", 75, &[60.0, 70.0]), 70.0);
        assert_eq!(final_score("CAPPED_KKM", 75, &[80.0, 90.0]), 90.0);
        assert_eq!(final_score("AVERAGE", 75, &[60.0, 80.0]), 70.0);
        assert_eq!(final_score("AVERAGE", 75, &[60.0, 70.0, 80.0]), 70.0);
        assert_eq!(final_score("AVERAGE", 75, &[50.0, 50.0, 80.0]), 60.0);
        assert_eq!(normalize_remedial_policy("highest_score"), Some("HIGHEST"));
        assert_eq!(
            normalize_remedial_policy("capped_at_kkm"),
            Some("CAPPED_KKM")
        );
        assert_eq!(normalize_remedial_policy("lain"), None);
    }
}
