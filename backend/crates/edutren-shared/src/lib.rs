pub mod applicability;
pub mod approval;
pub mod audit;
pub mod bundles;
pub mod card_pdf;
pub mod discipline_referral;
pub mod docx;
pub mod error;
pub mod facets;
pub mod http_helpers;
pub mod journal;
pub mod module_resolver;
pub mod module_routes;
pub mod modules;
pub mod money;
pub mod numbering;
pub mod pdf_qr;
pub mod pii;
pub mod png_qr;
pub mod response;
pub mod roles;
pub mod svg_sanitize;

pub mod tabular;

pub use applicability::{Applicability, AppliesTo, WorkspaceFacts, evaluate};
pub use approval::{ApprovalBridge, ApprovalEnvelope};
pub use audit::{AuditEntry, AuditRecorder};
pub use bundles::{BUNDLES, Bundle, bundle_for};
pub use card_pdf::{CardSheetCard, CardSheetPdfSpec, build_card_sheet_pdf};
pub use discipline_referral::{
    DISCIPLINE_REFERRAL_EVENT, DISCIPLINE_REFERRAL_TARGET, DisciplineReferral,
};
pub use docx::{DocxImage, DocxLetterSpec, DocxSigner, build_letter_docx};
pub use error::{AppError, FieldError};
pub use module_resolver::{
    CapabilityNeed, Dependency, DisablePlan, InstallPlan, InstalledModule, ModuleSpec,
    ResolveProblem, resolve_disable, resolve_install, version_satisfies,
};
pub use module_routes::{
    MODULE_ROUTES, MODULE_SERVICES, ModuleRoute, service_binary_name, service_display_name,
    service_modules, service_port_offset,
};
pub use modules::{
    ALL_MODULES, ModuleCategory, ModuleCode, ModuleManifest, ModuleTier, all_manifests,
};
pub use money::Money;
pub use numbering::{
    PatternContext, SequenceNumberEngine, default_pattern, normalize_kind, render_pattern,
    subject_for_kind,
};
pub use pdf_qr::{
    DocumentPdfQrEngine, LetterPdfQrConfig, LetterPdfSigner, LetterPdfSpec, PdfLetterheadImage,
    decode_png_to_pdf_rgb,
};
pub use png_qr::{encode_qr_png, encode_rgb_png};
pub use response::{
    ApiResponse, BulkResultDto, BulkRowErrorDto, KeysetPageMeta, KeysetQuery, ListQuery,
    PaginatedResponse, PendingChangeDto,
};
pub use svg_sanitize::{validate_image_bytes, validate_safe_svg};
pub use tabular::TabularStreamEngine;
