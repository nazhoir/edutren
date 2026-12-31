//! Cross-module port implementations of `mod-invoicing`.

use std::sync::Arc;

use edutren_core::ports::{BillPort, OpenBill, PortFuture};
use sqlx::PgConnection;
use uuid::Uuid;

struct Bills;

impl BillPort for Bills {
    fn open_bill<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        scope_type: &'a str,
        scope_id: Uuid,
        invoice_id: Uuid,
    ) -> PortFuture<'a, Option<OpenBill>> {
        Box::pin(async move {
            let found: Option<(i64, Option<Uuid>)> = sqlx::query_as(
                "SELECT total_minor - paid_minor, person_id FROM m_invoicing.mod_invoices
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3",
            )
            .bind(invoice_id)
            .bind(scope_type)
            .bind(scope_id)
            .fetch_optional(conn)
            .await?;
            Ok(found.map(|(open_minor, person_id)| OpenBill {
                open_minor,
                person_id,
            }))
        })
    }
}

/// Registers this module's ports; called once at process startup.
pub fn register_ports() {
    edutren_core::ports::register_bill_port(Arc::new(Bills));
}
