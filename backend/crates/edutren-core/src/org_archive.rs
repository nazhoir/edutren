//! F2.03: arsip lembaga bertanda tangan dari instalasi Yayasan (K-67).
//!
//! Satu berkas NDJSON per lembaga: baris pertama manifest (format, lembaga, waktu,
//! jumlah dan SHA-256 tiap bagian), lalu satu baris per bagian, dan baris terakhir
//! tanda tangan Ed25519 atas seluruh baris sebelumnya. Bagian berisi:
//! - `module:<kode>`: data modul ber-scope lembaga (lewat `archive::export`);
//! - `core:<tabel>`: identitas lembaga, pengaturan, penomoran, orang yang ditautkan,
//!   dokumen, metadata berkas (daftar tetap di `CORE_SECTIONS`);
//! - `private_file_blobs`: isi berkas unggahan privat yang dirujuk lembaga.
//!
//! Tanpa data lembaga lain dan tanpa rahasia: kolom token lisensi dibuang dan
//! pengaturan dengan kunci rahasia dilewati.

use base64::Engine;
use chrono::Utc;
use edutren_shared::{AppError, AuditEntry, AuditRecorder};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::archive;
use crate::module_catalog;
use crate::registry::ScopeType;
use crate::state::AppState;
use crate::tenant::{self, TenantContext};

pub const FORMAT: &str = "edutren-org-archive/1";

