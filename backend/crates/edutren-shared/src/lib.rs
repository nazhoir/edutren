pub mod applicability;
pub mod approval;
pub mod audit;
pub mod bundles;
pub mod error;
pub mod journal;
pub mod module_resolver;
pub mod module_routes;
pub mod modules;
pub mod money;
pub mod pdf_qr;
pub mod profile;
pub mod response;
pub mod roles;
pub mod sequence;
pub mod tabular;

pub use applicability::{Applicability, AppliesTo, WorkspaceFacts, evaluate};
pub use approval::{ApprovalBridge, ApprovalEnvelope};
pub use audit::{AuditEntry, AuditRecorder};
pub use bundles::{BUNDLES, Bundle, bundle_for};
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
pub use pdf_qr::DocumentPdfQrEngine;
pub use profile::{ProfileSettings, RuntimeProfile};
pub use response::{
    ApiResponse, BulkResultDto, BulkRowErrorDto, KeysetPageMeta, KeysetQuery, ListQuery,
    PaginatedResponse, PendingChangeDto,
};
pub use sequence::SequenceNumberEngine;
pub use tabular::TabularStreamEngine;
