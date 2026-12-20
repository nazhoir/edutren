use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ApiResponse<T: Serialize> {
    pub data: T,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn new(data: T) -> Self {
        Self { data }
    }
}

/// Keyset pagination parameters using UUIDv7 cursors (avoids slow SQL OFFSET).
#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct KeysetQuery {
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
}

impl KeysetQuery {
    pub fn clamped_limit(&self) -> i64 {
        self.limit.unwrap_or(25).clamp(1, 100)
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct KeysetPageMeta {
    pub limit: i64,
    pub next_cursor: Option<Uuid>,
    pub has_more: bool,
    /// Jumlah seluruh baris untuk filter yang sama (bila dihitung pemanggil).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<i64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PaginatedResponse<T: Serialize> {
    pub data: Vec<T>,
    pub meta: KeysetPageMeta,
}

impl<T: Serialize> PaginatedResponse<T> {
    pub fn from_keyset<F>(items: Vec<T>, limit: i64, id_of: F) -> Self
    where
        F: Fn(&T) -> Uuid,
    {
        Self::from_keyset_with_total(items, limit, None, id_of)
    }

    pub fn from_keyset_with_total<F>(
        mut items: Vec<T>,
        limit: i64,
        total: Option<i64>,
        id_of: F,
    ) -> Self
    where
        F: Fn(&T) -> Uuid,
    {
        let has_more = (items.len() as i64) > limit;
        if has_more {
            items.truncate(limit as usize);
        }
        let next_cursor = if has_more {
            items.last().map(id_of)
        } else {
            None
        };

        Self {
            data: items,
            meta: KeysetPageMeta {
                limit,
                next_cursor,
                has_more,
                total,
            },
        }
    }
}

/// Standar query daftar lintas modul untuk UI berbasis skema (ACT-02).
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
pub struct ListQuery {
    pub q: Option<String>,
    pub sort: Option<String>,
    pub dir: Option<String>,
    pub archived: Option<bool>,
    pub cursor: Option<Uuid>,
    pub limit: Option<i64>,
}

impl ListQuery {
    pub fn clamped_limit(&self) -> i64 {
        self.limit.unwrap_or(50).clamp(1, 200)
    }

    pub fn is_desc(&self) -> bool {
        self.dir
            .as_deref()
            .is_some_and(|d| d.eq_ignore_ascii_case("desc"))
    }
}

/// Pembungkus hasil tulis: langsung diterapkan (`200`/`201`) atau tertahan
/// kebijakan persetujuan CRUD berjenjang (`202 Accepted`).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PendingChangeDto {
    pub pending: bool,
    pub request_id: Uuid,
    pub message: String,
    pub required_steps: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BulkResultDto {
    pub succeeded: usize,
    pub failed: usize,
    pub queued: usize,
    pub errors: Vec<BulkRowErrorDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BulkRowErrorDto {
    pub row: usize,
    pub message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_query_defaults_and_clamps() {
        let q = ListQuery::default();
        assert_eq!(q.clamped_limit(), 50);
        assert!(!q.is_desc());

        let q2 = ListQuery {
            limit: Some(999),
            dir: Some("DESC".into()),
            ..Default::default()
        };
        assert_eq!(q2.clamped_limit(), 200);
        assert!(q2.is_desc());
    }

    #[test]
    fn pending_change_serializes_expected_shape() {
        let id = Uuid::now_v7();
        let dto = PendingChangeDto {
            pending: true,
            request_id: id,
            message: "Menunggu 2 langkah persetujuan".into(),
            required_steps: 2,
        };
        let v = serde_json::to_value(dto).expect("serialize");
        assert_eq!(v["pending"], true);
        assert_eq!(v["required_steps"], 2);
    }
}
