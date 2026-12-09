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
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PaginatedResponse<T: Serialize> {
    pub data: Vec<T>,
    pub meta: KeysetPageMeta,
}

impl<T: Serialize> PaginatedResponse<T> {
    pub fn from_keyset<F>(mut items: Vec<T>, limit: i64, id_of: F) -> Self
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
            },
        }
    }
}
