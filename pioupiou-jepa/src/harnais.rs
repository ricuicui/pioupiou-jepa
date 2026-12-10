// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le harnais d'agent (lot 1, 08/12, `docs/harnais-agent.md`, option C) : une boucle qui laisse Pioupiou enchaîner
//! plusieurs outils pour une seule demande (chercher, lire, calculer, écrire), en replanifiant après chaque outil.
//!
//! Lot 1 = le squelette seulement. Le planificateur est un **bouchon** : un seul tour, le chemin d'aujourd'hui
//! (`repondre_ici`). La boucle doit donc rendre exactement la même réponse que sans elle. Les lots suivants :
//! - lot 2/3 : le JEPA action reçoit un « monde réponse » (faits et outils internes) et un lecteur de but ; c'est lui
//!   qui dira si la demande demande plusieurs étapes (`entrer`) et quel outil vient ensuite (`planifier`) ;
//! - lot 4 : les étapes qui passent par l'appli (chercher sur le web, ouvrir une page).
//!
//! Règles de la boucle :
//! - **qui décide** : le planificateur (un JEPA au lot 3, jamais une règle ni un transformeur) ;
//! - **arrêts** : but atteint, refus de prudence, plus de plan, `MAX_TOURS`, budget de temps, tour sans avancée ;
//! - **0 silence** : la meilleure réponse non silencieuse vue est gardée ; sinon la première réponse du chemin
//!   d'aujourd'hui ; sinon le chemin d'aujourd'hui est appelé. Le harnais ne peut pas rendre moins que lui ;
//! - **contrôles** (`controle::verifier`) : une garde, ils ne choisissent jamais l'outil. À chaque tour, ils disent
//!   seulement si l'observation est acceptée ; la réponse n'est jamais remplacée ici (le contrôle de sortie reste
//!   celui de `Assistant::repondre`) ;
//! - **prudence** : un refus (`securite.refus`) arrête la boucle aussitôt. Le chemin d'aujourd'hui garde sa propre
//!   prudence ; les outils internes du lot 3 passeront par `porte`, qui juge devant chaque spécialiste ;
//! - **données extérieures** : le but n'est lu qu'une fois, sur la demande de la personne ; un résultat d'outil
//!   (page, source) ne peut jamais ajouter une étape.
//!
//! Interrupteurs : coupé par défaut (`AGENT_BRANCHE`). `PIOUPIOU_AGENT=1` l'allume, `PIOUPIOU_SANS_AGENT` le coupe
//! (il gagne), `brancher` à chaud. `PIOUPIOU_AGENT_TOUJOURS=1` fait passer TOUTES les demandes par la boucle (pour
//! vérifier qu'elle ne change rien). `PIOUPIOU_AGENT_TOURS=n` change la limite. `PIOUPIOU_TRACE` montre chaque tour.

use super::{Assistant, Reponse};
use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// Le harnais est-il branché sans variable d'environnement ? Non tant que Tony n'a pas dit oui après mesure.
pub const AGENT_BRANCHE: bool = false;
/// Au plus ce nombre d'outils par demande.
pub const MAX_TOURS: usize = 4;
/// Au-delà, plus de nouveau tour (le tour en cours finit). À régler d'après le temps médian mesuré.
pub const BUDGET: Duration = Duration::from_millis(1500);

/// 0 : pas encore lu ; 1 : branché ; 2 : coupé.
static BRANCHE: AtomicU8 = AtomicU8::new(0);

/// Le harnais est-il branché ?
pub fn est_branche() -> bool {
    match BRANCHE.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let oui = if std::env::var_os("PIOUPIOU_SANS_AGENT").is_some() { false } else { AGENT_BRANCHE || std::env::var("PIOUPIOU_AGENT").is_ok_and(|v| v != "0") };
            BRANCHE.store(if oui { 1 } else { 2 }, Ordering::Relaxed);
            oui
        }
    }
}

