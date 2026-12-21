//! Face attendance sidecar logic: embedding storage without `pgvector`
//! (little-endian f32 in a BYTEA column), cosine matching, and group photo voting
//! per lesson hour. ONNX inference runs in a separate process in the deployment.

pub const EMBEDDING_DIM: usize = 512;

pub fn encode_embedding(values: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(values.len() * 4);
    for value in values {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

pub fn decode_embedding(bytes: &[u8]) -> Option<Vec<f32>> {
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    Some(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|chunk| f32::from_le_bytes(*chunk))
            .collect(),
    )
}

pub fn valid_embedding(values: &[f32]) -> bool {
    values.len() == EMBEDDING_DIM && values.iter().all(|v| v.is_finite())
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> Option<f32> {
    if a.is_empty() || a.len() != b.len() {
        return None;
    }
    let mut dot = 0.0f64;
    let mut norm_a = 0.0f64;
    let mut norm_b = 0.0f64;
    for (x, y) in a.iter().zip(b) {
        dot += f64::from(*x) * f64::from(*y);
        norm_a += f64::from(*x) * f64::from(*x);
        norm_b += f64::from(*y) * f64::from(*y);
    }
    if norm_a == 0.0 || norm_b == 0.0 {
        return None;
    }
    Some((dot / (norm_a.sqrt() * norm_b.sqrt())) as f32)
}

/// Default thresholds; above the threshold = match, below the save threshold = manual review.
pub const MATCH_THRESHOLD: f32 = 0.82;
pub const REVIEW_THRESHOLD: f32 = 0.60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchDecision {
    Matched(u32),
    Review,
    Unknown,
}

pub fn best_match(probe: &[f32], gallery: &[(u32, Vec<f32>)]) -> MatchDecision {
    let mut best: Option<(u32, f32)> = None;
    for (student_id, embedding) in gallery {
        if let Some(score) = cosine_similarity(probe, embedding)
            && best.is_none_or(|(_, current)| score > current)
        {
            best = Some((*student_id, score));
        }
    }
    match best {
        Some((student_id, score)) if score >= MATCH_THRESHOLD => MatchDecision::Matched(student_id),
        Some((_, score)) if score >= REVIEW_THRESHOLD => MatchDecision::Review,
        _ => MatchDecision::Unknown,
    }
}

/// Group photo: a student counts as present when they appear in at least `min_frames` photos.
pub fn resolve_group_vote(votes: &[Option<u32>], min_frames: usize) -> Vec<u32> {
    let mut counts: Vec<(u32, usize)> = Vec::new();
    for student in votes.iter().flatten() {
        match counts.iter_mut().find(|(id, _)| id == student) {
            Some((_, count)) => *count += 1,
            None => counts.push((*student, 1)),
        }
    }
    let mut present: Vec<u32> = counts
        .into_iter()
        .filter(|(_, count)| *count >= min_frames.max(1))
        .map(|(id, _)| id)
        .collect();
    present.sort_unstable();
    present
}

#[cfg(test)]
mod tests {
    use super::*;

    fn embedding(seed: f32) -> Vec<f32> {
        (0..EMBEDDING_DIM)
            .map(|i| seed + (i as f32 * 0.001))
            .collect()
    }

    #[test]
    fn roundtrips_embedding_bytes() {
        let values = embedding(0.5);
        let bytes = encode_embedding(&values);
        assert_eq!(bytes.len(), EMBEDDING_DIM * 4);
        assert_eq!(decode_embedding(&bytes).unwrap(), values);
        assert!(decode_embedding(&bytes[1..]).is_none());
    }

    #[test]
    fn cosine_handles_degenerate_input() {
        assert!((cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]).unwrap() - 1.0).abs() < 1e-6);
        assert!(cosine_similarity(&[], &[]).is_none());
        assert!(cosine_similarity(&[1.0], &[1.0, 2.0]).is_none());
        assert!(cosine_similarity(&[0.0, 0.0], &[1.0, 0.0]).is_none());
    }

    #[test]
    fn decides_match_review_or_unknown() {
        let probe = embedding(1.0);
        let gallery = vec![(7, embedding(1.0)), (9, embedding(-1.0))];
        assert_eq!(best_match(&probe, &gallery), MatchDecision::Matched(7));
        assert_eq!(best_match(&embedding(1.0), &[]), MatchDecision::Unknown);
    }

    #[test]
    fn counts_group_photo_frames() {
        let votes = vec![Some(1), Some(2), Some(1), None, Some(1), Some(3)];
        assert_eq!(resolve_group_vote(&votes, 2), vec![1]);
        assert_eq!(resolve_group_vote(&votes, 1), vec![1, 2, 3]);
        assert!(resolve_group_vote(&[], 1).is_empty());
    }
}
