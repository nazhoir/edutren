//! Cross-module port implementations of `mod-invoicing`.

use std::sync::Arc;

use edutren_core::middleware::AuthContext;
use edutren_core::ports::{BillPayment, BillPort, NewBill, OpenBill, PayToAccount, PortFuture};
use edutren_core::state::AppState;
use sqlx::{PgConnection, Postgres, Transaction};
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
                "SELECT CASE WHEN status IN ('VOID', 'CREDITED') THEN 0
                             ELSE total_minor - paid_minor END, person_id
                 FROM m_invoicing.mod_invoices
                 WHERE id = $1 AND scope_type = $2 AND scope_id = $3
                 FOR UPDATE",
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

    fn has_payment<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        invoice_id: Uuid,
        key: &'a str,
    ) -> PortFuture<'a, bool> {
        Box::pin(async move {
            Ok(sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM m_invoicing.mod_invoice_payments
                 WHERE invoice_id = $1 AND idempotency_key = $2)",
            )
            .bind(invoice_id)
            .bind(key)
            .fetch_one(conn)
            .await?)
        })
    }

    fn pay_bill<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        auth: &'a AuthContext,
        invoice_id: Uuid,
        payment: BillPayment<'a>,
    ) -> PortFuture<'a, ()> {
        Box::pin(async move {
            crate::record_payment_in_tx(
                tx,
                auth,
                invoice_id,
                payment.channel,
                payment.amount_minor,
                payment.key,
                payment.reference,
            )
            .await?;
            crate::keep_proof(tx, invoice_id, payment.key, None, payment.proof).await
        })
    }

    fn check_way<'a>(
        &'a self,
        state: &'a AppState,
        auth: &'a AuthContext,
        channel: &'a str,
        proof: Option<&'a str>,
    ) -> PortFuture<'a, Option<String>> {
        Box::pin(crate::check_way(state, auth, channel, proof))
    }

    fn pay_to_accounts<'a>(
        &'a self,
        conn: &'a mut PgConnection,
        scope_type: &'a str,
        scope_id: Uuid,
        foundation_id: Option<Uuid>,
    ) -> PortFuture<'a, Vec<PayToAccount>> {
        Box::pin(crate::accounts::usable(
            conn,
            scope_type,
            scope_id,
            foundation_id,
        ))
    }

    fn issue_bill<'a, 'b: 'a>(
        &'a self,
        tx: &'a mut Transaction<'b, Postgres>,
        auth: &'a AuthContext,
        bill: NewBill<'a>,
    ) -> PortFuture<'a, Uuid> {
        Box::pin(async move {
            crate::create_in_tx(
                tx,
                auth,
                bill.student_id,
                Some(bill.title),
                None,
                &[crate::InvoiceItem {
                    label: bill.title.to_string(),
                    amount_minor: bill.amount_minor,
                }],
            )
            .await
        })
    }
}

/// Registers this module's ports; called once at process startup.
pub fn register_ports() {
    edutren_core::ports::register_bill_port(Arc::new(Bills));
}
