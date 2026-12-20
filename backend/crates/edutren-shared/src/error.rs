use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FieldError {
    pub field: String,
    pub issue: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ErrorBody {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_ref: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub field_errors: Vec<FieldError>,
    pub trace_id: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ErrorEnvelope {
    pub error: ErrorBody,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{message}")]
    BadRequest { code: &'static str, message: String },
    #[error("{message}")]
    Unauthorized { code: &'static str, message: String },
    #[error("{message}")]
    PaymentRequired {
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: String,
    },
    #[error("{message}")]
    Forbidden {
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: String,
    },
    #[error("{message}")]
    NotFound { code: &'static str, message: String },
    #[error("{message}")]
    TooManyRequests { code: &'static str, message: String },
    #[error("{message}")]
    ServiceUnavailable { code: &'static str, message: String },
    #[error("{message}")]
    Conflict {
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: String,
    },
    #[error("{message}")]
    Unprocessable {
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: String,
        field_errors: Vec<FieldError>,
    },
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
    #[error("Internal error: {0}")]
    Internal(String),
}

impl AppError {
    pub fn bad_request(code: &'static str, message: impl Into<String>) -> Self {
        Self::BadRequest {
            code,
            message: message.into(),
        }
    }

    pub fn unauthorized(code: &'static str, message: impl Into<String>) -> Self {
        Self::Unauthorized {
            code,
            message: message.into(),
        }
    }

    pub fn payment_required(
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: impl Into<String>,
    ) -> Self {
        Self::PaymentRequired {
            code,
            rule_ref,
            message: message.into(),
        }
    }

    pub fn forbidden(
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: impl Into<String>,
    ) -> Self {
        Self::Forbidden {
            code,
            rule_ref,
            message: message.into(),
        }
    }

    pub fn not_found(code: &'static str, message: impl Into<String>) -> Self {
        Self::NotFound {
            code,
            message: message.into(),
        }
    }

    pub fn too_many_requests(code: &'static str, message: impl Into<String>) -> Self {
        Self::TooManyRequests {
            code,
            message: message.into(),
        }
    }

    pub fn service_unavailable(code: &'static str, message: impl Into<String>) -> Self {
        Self::ServiceUnavailable {
            code,
            message: message.into(),
        }
    }

    pub fn conflict(
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: impl Into<String>,
    ) -> Self {
        Self::Conflict {
            code,
            rule_ref,
            message: message.into(),
        }
    }

    pub fn validation(
        code: &'static str,
        rule_ref: Option<&'static str>,
        message: impl Into<String>,
        field_errors: Vec<FieldError>,
    ) -> Self {
        Self::Unprocessable {
            code,
            rule_ref,
            message: message.into(),
            field_errors,
        }
    }

    pub fn status_and_code(&self) -> (StatusCode, &'static str, Option<&'static str>) {
        match self {
            Self::BadRequest { code, .. } => (StatusCode::BAD_REQUEST, code, None),
            Self::Unauthorized { code, .. } => (StatusCode::UNAUTHORIZED, code, None),
            Self::PaymentRequired { code, rule_ref, .. } => {
                (StatusCode::PAYMENT_REQUIRED, code, *rule_ref)
            }
            Self::Forbidden { code, rule_ref, .. } => (StatusCode::FORBIDDEN, code, *rule_ref),
            Self::NotFound { code, .. } => (StatusCode::NOT_FOUND, code, None),
            Self::TooManyRequests { code, .. } => (StatusCode::TOO_MANY_REQUESTS, code, None),
            Self::ServiceUnavailable { code, .. } => (StatusCode::SERVICE_UNAVAILABLE, code, None),
            Self::Conflict { code, rule_ref, .. } => (StatusCode::CONFLICT, code, *rule_ref),
            Self::Unprocessable { code, rule_ref, .. } => {
                (StatusCode::UNPROCESSABLE_ENTITY, code, *rule_ref)
            }
            Self::Database(_) => (StatusCode::INTERNAL_SERVER_ERROR, "DATABASE_ERROR", None),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR", None),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let trace_id = format!("req_{}", Uuid::now_v7().simple());
        let (status, code, rule_ref) = self.status_and_code();

        let (message, field_errors) = match &self {
            Self::Database(err) => {
                tracing::error!(trace_id = %trace_id, error = %err, "Database operation failed");
                (
                    "Terjadi kesalahan pada penyimpanan data.".to_string(),
                    Vec::new(),
                )
            }
            Self::Internal(err) => {
                tracing::error!(trace_id = %trace_id, error = %err, "Internal server error");
                ("Terjadi kesalahan internal server.".to_string(), Vec::new())
            }
            Self::Unprocessable {
                message,
                field_errors,
                ..
            } => (message.clone(), field_errors.clone()),
            Self::PaymentRequired { message, .. } => (message.clone(), Vec::new()),
            other => (other.to_string(), Vec::new()),
        };

        let body = ErrorEnvelope {
            error: ErrorBody {
                code: code.to_string(),
                rule_ref: rule_ref.map(str::to_string),
                message,
                field_errors,
                trace_id,
            },
        };

        (status, Json(body)).into_response()
    }
}
