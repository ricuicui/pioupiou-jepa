// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Calcul en parallèle sur tous les cœurs du processeur, avec la seule bibliothèque
//! standard (`std::thread::scope`) : les éléments sont répartis en paquets, un par cœur,
//! et les résultats reviennent dans l'ordre.

/// Nombre de cœurs utilisables (au moins 1). `PIOUPIOU_COEURS` peut le limiter.
pub fn coeurs() -> usize {
    let machine = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    std::env::var("PIOUPIOU_COEURS").ok().and_then(|v| v.parse().ok()).map_or(machine, |n: usize| n.clamp(1, machine))
}

/// `f` appliquée à chaque élément, sur tous les cœurs ; résultats dans l'ordre des éléments.
pub fn en_parallele<T: Sync, R: Send>(elements: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let n = coeurs().min(elements.len().max(1));
    if n <= 1 || elements.len() < 64 {
        return elements.iter().map(&f).collect();
    }
    let taille = elements.len().div_ceil(n);
    std::thread::scope(|s| {
        let fils: Vec<_> = elements.chunks(taille).map(|paquet| s.spawn(|| paquet.iter().map(&f).collect::<Vec<R>>())).collect();
        fils.into_iter().flat_map(|f| f.join().expect("un fil de calcul a échoué")).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meme_resultat_dans_le_meme_ordre() {
        let v: Vec<u64> = (0..10_000).collect();
        let r = en_parallele(&v, |x| x * x);
        assert_eq!(r, v.iter().map(|x| x * x).collect::<Vec<_>>());
        assert!(coeurs() >= 1);
        assert_eq!(en_parallele(&[1, 2, 3], |x| x + 1), [2, 3, 4]);
    }
}