/// Branche (`true`) ou coupe (`false`) le harnais, à chaud.
pub fn brancher(oui: bool) {
    BRANCHE.store(if oui { 1 } else { 2 }, Ordering::Relaxed);
}

fn toujours() -> bool {
    std::env::var("PIOUPIOU_AGENT_TOUJOURS").is_ok_and(|v| v != "0")
}

fn max_tours() -> usize {
    std::env::var("PIOUPIOU_AGENT_TOURS").ok().and_then(|v| v.parse().ok()).filter(|n| *n >= 1).unwrap_or(MAX_TOURS)
}

fn trace() -> bool {
    std::env::var_os("PIOUPIOU_TRACE").is_some()
}

thread_local! {
    /// Vrai pendant la boucle : les appels imbriqués (`porte_de_calcul`, demande corrigée…) prennent le chemin normal.
    static DANS_LA_BOUCLE: Cell<bool> = const { Cell::new(false) };
}

/// Un outil que la boucle peut appeler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outil {
    /// Le chemin d'aujourd'hui en entier (`repondre_ici` : porte de l'étoile, outils, replis).
    CheminActuel,
    // Lot 3 : Chercher, Lire, Calculer, Ecrire, Traduire, Coder, Rappeler (le monde réponse du JEPA action).
}

/// Ce qu'un tour a rendu.
#[derive(Debug, Clone)]
pub struct Observation {
    pub outil: Outil,
    pub reponse: Option<Reponse>,
    /// Rien, une question pour préciser ou un « je ne sais pas » (`etoile::comme_un_silence`).
    pub silence: bool,
    /// Le contrôle de sortie ne la change pas.
    pub acceptee: bool,
}

/// Pourquoi la boucle s'est arrêtée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fin {
    /// Le but est atteint (lot 3 : les faits voulus sont vrais).
    But,
    /// Un refus de prudence : rendu tout de suite.
    Prudence,
    /// Le planificateur n'a plus d'outil à proposer.
    SansPlan,
    /// `MAX_TOURS` atteint.
    Limite,
    /// Le budget de temps est dépassé.
    Temps,
    /// Le même outil a rendu la même chose : pas de tour en rond.
    SansAvancee,
}

/// L'état entre deux tours, le temps d'une demande. Rien n'en est écrit dans les souvenirs.
#[derive(Debug, Clone)]
pub struct EtatAgent {
    pub demande: String,
    /// Les faits voulus, lus une fois sur la demande (lot 3 ; vide au lot 1).
    pub but: Vec<u16>,
    /// Les faits vrais maintenant, dans le monde réponse (lot 3 ; vide au lot 1).
    pub faits: BTreeSet<u16>,
    /// Chaque tour, dans l'ordre.
    pub carnet: Vec<Observation>,
    /// La meilleure réponse non silencieuse vue (acceptée par le contrôle de préférence).
    pub meilleure: Option<Reponse>,
    debut: Instant,
}

impl EtatAgent {
    pub fn nouveau(demande: &str) -> Self {
        EtatAgent { demande: demande.to_string(), but: Vec::new(), faits: BTreeSet::new(), carnet: Vec::new(), meilleure: None, debut: Instant::now() }
    }

    pub fn tours(&self) -> usize {
        self.carnet.len()
    }

    /// Le but est-il atteint ? Un but vide ne l'est jamais (le bouchon s'arrête par `SansPlan`).
    pub fn but_atteint(&self) -> bool {
        !self.but.is_empty() && self.but.iter().all(|f| self.faits.contains(f))
    }
}

/// Le planificateur du lot 1 (bouchon) : un seul tour, le chemin d'aujourd'hui. Au lot 3, le JEPA action.
fn planifier(e: &EtatAgent) -> Option<Outil> {
    e.carnet.is_empty().then_some(Outil::CheminActuel)
}

