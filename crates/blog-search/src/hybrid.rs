use std::collections::HashMap;

const RRF_K: f64 = 60.0;

pub fn fuse_rrf(keyword_slugs: &[String], vector_hits: &[(String, f64)]) -> Vec<String> {
    if vector_hits.is_empty() {
        return keyword_slugs.to_vec();
    }
    let mut scores: HashMap<String, f64> = HashMap::new();
    for (rank, slug) in keyword_slugs.iter().enumerate() {
        *scores.entry(slug.clone()).or_default() += 1.0 / (RRF_K + rank as f64 + 1.0);
    }
    for (rank, (slug, _dist)) in vector_hits.iter().enumerate() {
        *scores.entry(slug.clone()).or_default() += 1.0 / (RRF_K + rank as f64 + 1.0);
    }
    let mut ranked: Vec<(String, f64)> = scores.into_iter().collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().map(|(slug, _)| slug).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rrf_promotes_items_matching_both_keyword_and_vector() {
        let kw = vec!["only-kw".into(), "both".into()];
        let vec_hits = vec![("only-vec".into(), 0.1), ("both".into(), 0.15)];
        let merged = fuse_rrf(&kw, &vec_hits);
        assert_eq!(merged[0], "both");
        assert_eq!(merged.len(), 3);
    }

    #[test]
    fn rrf_returns_keyword_order_when_vector_is_empty() {
        let kw = vec!["a".into(), "b".into()];
        assert_eq!(fuse_rrf(&kw, &[]), kw);
    }
}