/// Tabel inti yang ikut diarsipkan, dengan predikat `x` dan parameter `$1` = lembaga.
pub(crate) const CORE_SECTIONS: &[(&str, &str)] = &[
    ("core_institutions", "x.id = $1"),
    (
        "core_institution_capabilities",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    ("core_org_units", "x.institution_id = $1"),
    (
        "core_workspace_modules",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    (
        "core_number_formats",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    ("core_sequences", "x.scope_id = $1"),
    // Kunci pengaturan yang mengandung rahasia tidak pernah keluar dari instalasi.
    (
        "core_settings",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1 \
         AND x.setting_key !~* '(secret|token|password|credential|key)'",
    ),
    (
        "core_custom_roles",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    (
        "core_custom_role_permissions",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    (
        "core_role_feature_grants",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    (
        "core_persons",
        "x.owner_institution_id = $1 OR x.id IN (SELECT person_id FROM core_person_roles WHERE scope_type = 'INSTITUTION' AND scope_id = $1)",
    ),
    (
        "core_person_roles",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    (
        "core_person_documents",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
    (
        "core_private_files",
        "x.scope_type = 'INSTITUTION' AND x.scope_id = $1",
    ),
];

/// Kolom yang tidak pernah ikut diarsipkan, per tabel.
fn redacted_columns(table: &str) -> &'static [&'static str] {
    match table {
        "core_institutions" => &["edutren_license_token"],
        _ => &[],
    }
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct SectionDigest {
    pub name: String,
    pub rows: usize,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct Manifest {
    pub format: String,
    pub institution_id: Uuid,
    pub exported_at: String,
    pub sections: Vec<SectionDigest>,
}

#[derive(Debug)]
pub struct OrgArchive {
    pub ndjson: String,
    pub checksum: String,
    pub manifest: Manifest,
}

#[derive(Debug)]
pub struct Section {
    pub name: String,
    pub rows: Vec<Value>,
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn rows_digest(rows: &[Value]) -> Result<String, AppError> {
    let body = serde_json::to_string(rows)
        .map_err(|err| AppError::Internal(format!("serialisasi bagian arsip: {err}")))?;
    Ok(sha256_hex(body.as_bytes()))
}

/// Ambil satu tabel inti untuk lembaga, dengan kolom rahasia dibuang.
async fn core_rows(
    state: &AppState,
    table: &str,
    predicate: &str,
    institution: Uuid,
) -> Result<Vec<Value>, AppError> {
    // Transaksi sistem dengan predikat eksplisit per lembaga: orang yang punya peran di
    // lembaga ini ikut walau pemiliknya yayasan (RLS `core_persons` hanya melihat pemilik).
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "SELECT to_jsonb(x) FROM {table} x WHERE {predicate} ORDER BY to_jsonb(x)::text"
    ))
    .bind(institution)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let redact = redacted_columns(table);
    Ok(rows
        .into_iter()
        .map(|mut row| {
            if let Some(object) = row.as_object_mut() {
                for column in redact {
                    object.remove(*column);
                }
            }
            row
        })
        .collect())
}

/// Isi berkas privat: baca dari penyimpanan dan cocokkan SHA-256 metadatanya.
fn blob_rows(state: &AppState, files: &[Value]) -> Result<Vec<Value>, AppError> {
    let mut blobs = Vec::with_capacity(files.len());
    for file in files {
        let key = file
            .get("storage_key")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let expected = file
            .get("sha256")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let bytes = std::fs::read(crate::files::storage_path(state, key)).map_err(|err| {
            AppError::Internal(format!("berkas privat tidak terbaca ({key}): {err}"))
        })?;
        let actual = sha256_hex(&bytes);
        if actual != expected {
            return Err(AppError::Internal(format!(
                "SHA-256 berkas privat tidak cocok dengan metadata ({key})"
            )));
        }
        blobs.push(json!({
            "id": file.get("id"),
            "storage_key": key,
            "sha256": actual,
            "content_base64": base64::engine::general_purpose::STANDARD.encode(&bytes),
        }));
    }
    Ok(blobs)
}

/// Kumpulkan seluruh bagian arsip untuk satu lembaga. Dipanggil dalam konteks
/// tenant lembaga itu, sehingga RLS modul ikut membatasi baris.
pub async fn collect_sections(
    state: &AppState,
    institution: Uuid,
) -> Result<Vec<Section>, AppError> {
    let mut sections = Vec::new();
    let mut modules: Vec<String> = state
        .modules
        .enabled_ids(ScopeType::Institution, institution)
        .await?
        .iter()
        .cloned()
        .collect();
    modules.sort();
    for module in &modules {
        let export =
            archive::export(&state.pool, ScopeType::Institution, institution, module).await?;
        let mut rows = Vec::new();
        for line in export.ndjson.lines().skip(1) {
            let value: Value = serde_json::from_str(line)
                .map_err(|err| AppError::Internal(format!("baris arsip modul: {err}")))?;
            rows.push(value);
        }
        sections.push(Section {
            name: format!("module:{module}"),
            rows,
        });
    }

    let mut private_files = Vec::new();
    for (table, predicate) in CORE_SECTIONS {
        let rows = core_rows(state, table, predicate, institution).await?;
        if *table == "core_private_files" {
            private_files = rows.clone();
        }
        sections.push(Section {
            name: format!("core:{table}"),
            rows,
        });
    }
    let blobs = blob_rows(state, &private_files)?;
    sections.push(Section {
        name: "private_file_blobs".to_string(),
        rows: blobs,
    });
    Ok(sections)
}

/// Bentuk teks arsip dari bagian-bagian, lalu tanda tangan atas seluruh isinya.
pub fn build_archive(
    institution: Uuid,
    sections: &[Section],
    signer: &Ed25519KeyPair,
) -> Result<OrgArchive, AppError> {
    let mut digests = Vec::with_capacity(sections.len());
    for section in sections {
        digests.push(SectionDigest {
            name: section.name.clone(),
            rows: section.rows.len(),
            sha256: rows_digest(&section.rows)?,
        });
    }
    let manifest = Manifest {
        format: FORMAT.to_string(),
        institution_id: institution,
        exported_at: Utc::now().to_rfc3339(),
        sections: digests,
    };
    let mut body = String::new();
    body.push_str(
        &serde_json::to_string(&manifest)
            .map_err(|err| AppError::Internal(format!("manifest arsip: {err}")))?,
    );
    body.push('\n');
    for section in sections {
        body.push_str(
            &serde_json::to_string(&json!({ "section": section.name, "rows": section.rows }))
                .map_err(|err| AppError::Internal(format!("bagian arsip: {err}")))?,
        );
        body.push('\n');
    }
    let signature = signer.sign(body.as_bytes());
    let public_key = signer.public_key().as_ref();
    let key_id = &sha256_hex(public_key)[..16];
    let trailer = json!({
        "signature": {
            "alg": "Ed25519",
            "key_id": key_id,
            "sig": hex::encode(signature.as_ref()),
        }
    });
    let checksum = sha256_hex(body.as_bytes());
    let ndjson = format!("{body}{trailer}\n");
    Ok(OrgArchive {
        ndjson,
        checksum,
        manifest,
    })
}

/// Verifikasi arsip: tanda tangan, format, dan SHA-256 tiap bagian. Mengembalikan
/// bagian-bagian bila lulus.
pub fn verify_archive(
    ndjson: &str,
    public_key: &[u8],
) -> Result<(Manifest, Vec<Section>), AppError> {
    let invalid = |message: &str| AppError::bad_request("ARCHIVE_INVALID", message.to_string());
    let trimmed = ndjson.strip_suffix('\n').unwrap_or(ndjson);
    let (body_part, trailer) = trimmed
        .rsplit_once('\n')
        .ok_or_else(|| invalid("Arsip tidak lengkap."))?;
    let body = format!("{body_part}\n");
    let trailer: Value =
        serde_json::from_str(trailer).map_err(|_| invalid("Tanda tangan arsip tidak terbaca."))?;
    let sig_hex = trailer["signature"]["sig"]
        .as_str()
        .ok_or_else(|| invalid("Tanda tangan arsip tidak ada."))?;
    let sig = hex::decode(sig_hex).map_err(|_| invalid("Tanda tangan arsip tidak valid."))?;
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(body.as_bytes(), &sig)
        .map_err(|_| {
            AppError::bad_request(
                "ARCHIVE_SIGNATURE_INVALID",
                "Tanda tangan arsip tidak cocok.",
            )
        })?;

    let mut lines = body.lines();
    let manifest: Manifest = serde_json::from_str(lines.next().unwrap_or_default())
        .map_err(|_| invalid("Manifest arsip tidak terbaca."))?;
    if manifest.format != FORMAT {
        return Err(AppError::bad_request(
            "ARCHIVE_FORMAT_UNKNOWN",
            "Format arsip tidak dikenal.",
        ));
    }
    let mut sections = Vec::with_capacity(manifest.sections.len());
    for (line, expected) in lines.zip(manifest.sections.iter()) {
        let value: Value =
            serde_json::from_str(line).map_err(|_| invalid("Bagian arsip rusak."))?;
        let name = value["section"].as_str().unwrap_or_default().to_string();
        let rows: Vec<Value> = serde_json::from_value(value["rows"].clone())
            .map_err(|_| invalid("Isi bagian arsip rusak."))?;
        if name != expected.name
            || rows.len() != expected.rows
            || rows_digest(&rows)? != expected.sha256
        {
            return Err(AppError::bad_request(
                "ARCHIVE_CHECKSUM_MISMATCH",
                "Isi arsip tidak cocok dengan manifest.",
            ));
        }
        sections.push(Section { name, rows });
    }
    if sections.len() != manifest.sections.len() {
        return Err(AppError::bad_request(
            "ARCHIVE_CHECKSUM_MISMATCH",
            "Jumlah bagian arsip tidak cocok dengan manifest.",
        ));
    }
    Ok((manifest, sections))
}

/// Ekspor lengkap satu lembaga, ditandatangani dengan `signer`.
pub async fn export_institution(
    state: &AppState,
    institution: Uuid,
    signer: &Ed25519KeyPair,
) -> Result<OrgArchive, AppError> {
    let sections = tenant::scope(
        TenantContext {
            institution_id: Some(institution),
            ..TenantContext::default()
        },
        collect_sections(state, institution),
    )
    .await?;
    build_archive(institution, &sections, signer)
}

/// Kunci penandatangan dari konfigurasi. Tanpa kunci, ekspor ditolak.
pub fn signer_from_config(state: &AppState) -> Result<Ed25519KeyPair, AppError> {
    let hex_key = state.config.archive_signing_key.as_deref().ok_or_else(|| {
        AppError::conflict(
            "ARCHIVE_KEY_MISSING",
            None,
            "Ekspor arsip butuh EDUTREN_ARCHIVE_SIGNING_KEY (PKCS#8 Ed25519, hex).",
        )
    })?;
    let pkcs8 =
        hex::decode(hex_key).map_err(|_| AppError::Internal("kunci arsip bukan hex".into()))?;
    Ed25519KeyPair::from_pkcs8(&pkcs8)
        .map_err(|_| AppError::Internal("kunci penandatangan arsip tidak valid".into()))
}

/// Pencatatan ekspor di audit: hanya ringkasan (checksum, jumlah bagian), tanpa isi.
pub async fn record_export(
    state: &AppState,
    actor: Option<Uuid>,
    foundation: Option<Uuid>,
    institution: Uuid,
    archive: &OrgArchive,
    ip: Option<&str>,
) -> Result<(), AppError> {
    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    AuditRecorder::record(
        &mut tx,
        AuditEntry {
            actor_user_id: actor,
            foundation_id: foundation,
            institution_id: Some(institution),
            entity_table: "core_institutions",
            entity_id: institution,
            action: "ARCHIVE_EXPORT",
            before_state: None,
            after_state: Some(json!({
                "checksum": archive.checksum,
                "sections": archive.manifest.sections.len(),
            })),
            ip_address: ip,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Lembaga milik yayasan ini, bukan milik yayasan lain (tanpa membocorkan keberadaannya).
pub async fn institution_of_foundation(
    state: &AppState,
    institution: Uuid,
    foundation: Uuid,
) -> Result<(), AppError> {
    let row = sqlx::query(
        "SELECT foundation_id FROM core_institutions WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(institution)
    .fetch_optional(&state.pool)
    .await?;
    let owner: Option<Uuid> = row.and_then(|row| row.get("foundation_id"));
    if owner != Some(foundation) {
        return Err(AppError::not_found(
            "INSTITUTION_NOT_FOUND",
            "Lembaga tidak ditemukan pada yayasan ini.",
        ));
    }
    Ok(())
}

/// Rute `/api/v1/org-archive/...`. Hanya admin yayasan pada konteks yayasannya.
pub fn router() -> axum::Router<AppState> {
    use axum::routing::post;
    axum::Router::new()
        .route("/institutions/{id}/export", post(export_handler))
        .route("/import", post(import_handler))
        // F2.11: lembaga mandiri bergabung ke yayasan (lihat `org_join`).
        .route("/join/preview", post(crate::org_join::join_preview_handler))
        .route("/join", post(crate::org_join::join_handler))
}

#[derive(serde::Deserialize)]
pub struct ImportBody {
    pub ndjson: String,
}

/// Impor arsip lembaga ke instalasi ini. Hanya superadmin instalasi, dan hanya bila
/// instalasi belum berupa yayasan.
async fn import_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    auth: crate::middleware::AuthContext,
    axum::Json(body): axum::Json<ImportBody>,
) -> Result<axum::Json<edutren_shared::ApiResponse<ImportReport>>, AppError> {
    if !auth.is_superadmin {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("K-67"),
            "Impor arsip lembaga hanya oleh superadmin instalasi.",
        ));
    }
    let public = state.config.archive_public_key.as_deref().ok_or_else(|| {
        AppError::conflict(
            "ARCHIVE_KEY_MISSING",
            None,
            "Impor arsip butuh EDUTREN_ARCHIVE_PUBLIC_KEY.",
        )
    })?;
    let public = hex::decode(public)
        .map_err(|_| AppError::Internal("kunci publik arsip bukan hex".into()))?;
    let report = import_archive(&state, &body.ndjson, &public).await?;
    Ok(axum::Json(edutren_shared::ApiResponse::new(report)))
}

async fn export_handler(
    axum::extract::State(state): axum::extract::State<AppState>,
    auth: crate::middleware::AuthContext,
    axum::extract::Path(institution): axum::extract::Path<Uuid>,
) -> Result<axum::response::Response, AppError> {
    use axum::response::IntoResponse;
    let is_foundation_admin = auth
        .role_code
        .as_deref()
        .is_some_and(|role| role.contains("ADMIN"));
    let Some(foundation) = auth.foundation_id else {
        return Err(AppError::forbidden(
            "FOUNDATION_CONTEXT_REQUIRED",
            Some("K-67"),
            "Ekspor arsip lembaga hanya dari konteks yayasan.",
        ));
    };
    if !is_foundation_admin {
        return Err(AppError::forbidden(
            "ROLE_NOT_ALLOWED",
            Some("K-67"),
            "Hanya Admin Yayasan yang dapat mengekspor arsip lembaga.",
        ));
    }
    institution_of_foundation(&state, institution, foundation).await?;
    let signer = signer_from_config(&state)?;
    let archive = export_institution(&state, institution, &signer).await?;
    record_export(
        &state,
        Some(auth.user_id),
        Some(foundation),
        institution,
        &archive,
        auth.client_ip.as_deref(),
    )
    .await?;

    let mut response = archive.ndjson.into_response();
    let headers = response.headers_mut();
    headers.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("application/x-ndjson"),
    );
    headers.insert(
        axum::http::header::CONTENT_DISPOSITION,
        axum::http::HeaderValue::from_str(&format!(
            "attachment; filename=\"arsip-lembaga-{institution}.ndjson\""
        ))
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("attachment")),
    );
    headers.insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verify_rejects_tampered_and_accepts_original() {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        let signer = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
        let sections = vec![
            Section {
                name: "core:core_settings".into(),
                rows: vec![json!({"setting_key": "zona_waktu", "value": "WIB"})],
            },
            Section {
                name: "private_file_blobs".into(),
                rows: vec![],
            },
        ];
        let institution = Uuid::now_v7();
        let archive = build_archive(institution, &sections, &signer).unwrap();
        let public = signer.public_key().as_ref();

        let (manifest, parsed) = verify_archive(&archive.ndjson, public).expect("arsip asli lulus");
        assert_eq!(manifest.institution_id, institution);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].rows[0]["value"], "WIB");

        let tampered = archive.ndjson.replace("\"WIB\"", "\"UTC\"");
        let err = verify_archive(&tampered, public).unwrap_err();
        assert_eq!(err.status_and_code().1, "ARCHIVE_SIGNATURE_INVALID");

        let other =
            Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&rng).unwrap().as_ref())
                .unwrap();
        let err = verify_archive(&archive.ndjson, other.public_key().as_ref()).unwrap_err();
        assert_eq!(err.status_and_code().1, "ARCHIVE_SIGNATURE_INVALID");
    }
}

/// Menulis berkas privat dari arsip setelah basis data di-commit. Kunci penyimpanan
/// sama dengan arsip; isi diverifikasi SHA-256 sebelum ditulis.
pub(crate) fn write_private_blobs(
    state: &AppState,
    sections: &[Section],
) -> Result<usize, AppError> {
    let mut written = 0usize;
    if let Some(blobs) = sections.iter().find(|s| s.name == "private_file_blobs") {
        for blob in &blobs.rows {
            let key = blob["storage_key"].as_str().unwrap_or_default();
            let encoded = blob["content_base64"].as_str().unwrap_or_default();
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| {
                    AppError::bad_request(
                        "ARCHIVE_FORMAT_INVALID",
                        "isi berkas privat bukan base64",
                    )
                })?;
            if sha256_hex(&bytes) != blob["sha256"].as_str().unwrap_or_default() {
                return Err(AppError::bad_request(
                    "ARCHIVE_CHECKSUM_MISMATCH",
                    "berkas privat tidak cocok",
                ));
            }
            let path = crate::files::storage_path(state, key);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)
                    .map_err(|err| AppError::Internal(format!("direktori berkas: {err}")))?;
            }
            std::fs::write(&path, &bytes)
                .map_err(|err| AppError::Internal(format!("tulis berkas privat: {err}")))?;
            written += 1;
        }
    }
    Ok(written)
}