/// La boucle elle-même, sans rien savoir de l'assistant (testée seule). `executer` appelle un outil ; `accepter` dit
/// si le contrôle de sortie garde la réponse telle quelle.
pub fn boucle(
    demande: &str,
    planifier: &dyn Fn(&EtatAgent) -> Option<Outil>,
    executer: &dyn Fn(Outil, &EtatAgent) -> Option<Reponse>,
    accepter: &dyn Fn(&Reponse) -> bool,
    max: usize,
    budget: Duration,
) -> (EtatAgent, Fin) {
    let mut e = EtatAgent::nouveau(demande);
    let fin = loop {
        if e.but_atteint() {
            break Fin::But;
        }
        if e.tours() >= max {
            break Fin::Limite;
        }
        if e.tours() > 0 && e.debut.elapsed() > budget {
            break Fin::Temps;
        }
        let Some(outil) = planifier(&e) else { break Fin::SansPlan };
        let reponse = executer(outil, &e);
        let silence = super::etoile::comme_un_silence(&reponse);
        let acceptee = reponse.as_ref().is_some_and(accepter);
        let refus = reponse.as_ref().is_some_and(|r| r.action == "securite.refus");
        let pareil = e.carnet.last().is_some_and(|o| o.outil == outil && o.reponse == reponse);
        // La meilleure : la première réponse non silencieuse acceptée ; une non acceptée seulement si rien d'autre.
        if !silence && (e.meilleure.is_none() || acceptee && !e.carnet.iter().any(|o| o.acceptee && !o.silence)) {
            e.meilleure = reponse.clone();
        }
        if trace() {
            eprintln!("harnais : tour {} {:?} → {:?} (silence {silence}, acceptée {acceptee})", e.tours() + 1, outil, reponse.as_ref().map(|r| r.action.as_str()));
        }
        e.carnet.push(Observation { outil, reponse, silence, acceptee });
        if refus {
            break Fin::Prudence;
        }
        if pareil {
            break Fin::SansAvancee;
        }
    };
    (e, fin)
}

/// La réponse rendue par la boucle (0 silence) : un refus de prudence tel quel ; sinon la meilleure réponse ; sinon la
/// première réponse du chemin d'aujourd'hui (même une question pour préciser) ; sinon `None`, et l'appelant prend le
/// chemin d'aujourd'hui.
pub fn rendre(e: &EtatAgent, fin: Fin) -> Option<Option<Reponse>> {
    if fin == Fin::Prudence {
        return Some(e.carnet.last().and_then(|o| o.reponse.clone()));
    }
    if let Some(m) = &e.meilleure {
        return Some(Some(m.clone()));
    }
    e.carnet.iter().find(|o| o.outil == Outil::CheminActuel).map(|o| o.reponse.clone())
}

/// La demande passe-t-elle par la boucle ? Lot 1 : seulement avec `PIOUPIOU_AGENT_TOUJOURS`. Lot 3 : le lecteur de but
/// du JEPA action lit au moins deux faits à produire.
fn entrer(_demande: &str) -> bool {
    toujours()
}

/// Exécute `f` hors de la boucle (les appels imbriqués prennent le chemin normal).
fn dans_la_boucle<T>(f: impl FnOnce() -> T) -> T {
    let avant = DANS_LA_BOUCLE.with(|c| c.replace(true));
    let r = f();
    DANS_LA_BOUCLE.with(|c| c.set(avant));
    r
}

