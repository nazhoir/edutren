//! Rujukan dari Poin Pelanggaran (`discipline`) ke BK (`counseling`).
//!
//! Modul tidak saling memanggil langsung: penerbit menulis amplop ini ke
//! `core_integration_outbox` dengan target `counseling`, dan worker gateway
//! meneruskannya ke handler BK. Nama event: `discipline.point.referred.v1`.
//! Skema: `crates/modules/mod-discipline/contracts/discipline-referral.v1.schema.json`.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::AppError;

pub const DISCIPLINE_REFERRAL_EVENT: &str = "discipline.point.referred.v1";
pub const DISCIPLINE_REFERRAL_TARGET: &str = "counseling";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisciplineReferral {
    pub event: String,
    pub point_id: Uuid,
    pub student_id: Uuid,
    pub points: i32,
    pub category: String,
    pub note: Option<String>,
    pub recorded_on: NaiveDate,
    /// Pengguna yang merujuk; worker memakainya sebagai aktor audit.
    pub referred_by: Uuid,
    #[serde(default)]
    pub foundation_id: Option<Uuid>,
    #[serde(default)]
    pub institution_id: Option<Uuid>,
}

impl DisciplineReferral {
    /// Satu catatan poin hanya dirujuk sekali.
    pub fn idempotency_key(&self) -> String {
        format!("{DISCIPLINE_REFERRAL_EVENT}:{}", self.point_id)
    }

    /// Mengantrekan rujukan; `false` bila catatan ini sudah pernah dirujuk.
    pub async fn enqueue(&self, conn: &mut PgConnection) -> Result<bool, AppError> {
        let payload = serde_json::to_value(self)
            .map_err(|e| AppError::Internal(format!("Discipline referral payload error: {e}")))?;
        let result = sqlx::query(
            r#"
            INSERT INTO core_integration_outbox (id, idempotency_key, target, payload)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (idempotency_key) DO NOTHING
            "#,
        )
        .bind(Uuid::now_v7())
        .bind(self.idempotency_key())
        .bind(DISCIPLINE_REFERRAL_TARGET)
        .bind(payload)
        .execute(conn)
        .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn example_contract_parses() {
        let example = include_str!(
            "../../modules/mod-discipline/contracts/discipline-referral.v1.example.json"
        );
        let referral: DisciplineReferral = serde_json::from_str(example).expect("example parses");
        assert_eq!(referral.event, DISCIPLINE_REFERRAL_EVENT);
        assert!(
            referral
                .idempotency_key()
                .ends_with(&referral.point_id.to_string())
        );
    }
}