/// Kolom yang menunjuk yayasan asal. Instalasi mandiri tidak punya yayasan itu,
/// jadi kolom ini dikosongkan saat impor (lembaga menjadi `STANDALONE`).
const FOUNDATION_REF_COLUMNS: &[&str] = &[
    "foundation_id",
    "owner_foundation_id",
    "parent_institution_id",
];

/// Kolom yang menunjuk akun pengguna asal. Akun tidak ikut diarsipkan (lihat sisa
/// F2.03), jadi kolomnya dikosongkan agar tidak melanggar kunci asing.
const USER_REF_COLUMNS: &[&str] = &[
    "installed_by_user_id",
    "created_by",
    "updated_by",
    "verified_by",
    "actor_user_id",
];

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ImportReport {
    pub institution_id: Uuid,
    /// (bagian, baris yang benar-benar disisipkan)
    pub sections: Vec<(String, u64)>,
    pub private_files_written: usize,
}

fn detach_refs(rows: &[Value]) -> Vec<Value> {
    rows.iter()
        .map(|row| {
            let mut row = row.clone();
            if let Some(object) = row.as_object_mut() {
                for column in FOUNDATION_REF_COLUMNS.iter().chain(USER_REF_COLUMNS) {
                    if object.contains_key(*column) {
                        object.insert((*column).to_string(), Value::Null);
                    }
                }
            }
            row
        })
        .collect()
}

