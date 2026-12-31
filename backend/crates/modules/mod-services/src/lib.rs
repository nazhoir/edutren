//! Small modules from the list of 63 Edutren modules that need no outside services.
//!
//! One crate serves several module codes (like `mod-qa` for SPMI + LPPM):
//! each module has its own router, API prefix, `m_<code>` schema, tables, and
//! `module_guard` gate. Routers are written in this file so the route inventory
//! (`tools/analysis/inventory.py`) reads them; handlers live in per-module files.

use axum::{
    Router,
    routing::{get, post},
};
use edutren_core::state::AppState;

pub mod alumni;
pub mod common;
pub mod cooperative;
pub mod front_office;
pub mod guest_house;
pub mod installments;
pub mod kiosk;
pub mod kiosk_screen;
pub mod obe;
pub mod open_api;
pub mod parent_shop;
pub mod transport;
pub mod ziswaf;

/// `/api/v1/alumni`
pub fn alumni_router() -> Router<AppState> {
    Router::new()
        .route("/", get(alumni::list_alumni).post(alumni::create_alumni))
        .route("/summary", get(alumni::alumni_summary))
        .route(
            "/posts",
            get(alumni::list_alumni_posts).post(alumni::create_alumni_post),
        )
        .route("/posts/{id}/status", post(alumni::set_alumni_post_status))
}

/// `/api/v1/installments`
pub fn installments_router() -> Router<AppState> {
    Router::new()
        .route(
            "/",
            get(installments::list_installment_plans).post(installments::create_installment_plan),
        )
        .route(
            "/{id}/status",
            post(installments::set_installment_plan_status),
        )
        .route("/schedules", get(installments::list_installment_schedules))
        .route("/schedules/{id}/pay", post(installments::pay_installment))
        .route("/arrears", get(installments::installment_arrears))
}

/// `/api/v1/ziswaf`
pub fn ziswaf_router() -> Router<AppState> {
    Router::new()
        .route(
            "/programs",
            get(ziswaf::list_ziswaf_programs).post(ziswaf::create_ziswaf_program),
        )
        .route(
            "/programs/{id}/status",
            post(ziswaf::set_ziswaf_program_status),
        )
        .route(
            "/receipts",
            get(ziswaf::list_ziswaf_receipts).post(ziswaf::create_ziswaf_receipt),
        )
        .route(
            "/distributions",
            get(ziswaf::list_ziswaf_distributions).post(ziswaf::create_ziswaf_distribution),
        )
        .route("/report", get(ziswaf::ziswaf_report))
}

/// `/api/v1/cooperative`
pub fn cooperative_router() -> Router<AppState> {
    Router::new()
        .route(
            "/members",
            get(cooperative::list_cooperative_members).post(cooperative::create_cooperative_member),
        )
        .route(
            "/members/{id}/balance",
            get(cooperative::cooperative_member_balance),
        )
        .route(
            "/savings",
            get(cooperative::list_cooperative_savings).post(cooperative::create_cooperative_saving),
        )
        .route(
            "/loans",
            get(cooperative::list_cooperative_loans).post(cooperative::create_cooperative_loan),
        )
        .route("/loans/{id}/pay", post(cooperative::pay_cooperative_loan))
}

/// `/api/v1/parent_shop`
pub fn parent_shop_router() -> Router<AppState> {
    Router::new()
        .route(
            "/products",
            get(parent_shop::list_shop_products).post(parent_shop::create_shop_product),
        )
        .route(
            "/orders",
            get(parent_shop::list_shop_orders).post(parent_shop::create_shop_order),
        )
        .route(
            "/orders/{id}/status",
            post(parent_shop::set_shop_order_status),
        )
        .route("/order-items", get(parent_shop::list_shop_order_items))
}

/// `/api/v1/portal/parent_shop`: guardians order on their own behalf.
pub fn parent_shop_portal_router() -> Router<AppState> {
    Router::new()
        .route("/products", get(parent_shop::portal_shop_products))
        .route(
            "/orders",
            get(parent_shop::portal_shop_orders).post(parent_shop::portal_create_shop_order),
        )
        .route(
            "/orders/{id}/cancel",
            post(parent_shop::portal_cancel_shop_order),
        )
}

/// `/api/v1/guest_house`
pub fn guest_house_router() -> Router<AppState> {
    Router::new()
        .route(
            "/rooms",
            get(guest_house::list_guest_rooms).post(guest_house::create_guest_room),
        )
        .route(
            "/bookings",
            get(guest_house::list_guest_bookings).post(guest_house::create_guest_booking),
        )
        .route(
            "/bookings/{id}/status",
            post(guest_house::set_guest_booking_status),
        )
        .route("/availability", get(guest_house::guest_room_availability))
}

/// `/api/v1/kiosk`
pub fn kiosk_router() -> Router<AppState> {
    Router::new()
        .route(
            "/devices",
            get(kiosk::list_kiosk_devices).post(kiosk::create_kiosk_device),
        )
        .route("/devices/{id}/status", post(kiosk::set_kiosk_device_status))
        .route("/devices/{id}/code", post(kiosk::rotate_kiosk_code))
}

/// `/api/v1/public/kiosk`: the screen itself, which has no account.
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/kiosk/session", post(kiosk_screen::open_session))
        .route("/kiosk/scan", post(kiosk_screen::scan))
        .route("/kiosk/attendance", post(kiosk_screen::press_attendance))
}

/// `/api/v1/transport`
pub fn transport_router() -> Router<AppState> {
    Router::new()
        .route(
            "/vehicles",
            get(transport::list_transport_vehicles).post(transport::create_transport_vehicle),
        )
        .route(
            "/routes",
            get(transport::list_transport_routes).post(transport::create_transport_route),
        )
        .route(
            "/routes/{id}/manifest",
            get(transport::transport_route_manifest),
        )
        .route(
            "/passengers",
            get(transport::list_transport_passengers).post(transport::create_transport_passenger),
        )
        .route(
            "/boardings",
            get(transport::list_transport_boardings).post(transport::record_transport_boarding),
        )
}

/// `/api/v1/front_office`
pub fn front_office_router() -> Router<AppState> {
    Router::new()
        .route(
            "/visitors",
            get(front_office::list_front_office_visitors).post(front_office::check_in_visitor),
        )
        .route(
            "/visitors/{id}/checkout",
            post(front_office::check_out_visitor),
        )
        .route("/today", get(front_office::front_office_today))
}

/// `/api/v1/obe`
pub fn obe_router() -> Router<AppState> {
    Router::new()
        .route(
            "/outcomes",
            get(obe::list_obe_outcomes).post(obe::create_obe_outcome),
        )
        .route(
            "/course-maps",
            get(obe::list_obe_course_maps).post(obe::map_obe_course),
        )
        .route(
            "/attainments",
            get(obe::list_obe_attainments).post(obe::record_obe_attainment),
        )
        .route("/report", get(obe::obe_report))
}

/// `/api/v1/open_api`
pub fn open_api_router() -> Router<AppState> {
    Router::new()
        .route(
            "/webhooks",
            get(open_api::list_webhooks).post(open_api::create_webhook),
        )
        .route("/webhooks/{id}/status", post(open_api::set_webhook_status))
        .route("/webhooks/{id}/test", post(open_api::test_webhook))
        .route(
            "/webhooks/{id}/secret",
            post(open_api::renew_webhook_secret),
        )
        .route("/deliveries", get(open_api::list_webhook_deliveries))
}
