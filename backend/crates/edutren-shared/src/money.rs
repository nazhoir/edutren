use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Exact integer representation of Rupiah (no floating-point arithmetic allowed for currency).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize, ToSchema,
)]
#[serde(transparent)]
pub struct Money(pub i64);

impl Money {
    pub const fn from_idr(amount: i64) -> Self {
        Self(amount)
    }

    pub const fn as_i64(self) -> i64 {
        self.0
    }

    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        self.0.checked_add(rhs.0).map(Self)
    }

    pub fn checked_sub(self, rhs: Self) -> Option<Self> {
        self.0.checked_sub(rhs.0).map(Self)
    }
}

/// `1234500` → `Rp12.345`; sen are only shown when there are any.
pub fn rupiah(amount_minor: i64) -> String {
    let whole = (amount_minor / 100).unsigned_abs().to_string();
    let grouped = whole
        .as_bytes()
        .rchunks(3)
        .rev()
        .map(|part| std::str::from_utf8(part).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(".");
    let sen = (amount_minor % 100).unsigned_abs();
    let sign = if amount_minor < 0 { "-" } else { "" };
    if sen == 0 {
        format!("{sign}Rp{grouped}")
    } else {
        format!("{sign}Rp{grouped},{sen:02}")
    }
}