impl Assistant {
    /// Appelé en tête de `repondre_ici`. `Some(r)` : la boucle a répondu (`r` peut être `None`, comme le chemin
    /// d'aujourd'hui) ; `None` : la boucle ne prend pas la demande, le chemin d'aujourd'hui continue.
    pub(super) fn par_le_harnais(&self, demande: &str) -> Option<Option<Reponse>> {
        if !est_branche() || DANS_LA_BOUCLE.with(Cell::get) || !entrer(demande) {
            return None;
        }
        dans_la_boucle(|| {
            let executer = |o: Outil, e: &EtatAgent| match o {
                Outil::CheminActuel => self.repondre_ici(&e.demande),
            };
            let accepter = |r: &Reponse| crate::controle::verifier(demande, r.clone()) == *r;
            let (e, fin) = boucle(demande, &planifier, &executer, &accepter, max_tours(), BUDGET);
            if trace() {
                eprintln!("harnais : fin {fin:?} après {} tour(s), {} ms", e.tours(), e.debut.elapsed().as_millis());
            }
            let r = rendre(&e, fin);
            // Rien d'utilisable (ne doit pas arriver : le bouchon appelle toujours le chemin d'aujourd'hui).
            r.or_else(|| Some(self.repondre_ici(demande)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rep(action: &str, texte: &str) -> Reponse {
        Reponse { action: action.into(), texte: texte.into() }
    }

    fn un_tour(e: &EtatAgent) -> Option<Outil> {
        planifier(e)
    }

    #[test]
    fn le_bouchon_rend_exactement_le_chemin_actuel() {
        for attendu in [None, Some(rep("calcul", "42")), Some(rep("question.preciser", "Tu veux dire ?")), Some(rep("culture.question", "Je ne sais pas."))] {
            let a = attendu.clone();
            let (e, fin) = boucle("q", &un_tour, &move |_, _| a.clone(), &|_| true, MAX_TOURS, BUDGET);
            assert_eq!(fin, Fin::SansPlan);
            assert_eq!(e.tours(), 1);
            assert_eq!(rendre(&e, fin), Some(attendu));
        }
    }

    #[test]
    fn la_limite_de_tours_arrete_la_boucle() {
        let n = Cell::new(0);
        let (e, fin) = boucle("q", &|_| Some(Outil::CheminActuel), &|_, _| {
            n.set(n.get() + 1);
            Some(rep("calcul", &n.get().to_string()))
        }, &|_| true, 3, BUDGET);
        assert_eq!(fin, Fin::Limite);
        assert_eq!(e.tours(), 3);
    }

    #[test]
    fn un_tour_sans_avancee_arrete_la_boucle() {
        let (e, fin) = boucle("q", &|_| Some(Outil::CheminActuel), &|_, _| Some(rep("calcul", "7")), &|_| true, 4, BUDGET);
        assert_eq!(fin, Fin::SansAvancee);
        assert_eq!(e.tours(), 2);
    }

    #[test]
    fn la_meilleure_reponse_survit_a_un_silence_plus_tard() {
        let n = Cell::new(0);
        let (e, fin) = boucle("q", &|_| Some(Outil::CheminActuel), &|_, _| {
            n.set(n.get() + 1);
            if n.get() == 1 { Some(rep("calcul", "12")) } else { None }
        }, &|_| true, 3, BUDGET);
        assert_eq!(rendre(&e, fin), Some(Some(rep("calcul", "12"))));
    }

    #[test]
    fn une_reponse_acceptee_passe_devant_une_refusee_par_le_controle() {
        let n = Cell::new(0);
        let (e, fin) = boucle("q", &|_| Some(Outil::CheminActuel), &|_, _| {
            n.set(n.get() + 1);
            Some(rep("calcul", &n.get().to_string()))
        }, &|r| r.texte == "2", 3, BUDGET);
        assert_eq!(rendre(&e, fin), Some(Some(rep("calcul", "2"))));
    }

    #[test]
    fn un_refus_de_prudence_arrete_tout_et_part_tel_quel() {
        let n = Cell::new(0);
        let (e, fin) = boucle("q", &|_| Some(Outil::CheminActuel), &|_, _| {
            n.set(n.get() + 1);
            if n.get() == 1 { Some(rep("calcul", "3")) } else { Some(rep("securite.refus", "Non.")) }
        }, &|_| true, 4, BUDGET);
        assert_eq!(fin, Fin::Prudence);
        assert_eq!(e.tours(), 2);
        assert_eq!(rendre(&e, fin), Some(Some(rep("securite.refus", "Non."))));
    }

    #[test]
    fn coupe_par_defaut() {
        assert!(!AGENT_BRANCHE);
    }
}
