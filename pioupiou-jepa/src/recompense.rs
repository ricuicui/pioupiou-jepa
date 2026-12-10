// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Récompense de Pioupiou : le barème strict.
//!
//! Une réponse juste rapporte 1 point, une abstention (ou une question en retour) 0,
//! une réponse fausse en coûte 10. Une seule erreur efface dix réponses justes :
//! s'abstenir vaut toujours mieux que se tromper.

/// Points d'une réponse juste.
pub const JUSTE: i64 = 1;
/// Points d'une abstention ou d'une question en retour.
pub const ABSTENTION: i64 = 0;
/// Points d'une réponse fausse.
pub const FAUSSE: i64 = -10;

/// Ce que vaut une réponse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    Juste,
    Abstention,
    Fausse,
}

impl Issue {
    /// Points de cette réponse.
    pub fn points(self) -> i64 {
        match self {
            Issue::Juste => JUSTE,
            Issue::Abstention => ABSTENTION,
            Issue::Fausse => FAUSSE,
        }
    }
}

/// Score d'un banc : additionne les points des réponses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Score {
    pub justes: usize,
    pub abstentions: usize,
    pub fausses: usize,
}

impl Score {
    /// Score à partir des trois comptes.
    pub fn depuis(justes: usize, abstentions: usize, fausses: usize) -> Self {
        Score { justes, abstentions, fausses }
    }

    /// Ajoute une réponse.
    pub fn noter(&mut self, issue: Issue) {
        match issue {
            Issue::Juste => self.justes += 1,
            Issue::Abstention => self.abstentions += 1,
            Issue::Fausse => self.fausses += 1,
        }
    }

    /// Nombre de réponses.
    pub fn total(&self) -> usize {
        self.justes + self.abstentions + self.fausses
    }

    /// Somme des points.
    pub fn points(&self) -> i64 {
        self.justes as i64 * JUSTE + self.abstentions as i64 * ABSTENTION + self.fausses as i64 * FAUSSE
    }

    /// Ligne à afficher en fin de banc.
    pub fn ligne(&self, nom: &str) -> String {
        format!(
            "récompense {nom} : {} points ({} justes ×{JUSTE:+}, {} abstentions ×{ABSTENTION}, {} fausses ×{FAUSSE}) sur {} réponses",
            self.points(),
            self.justes,
            self.abstentions,
            self.fausses,
            self.total()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_erreur_efface_dix_justes() {
        assert_eq!(Score::depuis(10, 0, 1).points(), 0);
        assert!(Score::depuis(9, 0, 1).points() < Score::depuis(0, 10, 0).points());
    }

    #[test]
    fn s_abstenir_ne_coute_rien() {
        let mut s = Score::default();
        s.noter(Issue::Juste);
        s.noter(Issue::Abstention);
        s.noter(Issue::Abstention);
        assert_eq!(s.points(), 1);
        assert_eq!(s.total(), 3);
    }

    #[test]
    fn points_par_reponse() {
        assert_eq!(Issue::Juste.points(), 1);
        assert_eq!(Issue::Abstention.points(), 0);
        assert_eq!(Issue::Fausse.points(), -10);
    }
}