/// Impor arsip lembaga ke instalasi mandiri. Verifikasi dulu, lalu seluruh tabel
/// inti dan modul ditulis dalam satu transaksi; berkas privat ditulis setelah commit.
/// `ON CONFLICT DO NOTHING`, sehingga impor ulang tidak menggandakan data.
pub async fn import_archive(
    state: &AppState,
    ndjson: &str,
    public_key: &[u8],
) -> Result<ImportReport, AppError> {
    let (manifest, sections) = verify_archive(ndjson, public_key)?;
    let foundations: i64 =
        sqlx::query_scalar("SELECT count(*) FROM core_foundations WHERE deleted_at IS NULL")
            .fetch_one(&state.pool)
            .await?;
    if foundations > 0 {
        return Err(AppError::conflict(
            "IMPORT_TARGET_NOT_STANDALONE",
            Some("K-67"),
            "Arsip lembaga hanya dapat diimpor ke instalasi lembaga mandiri (tanpa yayasan).",
        ));
    }

    // Urutan: inti dulu (induk sebelum anak sesuai urutan CORE_SECTIONS), lalu modul.
    let mut ordered: Vec<&Section> = sections
        .iter()
        .filter(|s| s.name.starts_with("core:"))
        .collect();
    ordered.extend(sections.iter().filter(|s| s.name.starts_with("module:")));

    let mut tx = crate::db::begin_system_tx(&state.pool).await?;
    let mut report = Vec::new();
    for section in ordered {
        let mut inserted: u64 = 0;
        if let Some(table) = section.name.strip_prefix("core:") {
            // Nama tabel dari arsip hanya dipercaya bila ada di daftar tetap.
            if !CORE_SECTIONS.iter().any(|(known, _)| *known == table) {
                return Err(AppError::bad_request(
                    "ARCHIVE_FORMAT_INVALID",
                    "tabel inti tidak dikenal",
                ));
            }
            let rows = detach_refs(&section.rows);
            let rows = if table == "core_institutions" {
                rows.into_iter()
                    .map(|mut row| {
                        if let Some(object) = row.as_object_mut() {
                            object.insert("governance_mode".into(), json!("STANDALONE"));
                        }
                        row
                    })
                    .collect()
            } else {
                rows
            };
            inserted += sqlx::query(&format!(
                "INSERT INTO {table} SELECT * FROM jsonb_populate_recordset(NULL::{table}, $1)
                 ON CONFLICT DO NOTHING"
            ))
            .bind(Value::Array(rows))
            .execute(&mut *tx)
            .await
            .map_err(|err| {
                AppError::bad_request("ARCHIVE_IMPORT_FAILED", format!("impor {table}: {err}"))
            })?
            .rows_affected();
        } else if let Some(module) = section.name.strip_prefix("module:") {
            if !module_catalog::builtin().iter().any(|m| m.id == module) {
                return Err(AppError::bad_request(
                    "ARCHIVE_FORMAT_INVALID",
                    "modul tidak dikenal",
                ));
            }
            let schema = format!("m_{module}");
            for entry in &section.rows {
                let table = entry["table"].as_str().unwrap_or_default();
                if !table
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                {
                    return Err(AppError::bad_request(
                        "ARCHIVE_FORMAT_INVALID",
                        "nama tabel modul tidak sah",
                    ));
                }
                let rows = entry["rows"].as_array().cloned().unwrap_or_default();
                let rows = detach_refs(&rows);
                inserted += sqlx::query(&format!(
                    "INSERT INTO {schema}.{table} SELECT * FROM jsonb_populate_recordset(NULL::{schema}.{table}, $1)
                     ON CONFLICT DO NOTHING"
                ))
                .bind(Value::Array(rows))
                .execute(&mut *tx)
                .await
                .map_err(|err| AppError::bad_request("ARCHIVE_IMPORT_FAILED", format!("impor {schema}.{table}: {err}")))?
                .rows_affected();
            }
        } else {
            continue;
        }
        report.push((section.name.clone(), inserted));
    }
    tx.commit().await?;

    let written = write_private_blobs(state, &sections)?;

    Ok(ImportReport {
        institution_id: manifest.institution_id,
        sections: report,
        private_files_written: written,
    })
}
