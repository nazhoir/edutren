//! Logika sisi server untuk node CBT mode lokal (LAN): verifikasi token node,
//! penerimaan jam node, dan penggabungan hasil ujian yang dikumpulkan offline.
//! Transport HTTP/WebSocket-nya ada di deployment (lihat docs/07-deployment).

#[derive(Debug, Clone, PartialEq)]
pub struct AttemptRecord {
    pub attempt_id: u64,
    pub student_id: u64,
    pub score: f32,
    pub submitted_at: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncReport {
    pub inserted: usize,
    pub skipped: usize,
    pub conflicts: usize,
}

/// Token node dibandingkan per-byte tanpa keluar lebih awal (hindari timing leak).
pub fn verify_node_token(expected: &str, provided: &str) -> bool {
    let expected = expected.trim().as_bytes();
    let provided = provided.trim().as_bytes();
    if expected.is_empty() || expected.len() != provided.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in expected.iter().zip(provided) {
        diff |= a ^ b;
    }
    diff == 0
}

/// Node offline boleh menyimpang dari jam server dalam batas toleransi.
pub fn clock_is_acceptable(server_now: i64, node_now: i64, tolerance_secs: i64) -> bool {
    if tolerance_secs < 0 {
        return false;
    }
    (server_now - node_now).abs() <= tolerance_secs
}

pub fn valid_score(score: f32) -> bool {
    score.is_finite() && (0.0..=100.0).contains(&score)
}

/// Hasil yang sudah ada di server tidak ditimpa (server otoritatif); hasil baru
/// disisipkan. Skor ganda dengan nilai sama dihitung `skipped`, nilai berbeda `conflicts`.
pub fn merge_attempts(
    existing: &mut Vec<AttemptRecord>,
    incoming: Vec<AttemptRecord>,
) -> SyncReport {
    let mut report = SyncReport {
        inserted: 0,
        skipped: 0,
        conflicts: 0,
    };
    for attempt in incoming {
        if !valid_score(attempt.score) {
            report.conflicts += 1;
            continue;
        }
        match existing
            .iter()
            .find(|row| row.attempt_id == attempt.attempt_id)
        {
            Some(current) if current.score == attempt.score => report.skipped += 1,
            Some(_) => report.conflicts += 1,
            None => {
                existing.push(attempt);
                report.inserted += 1;
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attempt(id: u64, score: f32) -> AttemptRecord {
        AttemptRecord {
            attempt_id: id,
            student_id: id + 100,
            score,
            submitted_at: 1_800_000_000,
        }
    }

    #[test]
    fn compares_tokens_exactly() {
        assert!(verify_node_token("NODE-2026", " NODE-2026 "));
        assert!(!verify_node_token("NODE-2026", "node-2026"));
        assert!(!verify_node_token("NODE-2026", "NODE-2027"));
        assert!(!verify_node_token("NODE-2026", "NODE-2026-X"));
        assert!(!verify_node_token("", ""));
    }

    #[test]
    fn enforces_clock_tolerance() {
        assert!(clock_is_acceptable(1_800_000_000, 1_800_000_060, 120));
        assert!(!clock_is_acceptable(1_800_000_000, 1_800_000_121, 120));
        assert!(!clock_is_acceptable(1_800_000_000, 1_800_000_000, -1));
    }

    #[test]
    fn merges_without_overwriting_server_results() {
        let mut existing = vec![attempt(1, 80.0)];
        let report = merge_attempts(
            &mut existing,
            vec![
                attempt(1, 80.0),
                attempt(1, 90.0),
                attempt(2, 95.0),
                attempt(3, 120.0),
            ],
        );
        assert_eq!(
            report,
            SyncReport {
                inserted: 1,
                skipped: 1,
                conflicts: 2
            }
        );
        assert_eq!(existing.len(), 2);
        assert_eq!(existing[0].score, 80.0);
    }
}
