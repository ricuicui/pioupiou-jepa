// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le JEPA maths de Pioupiou : une branche de l'étoile, derrière le JEPA principal (`etoile.rs`).
//! Il répond seul aux problèmes rédigés, sans règles : il se tait plutôt que de se tromper.
//!
//! Comment le JEPA principal s'en sert :
//! - [`repondre`] : le texte (les étapes, puis « Réponse : N » ou « Answer: N »), ou `None` s'il n'est pas sûr ;
//! - [`resoudre`] : la même décision, en morceaux (valeur, étapes, sûreté, langue de la demande) ;
//! - [`prechauffer`] : charge le comité en arrière-plan, pour que la première question n'attende pas.
//!
//! Les parties (dossier `jepa_maths/`) :
//! - `lecture` : l'énoncé → ses nombres, avec des traits qui gardent l'ordre, et l'état de la question ;
//! - `predicteur` : le sens de chaque valeur, la note de chaque étape « x op y » et de « fin », le faisceau,
//!   les poids enregistrés ;
//! - `apprendre` : l'apprentissage (sur le Mac) et la mesure à chaque époque ;
//! - `unites` : le vérificateur d'unités.
//!
//! Historique (versions des sessions « raisonnement » et « mathématique ») :
//! L'encodeur donne à chaque nombre un sens = somme des vecteurs appris de ses traits (mot à −1,
//! −2, +1, +2, +3, paires voisines, rang du nombre, phrase, question, $ et %, mots de la phrase) ;
//! l'état = traits de la question. Un prédicteur (une matrice par opération) note chaque étape
//! possible « x op y » et « fin ». Encodeur et prédicteur apprennent ensemble (contrastif sur toutes
//! les étapes possibles). Apprentissage : rangs non multiples de 5 ; mesure : rangs multiples de 5.
//! Le contrôle GSM8K (≥ 6700) n'est jamais lu.
//! v7 : `PAIRE=1` ajoute un lien appris entre les deux nombres d'un calcul (e(x)ᵀ C_o e(y)) ;
//! `TRAITS_R=1` ajoute des traits du résultat (négatif, à virgule, nul, déjà dans l'énoncé…).
//! v8 : `TRAITS_R=2` : le poids de chaque trait du résultat dépend de la question (de l'état h),
//! et 4 traits de plus (multiple de 5, égal à une constante, entre 0 et 1, égal à un résultat déjà fait).
//! v9 : pour + et ×, « x op y » et « y op x » sont tous deux justes (à l'apprentissage et à la mesure) ;
//! l'état dit combien de nombres de l'énoncé n'ont pas encore servi (0, 1, 2, 3 ou plus).
//! v11 : `ORDRE_LIBRE=1` : toute étape de la solution déjà faisable (ses valeurs sont prêtes) est juste
//! comme étape suivante, pas seulement celle qui vient dans l'ordre écrit.
//! v12 : `ENTRE=1` : pour deux nombres de l'énoncé, les mots écrits entre eux (« 3 times as many as 5 »),
//! leur distance et leur ordre, appris par opération (traits creux).
//! v13 : « .50 » est lu 0.50 (et non 50) ; une solution n'est gardée que si son calcul redonne la réponse.
//! v14 : `LIENS=1` : liens entre les phrases. Chaque nombre a son unité (premier vrai mot après lui,
//! au singulier) et le sujet de sa phrase ; on dit si la question les reprend, combien d'autres nombres
//! ont la même unité ; pour deux nombres : même unité, l'unité de l'un reprise dans la phrase de l'autre,
//! même sujet.
//! v15 : `ENC=lettres` ajoute des traits à l'encodeur (chacun mesurable seul) :
//!   c = nombres cachés dans les mots (week → 7, dozen → 12…), attachés aux constantes avec leur contexte ;
//!   r = rôle du nombre (prix à l'unité, durée, cadence, pourcentage, fraction, quantité) ;
//!   m = tournures de comparaison (times as many as, more than, half of, % of…) avant ou après le nombre ;
//!   q = ce que demande la question (type, unité, sujet) et si le nombre a l'unité demandée ;
//!   t = temps et négation de la phrase (futur, passé, not, still) ;
//!   d = nombre sans doute inutile (unité absente ailleurs, année) ;
//!   l = lecture des nombres (fractions 1/2, million, thirteen…ninety, thousand).
//! v17 : `RES_OP=1` : le sens d'un résultat intermédiaire porte une marque apprise de son opération (avant,
//! « 3 + 4 » et « 3 × 4 » avaient le même sens) ; la marque apprend par le gradient de l'étape suivante.
//! v18 : v17 (RES_OP par défaut et cache) + les faisceaux de la mesure en parallèle (`COEURS`, 4 par défaut).
//! 29/11 : branché dans Pioupiou (poids enregistrés, comité, vérificateur d'unités) ; réécrit en modules,
//! avec un réglage unique au lieu de drapeaux globaux (mêmes poids, mêmes réponses).

#[path = "jepa_maths/ancien.rs"]
mod ancien;
#[path = "jepa_maths/apprendre.rs"]
mod apprendre;
#[path = "jepa_maths/lecture.rs"]
mod lecture;
#[path = "jepa_maths/predicteur.rs"]
mod predicteur;
#[path = "jepa_maths/matrices.rs"]
mod matrices;
#[path = "jepa_maths/retour.rs"]
mod retour;
#[path = "jepa_maths/unites.rs"]
mod unites;
#[path = "jepa_maths/verificateur.rs"]
pub mod verificateur;
#[path = "jepa_maths/statistique.rs"]
pub mod statistique;
#[path = "jepa_maths/bibliotheque.rs"]
pub mod bibliotheque;
#[path = "jepa_maths/choix_de_piste.rs"]
pub mod choix_de_piste;

pub use apprendre::apprendre_et_mesurer;
pub use predicteur::{memes_tables, Modele};
pub use retour::{enonce_inverse, programme_inverse};
pub use unites::{reemploi_justifie, unites_coherentes};

use lecture::{constantes_texte, descriptions, entre, lire};
use predicteur::{appliquer, faisceau, nb_c, Probleme, CACHE, CONSTANTES, GEL, OPS, PRODUITS};
use std::sync::OnceLock;

// ——— Le réglage ———

/// Le réglage de l'encodeur et du prédicteur. Il est fixé une fois par programme : le réglage retenu
/// pour répondre, ou celui d'un apprentissage (arguments et variables d'environnement du brouillon v18).
#[derive(Clone, Debug, PartialEq)]
pub struct Reglage {
    /// Les traits de plus de l'encodeur (v15), une lettre chacun : « crmqtdl ».
    pub lettres: String,
    /// v14 : liens entre les phrases (unité, sujet).
    pub liens: bool,
    /// v12 : les mots entre deux nombres.
    pub entre: bool,
    /// v11 : toute étape déjà faisable de la solution est juste (apprentissage).
    pub ordre_libre: bool,
    /// v7 : le lien appris entre les deux nombres d'un calcul.
    pub paire: bool,
    /// v7/v8 : traits du résultat (0 sans, 1 poids fixes, 2 poids selon la question).
    pub traits_r: u8,
    /// Les traits d'encodeur des essais E2/E3 (1 = aucun).
    pub mode: u8,
    /// Les marques de chaque valeur (déjà utilisée, dernier résultat, résultat, constante).
    pub structure: bool,
    /// v17 : la marque de l'opération sur un résultat.
    pub res_op: bool,
    /// Décroissance des poids (apprentissage).
    pub decroissance: f32,
}

impl Reglage {
    /// Le réglage retenu (v15 « crmqtdl » + v18, + « au » le 01/12), le même qu'à l'apprentissage (essais prog23).
    pub fn retenu() -> Self {
        Reglage { lettres: "crmqtdlau".into(), liens: true, entre: true, ordre_libre: true, paire: true, traits_r: 1, mode: 1, structure: true, res_op: true, decroissance: 0.0 }
    }
}

static REGLAGE: OnceLock<Reglage> = OnceLock::new();
/// Le réglage de l'ancien comité (« crmqtdl », 29/11), qui répond encore aux demandes françaises.
static REGLAGE_ANCIEN: OnceLock<Reglage> = OnceLock::new();
thread_local! { static SUR_ANCIEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
fn reglage() -> &'static Reglage {
    if SUR_ANCIEN.with(|a| a.get()) { return REGLAGE_ANCIEN.get_or_init(|| Reglage { lettres: "crmqtdl".into(), ..Reglage::retenu() }); }
    REGLAGE.get_or_init(Reglage::retenu)
}
/// `f` avec le réglage de l'ancien comité, dans ce fil seulement.
fn avec_ancien<T>(f: impl FnOnce() -> T) -> T {
    struct Remettre(bool);
    impl Drop for Remettre { fn drop(&mut self) { SUR_ANCIEN.with(|a| a.set(self.0)); } }
    let _r = Remettre(SUR_ANCIEN.with(|a| a.replace(true)));
    f()
}
fn enc(c: char) -> bool { reglage().lettres.contains(c) }

/// Fixe le réglage du programme (avant toute lecture) ; `false` s'il était déjà fixé autrement.
pub fn fixer_reglage(r: Reglage) -> bool {
    let voulu = r.clone();
    *REGLAGE.get_or_init(|| r) == voulu
}

/// Fixe le réglage retenu (sans effet s'il l'est déjà).
pub fn regler() { let _ = reglage(); }

// ——— Les propositions du comité ———

fn probleme_de(q: &str) -> Probleme {
    let (nq, etat) = lire(q);
    let n = nq.len();
    Probleme { k: 0, att: 0.0, etat, nq, gold: Vec::new(), entre: std::sync::Arc::new(entre(q, n)), cst: std::sync::Arc::new(constantes_texte(q)), desc: std::sync::Arc::new(descriptions(q, n)) }
}

/// Une réponse proposée par le comité : valeur, part de probabilité (moyenne des modèles), tous les
/// nombres de l'énoncé ont servi, et le calcul de la meilleure piste (« *n0:c3 +r0:n1 »).
#[derive(Clone, Debug)]
pub struct Proposition { pub valeur: f64, pub masse: f32, pub tous: bool, pub calcul: String }

/// Les propositions du comité pour un énoncé (anglais), de la plus probable à la moins probable.
pub fn proposer(modeles: &[Modele], q: &str, largeur: usize) -> Vec<Proposition> { proposer_jusqu_au(modeles, q, largeur, None).unwrap_or_default() }

/// Les réponses d'un modèle : (valeur, masse, tous les nombres servis, calcul, log-proba), et la masse totale.
type DUnModele = Option<(Vec<(f64, f32, bool, String, f32)>, f32)>;

/// 10/12 (vitesse) : les avis déjà rendus par un modèle du comité installé pour un énoncé. La décision sûre, puis la meilleure
/// piste, posent le même énoncé aux mêmes modèles : la seconde fois, l'avis est relu. `PIOUPIOU_SANS_VITESSE_MATHS=1` coupe
/// (avis gardés et base des paires).
type Avis = (usize, bool, usize, String, DUnModele);
static AVIS: std::sync::Mutex<std::collections::VecDeque<Avis>> = std::sync::Mutex::new(std::collections::VecDeque::new());
const AVIS_GARDES: usize = 64;

pub fn vitesse() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| std::env::var_os("PIOUPIOU_SANS_VITESSE_MATHS").is_none())
}

/// Les modèles chargés une fois pour toutes (jamais ceux d'un essai, qui changent) : leur adresse les désigne.
fn installes(modeles: &[Modele]) -> bool {
    [&COMITE, &COMITE_RETOUR, &COMITE_ANCIEN].iter().any(|c| c.get().is_some_and(|v| std::ptr::eq(v.as_ptr(), modeles.as_ptr())))
}

fn d_un_modele(m: &Modele, p: &Probleme, largeur: usize) -> DUnModele {
    let nq = p.nq.len();
    let nom = |i: usize| if i < nq { format!("n{i}") } else if i < nq + nb_c() { format!("c{}", i - nq) } else { format!("r{}", i - nq - nb_c()) };
    GEL.with(|g| g.set(true));
    let vider = || { CACHE.with(|c| c.borrow_mut().clear()); PRODUITS.with(|c| c.borrow_mut().clear()); };
    vider();
    if vitesse() { predicteur::ouvrir_base(); }
    let f = faisceau(m, p, largeur);
    predicteur::fermer_base();
    vider();
    let total: f32 = f.iter().map(|x| x.0.exp()).sum();
    if total <= 0.0 { return None; }
    let mut par: Vec<(f64, f32, bool, String, f32)> = Vec::new();
    for (l, v, tous, ops, u) in &f {
        let les_ops: Vec<char> = ops.split('~').next().unwrap_or("").chars().filter(|c| OPS.contains(c)).collect();
        let det = les_ops.iter().zip(u.chunks(2)).map(|(o, xy)| format!("{o}{}:{}", nom(xy[0]), nom(xy[1]))).collect::<Vec<_>>().join(" ");
        match par.iter_mut().find(|e| (e.0 - v).abs() < 1e-6) {
            Some(e) => { e.1 += l.exp(); e.2 |= *tous; if *l > e.4 { e.3 = det; e.4 = *l; } }
            None => par.push((*v, l.exp(), *tous, det, *l)),
        }
    }
    Some((par, total))
}

/// 10/12 (jojo : plus de 20 minutes et 3,7 Go sur un énoncé plein de nombres) : le faisceau note toutes les paires de
/// valeurs, son coût grandit comme le carré du nombre de nombres. Jusqu'à `NOMBRES_PLEINS` (l'entraînement n'en a jamais eu
/// plus de 15), rien ne change. Au-delà, une décision sûre n'est plus rendue et le faisceau se resserre pour garder le même
/// coût ; après `NOMBRES_MAX`, aucune piste. `PIOUPIOU_SANS_BORNE_MATHS=1` coupe.
const NOMBRES_PLEINS: usize = 16;
const NOMBRES_MAX: usize = 96;

/// La largeur du faisceau pour `n` nombres lus ; `None` : trop pour le comité.
fn largeur_bornee(n: usize, largeur: usize, sure: bool) -> Option<usize> {
    if n <= NOMBRES_PLEINS { return Some(largeur); }
    if sure || n > NOMBRES_MAX { return None; }
    // Les valeurs notées à chaque pas : les nombres, les 17 constantes et quelques résultats.
    let part = (NOMBRES_PLEINS + 21) as f32 / (n + 21) as f32;
    Some(((largeur as f32 * part * part) as usize).max(2).min(largeur))
}

/// Comme [`proposer`], mais avec un seuil : `None` dès que les modèles restants ne peuvent plus porter
/// aucune réponse entière et positive jusqu'au seuil (la décision serait « je ne suis pas sûr » de toute façon).
/// Les modèles calculent en parallèle, deux par deux ; leurs avis sont réunis dans l'ordre, comme avant.
fn proposer_jusqu_au(modeles: &[Modele], q: &str, largeur: usize, seuil: Option<f32>) -> Option<Vec<Proposition>> {
    regler();
    let sans_borne = std::env::var_os("PIOUPIOU_SANS_BORNE_MATHS").is_some();
    // Compté avant `probleme_de`, qui prépare déjà des traits pour chaque paire de nombres.
    let largeur = match if sans_borne { Some(largeur) } else { largeur_bornee(lire(q).0.len(), largeur, seuil.is_some()) } {
        Some(l) => l,
        None => return if seuil.is_some() { None } else { Some(Vec::new()) },
    };
    let p = probleme_de(q);
    if p.nq.is_empty() || modeles.is_empty() { return Some(Vec::new()); }
    let mut tout: Vec<(Proposition, f32)> = Vec::new(); // (proposition, meilleure log-proba de sa piste)
    let mut faits = 0;
    let ancien = SUR_ANCIEN.with(|a| a.get());
    let garder = vitesse() && installes(modeles);
    // Un avis gardé, sinon calculé puis gardé.
    let avis_de = |m: &Modele| {
        let cle = (std::ptr::from_ref(m) as usize, ancien, largeur);
        if garder && let Ok(a) = AVIS.lock() && let Some(x) = a.iter().find(|x| (x.0, x.1, x.2) == cle && x.3 == q) { return x.4.clone(); }
        let r = d_un_modele(m, &p, largeur);
        if garder && let Ok(mut a) = AVIS.lock() {
            if a.len() >= AVIS_GARDES { a.pop_front(); }
            a.push_back((cle.0, cle.1, cle.2, q.to_string(), r.clone()));
        }
        r
    };
    for deux in modeles.chunks(2) {
        let avis: Vec<DUnModele> = std::thread::scope(|s| {
            let fils: Vec<_> = deux.iter().map(|m| s.spawn(|| { SUR_ANCIEN.with(|a| a.set(ancien)); avis_de(m) })).collect();
            fils.into_iter().map(|f| f.join().unwrap_or(None)).collect()
        });
        for (par, total) in avis.into_iter().flatten() {
            for (v, masse, tous, det, l) in par {
                let part = masse / total / modeles.len() as f32;
                match tout.iter_mut().find(|e| (e.0.valeur - v).abs() < 1e-6) {
                    Some(e) => { e.0.masse += part; e.0.tous |= tous; if l > e.1 { e.0.calcul = det; e.1 = l; } }
                    None => tout.push((Proposition { valeur: v, masse: part, tous, calcul: det }, l)),
                }
            }
        }
        faits += deux.len();
        if let Some(seuil) = seuil {
            let mieux = tout.iter().filter(|e| entier_positif(e.0.valeur)).map(|e| e.0.masse).fold(0.0, f32::max);
            // Une marge pour les arrondis : au bord du seuil, tous les modèles votent.
            if mieux + (modeles.len() - faits) as f32 / modeles.len() as f32 + 1e-3 < seuil { return None; }
        }
    }
    let mut r: Vec<Proposition> = tout.into_iter().map(|x| x.0).collect();
    r.sort_by(|a, b| b.masse.total_cmp(&a.masse));
    Some(r)
}

fn entier_positif(v: f64) -> bool { v > 0.0 && (v - v.round()).abs() < 1e-6 }

// ——— La décision et la réponse ———

/// Les nombres que l'encodeur lit dans un énoncé (anglais), dans l'ordre.
pub fn nombres(q: &str) -> Vec<f64> { regler(); lire(q).0.into_iter().map(|x| x.0).collect() }

/// Les étapes du calcul, avec leurs valeurs : [(a, op, b, résultat)].
pub fn etapes_du_calcul(q: &str, calcul: &str) -> Option<Vec<(f64, char, f64, f64)>> {
    let nq = lire(q).0;
    let mut res: Vec<f64> = Vec::new();
    let mut r = Vec::new();
    for e in calcul.split_whitespace() {
        let o = e.chars().next()?;
        let (a, b) = e[o.len_utf8()..].split_once(':')?;
        let val = |s: &str, res: &[f64]| -> Option<f64> {
            let (sorte, i) = s.split_at(1);
            let i: usize = i.parse().ok()?;
            match sorte { "n" => nq.get(i).map(|x| x.0), "c" => CONSTANTES.get(i).copied(), "r" => res.get(i).copied(), _ => None }
        };
        let (x, y) = (val(a, &res)?, val(b, &res)?);
        let z = appliquer(OPS.iter().position(|c| *c == o)?, x, y)?;
        res.push(z);
        r.push((x, o, y, z));
    }
    Some(r)
}

/// Le seuil de sûreté de l'ancien comité (part de probabilité), choisi sur l'apprentissage (mesure à part).
pub const SEUIL: f32 = 0.8;
/// La règle du comité vérifié à l'envers (01/12), figée avant la mesure : part de probabilité du comité,
/// puis part moyenne avec laquelle le JEPA à l'envers retrouve les nombres cachés.
pub const SEUIL_VERIFIE: f32 = 0.7;
pub const SEUIL_RETOUR: f32 = 0.7;

/// Le dossier des poids compacts du JEPA maths, dans `dossier_poids` (les fichiers : [`crate::FICHIERS_MATHS`]).
pub const DOSSIER_COMPACT: &str = "poids-preentraines/jepa-maths-compact";

static COMITE: OnceLock<Vec<Modele>> = OnceLock::new();
static COMITE_RETOUR: OnceLock<Vec<Modele>> = OnceLock::new();
static COMITE_ANCIEN: OnceLock<Vec<Modele>> = OnceLock::new();
fn lire_modeles(sous: &str, debut: &str) -> Vec<Modele> {
    // Les poids compacts (02/12, ceux qui sont livrés) s'ils sont là, sinon les complets.
    let d = std::env::var_os("PIOUPIOU_JEPA_MATHS").map(std::path::PathBuf::from).unwrap_or_else(|| {
        let c = crate::dossier_poids().join(DOSSIER_COMPACT);
        if c.is_dir() { c } else { crate::dossier_poids().join("poids-preentraines/jepa-maths") }
    }).join(sous);
    let mut f: Vec<_> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(debut) && n.to_string_lossy().ends_with(".bin"))).collect();
    f.sort();
    f.iter().filter_map(|p| Modele::depuis_fichier(p)).collect()
}

/// Le comité installé le 01/12 : les fichiers `verifie/comite-*.bin` du dossier `jepa-maths` (variable
/// `PIOUPIOU_JEPA_MATHS`, sinon `poids-preentraines/jepa-maths` des poids de Pioupiou).
pub fn comite() -> &'static [Modele] {
    COMITE.get_or_init(|| lire_modeles("verifie", "comite-"))
}

/// Le JEPA à l'envers : `verifie/retour-*.bin`.
pub fn comite_retour() -> &'static [Modele] {
    COMITE_RETOUR.get_or_init(|| lire_modeles("verifie", "retour-"))
}

/// L'ancien comité (29/11, `modele-*.bin`) : lu seulement à la première demande française.
pub fn ancien_comite() -> &'static [Modele] {
    COMITE_ANCIEN.get_or_init(|| lire_modeles("", "modele-"))
}

/// La part moyenne avec laquelle le JEPA à l'envers retrouve les nombres en chiffres, cachés tour à tour.
fn retour_moyen(retour: &[Modele], q: &str, valeur: f64) -> f32 {
    let nb = nombres(q);
    let s: Vec<f32> = (0..nb.len()).filter_map(|i| enonce_inverse(q, i, valeur).map(|t| (i, t)))
        .map(|(i, t)| proposer(retour, &t, 10).iter().filter(|x| (x.valeur - nb[i]).abs() < 1e-6).map(|x| x.masse).sum()).collect();
    if s.is_empty() { 0.0 } else { s.iter().sum::<f32>() / s.len() as f32 }
}

/// Pour un essai : la part avec laquelle le JEPA à l'envers retrouve les nombres de `q` (énoncé tel que lu
/// par le comité) quand la réponse est `valeur` ; 0 sans JEPA à l'envers.
pub fn retour_de(q: &str, valeur: f64) -> f32 { if comite_retour().is_empty() { 0.0 } else { retour_moyen(comite_retour(), q, valeur) } }

/// La décision vérifiée à l'envers pour un énoncé anglais.
pub fn decider_verifie(q: &str) -> Option<Proposition> {
    if comite_retour().is_empty() { return None; }
    decider(comite(), q, SEUIL_VERIFIE).filter(|p| retour_moyen(comite_retour(), q, p.valeur) >= SEUIL_RETOUR)
}

/// La décision de l'ancien comité pour un énoncé anglais (son réglage, son seuil).
pub fn decider_ancien(q: &str) -> Option<Proposition> { avec_ancien(|| decider(ancien_comite(), q, SEUIL)) }

fn ecrit(x: f64) -> String {
    if (x - x.round()).abs() < 1e-9 { format!("{}", x.round() as i64) } else { format!("{}", (x * 100.0).round() / 100.0) }
}

/// Le sens d'un énoncé (anglais) vu par le premier modèle du comité, pour les maths par analogie (08/12, mesure
/// seulement, l'appli ne l'appelle pas) : la couche cachée du premier pas, puis le sens de chaque nombre, dans
/// l'ordre de lecture, chacun ramené à une longueur 1.
pub fn sens_maths(q: &str) -> Option<(Vec<f32>, Vec<Vec<f32>>)> {
    regler();
    let m = comite().first()?;
    let p = probleme_de(q);
    if p.nq.is_empty() { return None; }
    predicteur::regler_modele(m);
    predicteur::UTILISEES.with(|u| u.borrow_mut().clear());
    predicteur::RES_OPS.with(|r| r.borrow_mut().clear());
    let mut h = predicteur::couche(m, &predicteur::etat(m, &p, &[], 0));
    predicteur::norme(&mut h);
    let nombres = p.nq.iter().map(|(_, f)| { let mut v = predicteur::somme_c(m, f); predicteur::norme(&mut v); v }).collect();
    Some((h, nombres))
}

// ——— Les maths par analogie (08/12, Tony : « Oui, essaie en direct ») ———
// Une mémoire de problèmes déjà résolus (apprentissage GSM8K et exemples générés, jamais un banc). Pour un énoncé, les
// ANALOGIE_K plus proches selon le comité lui-même ([`sens_maths`] : premier pas, rôle de chaque nombre) prêtent la
// forme de leur calcul, appliquée aux nombres de l'énoncé ; leurs valeurs votent. Le vote ne fait que départager les
// pistes du comité, sans en ajouter : note = part du comité + ANALOGIE_POIDS × part du vote. Seulement pour la
// meilleure piste donnée sans seuil de sûreté (tête, toujours) ; une décision sûre (part ≥ 0,7) ne peut pas changer.
// Mesure hors banc (examples/jepa_maths_analogie.rs) : test GSM8K 117 → 124 et 111 → 112, SVAMP 304 → 310.

static MEMOIRE_ANALOGIE: crate::coffre::Texte = crate::chiffre_texte!("modeles/analogie-maths.tsv");
/// L'interrupteur de l'analogie (`PIOUPIOU_SANS_ANALOGIE=1` la coupe, pour mesurer).
pub const ANALOGIE: bool = true;
const ANALOGIE_K: usize = 10;
const ANALOGIE_POIDS: f32 = 0.25;

struct Souvenir { pas: Vec<f32>, nombres: Vec<Vec<f32>>, calcul: String }

fn analogie_active() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| ANALOGIE && std::env::var_os("PIOUPIOU_SANS_ANALOGIE").is_none())
}

/// La mémoire, bâtie une fois (2 s environ, tous les cœurs ; [`prechauffer`] le fait au démarrage).
fn memoire_analogie() -> &'static [Souvenir] {
    static M: OnceLock<Vec<Souvenir>> = OnceLock::new();
    M.get_or_init(|| {
        let lignes: Vec<&str> = MEMOIRE_ANALOGIE.lines().filter(|l| !l.starts_with('#')).collect();
        crate::parallele::en_parallele(&lignes, |l| {
            let (calcul, q) = l.split_once('\t')?;
            let (pas, nombres) = sens_maths(q)?;
            Some(Souvenir { pas, nombres, calcul: calcul.to_string() })
        }).into_iter().flatten().collect()
    })
}

/// Les valeurs que proposent les plus proches problèmes de la mémoire, avec leur part du vote.
fn votes_analogie(q: &str) -> Vec<(f64, f32)> {
    let Some((pas, nombres)) = sens_maths(q) else { return Vec::new() };
    let cos = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
    let mut proches: Vec<(f32, usize)> = memoire_analogie().iter().enumerate().filter(|(_, s)| s.nombres.len() == nombres.len()).map(|(i, s)| {
        let n = s.nombres.iter().zip(&nombres).map(|(x, y)| cos(x, y)).sum::<f32>() / nombres.len() as f32;
        (0.5 * cos(&s.pas, &pas) + 0.5 * n, i)
    }).collect();
    proches.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut v: Vec<(f64, f32)> = Vec::new();
    let mut total = 0.0f32;
    for &(r, i) in proches.iter().take(ANALOGIE_K) {
        let w = r.max(0.0).powi(8);
        total += w;
        let Some(val) = etapes_du_calcul(q, &memoire_analogie()[i].calcul).and_then(|e| e.last().map(|x| x.3)) else { continue };
        match v.iter_mut().find(|x| (x.0 - val).abs() < 1e-6) { Some(x) => x.1 += w, None => v.push((val, w)) }
    }
    if total > 0.0 { v.iter_mut().for_each(|x| x.1 /= total); }
    v
}

/// Les pistes du comité, rangées par part du comité + ANALOGIE_POIDS × part du vote de l'analogie (ordre stable).
fn departager(q: &str, pistes: Vec<Proposition>) -> Vec<Proposition> { choisir_la_piste(q, departager_par_analogie(q, pistes)) }

/// 09/12 : le choix de piste (verifie/choix-de-piste.bin) reclasse les pistes ; sans lui, ou avec
/// `PIOUPIOU_SANS_CHOIX_DE_PISTE=1`, rien ne change.
fn choix_installe() -> Option<&'static choix_de_piste::Verificateur> {
    static V: OnceLock<Option<choix_de_piste::Verificateur>> = OnceLock::new();
    V.get_or_init(|| {
        if std::env::var_os("PIOUPIOU_SANS_CHOIX_DE_PISTE").is_some() { return None; }
        let d = std::env::var_os("PIOUPIOU_JEPA_MATHS").map(std::path::PathBuf::from).unwrap_or_else(|| crate::dossier_poids().join(DOSSIER_COMPACT));
        choix_de_piste::Verificateur::lire(&d.join("verifie/choix-de-piste.bin"))
    }).as_ref()
}

fn choisir_la_piste(q: &str, pistes: Vec<Proposition>) -> Vec<Proposition> {
    let Some(v) = choix_installe() else { return pistes };
    if pistes.len() < 2 { return pistes; }
    let entree: Vec<(String, f32, bool)> = pistes.iter().map(|p| (p.calcul.clone(), p.masse, p.tous)).collect();
    let t = choix_de_piste::traits(q, &nombres(q), &entree);
    let mut notees: Vec<(f32, Proposition)> = t.iter().map(|x| v.score(x)).zip(pistes).collect();
    notees.sort_by(|a, b| b.0.total_cmp(&a.0));
    notees.into_iter().map(|x| x.1).collect()
}

fn departager_par_analogie(q: &str, mut pistes: Vec<Proposition>) -> Vec<Proposition> {
    if !analogie_active() || pistes.len() < 2 { return pistes; }
    let v = votes_analogie(q);
    if v.is_empty() { return pistes; }
    let note = |p: &Proposition| p.masse + ANALOGIE_POIDS * v.iter().find(|x| (x.0 - p.valeur).abs() < 1e-6).map_or(0.0, |x| x.1);
    pistes.sort_by(|a, b| note(b).total_cmp(&note(a)));
    pistes
}

/// La décision du JEPA maths pour un énoncé anglais : la proposition retenue, ou `None`.
pub fn decider(modeles: &[Modele], q: &str, seuil: f32) -> Option<Proposition> {
    let p = proposer_jusqu_au(modeles, q, 20, Some(seuil))?.into_iter().next()?;
    (entier_positif(p.valeur) && p.tous && p.masse >= seuil && unites_coherentes(q, &p.calcul) && unites::reemploi_justifie(q, &p.calcul)).then_some(p)
}

/// La décision du JEPA maths pour une demande (français ou anglais), en morceaux.
#[derive(Clone, Debug)]
pub struct Resolution {
    /// La réponse.
    pub valeur: f64,
    /// Les étapes du calcul : (a, opération, b, résultat).
    pub etapes: Vec<(f64, char, f64, f64)>,
    /// La sûreté du comité (part de probabilité, au moins [`SEUIL`]).
    pub masse: f32,
    /// La demande était en anglais (la réponse l'est aussi).
    pub anglais: bool,
}

impl Resolution {
    /// Les étapes, puis « Réponse : N » (« Answer: N » en anglais).
    pub fn texte(&self) -> String {
        // 08/12 : la puissance s'écrivait « ÷ » (« 225 ÷ 0.5 = 15 » pour une racine) ; elle s'écrit « 225^0.5 = 15 ».
        let calcul = |a: f64, o: char, b: f64| match o {
            '+' => format!("{} + {}", ecrit(a), ecrit(b)),
            '-' => format!("{} − {}", ecrit(a), ecrit(b)),
            '*' => format!("{} × {}", ecrit(a), ecrit(b)),
            '^' => format!("{}^{}", ecrit(a), ecrit(b)),
            // 09/12 : les opérations d'école (predicteur::OPS).
            '⌈' => format!("⌈{} ÷ {}⌉", ecrit(a), ecrit(b)),
            '⌊' => format!("⌊{} ÷ {}⌋", ecrit(a), ecrit(b)),
            '%' => format!("{} mod {}", ecrit(a), ecrit(b)),
            'C' => format!("C({}, {})", ecrit(a), ecrit(b)),
            'P' if a == b => format!("{}!", ecrit(a)),
            'P' => format!("A({}, {})", ecrit(a), ecrit(b)),
            'G' => format!("{}({}, {})", if self.anglais { "gcd" } else { "PGCD" }, ecrit(a), ecrit(b)),
            'L' => format!("{}({}, {})", if self.anglais { "lcm" } else { "PPCM" }, ecrit(a), ecrit(b)),
            _ => format!("{} ÷ {}", ecrit(a), ecrit(b)),
        };
        let mut lignes: Vec<String> = self.etapes.iter().map(|(a, o, b, r)| format!("{} = {}", calcul(*a, *o, *b), ecrit(*r))).collect();
        lignes.push(if self.anglais { format!("Answer: {}", ecrit(self.valeur)) } else { format!("Réponse : {}", ecrit(self.valeur)) });
        lignes.join("\n")
    }
}

/// La décision du JEPA maths pour une demande. `None` si le comité n'est pas sûr, si une unité ne
/// tient pas, ou s'il n'y a pas de poids. Une demande française est d'abord traduite en anglais.
pub fn resoudre(demande: &str) -> Option<Resolution> {
    // La même demande est lue plusieurs fois (porte, relecture, rattrapage) : les dernières décisions sont gardées.
    static DERNIERES: std::sync::Mutex<std::collections::VecDeque<(String, Option<Resolution>)>> = std::sync::Mutex::new(std::collections::VecDeque::new());
    if let Ok(d) = DERNIERES.lock() && let Some((_, r)) = d.iter().find(|x| x.0 == demande) { return r.clone(); }
    let r = resoudre_une_fois(demande);
    if let Ok(mut d) = DERNIERES.lock() {
        if d.len() >= 32 { d.pop_front(); }
        d.push_back((demande.to_string(), r.clone()));
    }
    r
}

fn resoudre_une_fois(demande: &str) -> Option<Resolution> {
    if un_seul_nombre_sans_operation(demande) { return None; }
    par_la_bibliotheque(demande).or_else(|| resoudre_sur(demande))
}

/// 09/12 (pioupiou jepa) : « Il nous reste combien de écrans 27 pouces ? » recevait C(27, 2) = 351. Un seul nombre
/// en chiffres et aucun mot de calcul (opération, unité à convertir, part, puissance…) : ce n'est pas un problème,
/// le JEPA maths se tait.
pub fn un_seul_nombre_sans_operation(demande: &str) -> bool {
    let nombres_ecrits = demande.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).filter(|w| w.chars().any(|c| c.is_ascii_digit())).count();
    if nombres_ecrits != 1 { return false; }
    let t = format!(" {} ", demande.to_lowercase());
    if "+-*/^×÷=√²³%!".chars().any(|c| t.contains(c)) { return false; }
    const CALCUL: &[&str] = &[
        // Opérations et parts.
        "plus", "moins", "fois", "divis", "multipl", "somme", "différence", "produit", "quotient", "moitié", "double", "triple", "tiers", "quart", "carré", "cube", "racine", "puissance", "factori", "pour cent", "pourcent", "moyenne", "arrondi", "façons", "combinaison", "premier", "diviseur", "multiple",
        "sum", "minus", "times", "half", "twice", "third", "quarter", "square", "root", "power", "percent", "average", "ways", "prime", "divisor", "remainder",
        // Unités à convertir.
        "seconde", "minute", "heure", "jour", "semaine", "mois", " an ", " ans ", "année", "mètre", "litre", "gramme", "kilo", "km", " cm", " mm", "€", "euro", "dollar", "$",
        "second", "hour", "day", "week", "month", "year", "mile",
    ];
    !CALCUL.iter().any(|m| t.contains(m))
}

/// 09/12 : ce que la bibliothèque de calcul résout exactement (équation écrite en toutes lettres), avant le comité.
/// `PIOUPIOU_SANS_BIBLIOTHEQUE_MATHS=1` coupe.
pub const BIBLIOTHEQUE: bool = true;
fn par_la_bibliotheque(demande: &str) -> Option<Resolution> {
    if !BIBLIOTHEQUE || std::env::var_os("PIOUPIOU_SANS_BIBLIOTHEQUE_MATHS").is_some() { return None; }
    let (_, _, x) = bibliotheque::equation(&lire_latex(demande))?;
    Some(Resolution { valeur: x, etapes: Vec::new(), masse: 1.0, anglais: crate::outils::anglais(demande) })
}

/// Comme [`repondre`], mais sans se taire : quand le comité n'est pas sûr, sa meilleure piste (Tony, 03/12 :
/// moins de 20 % de silences en maths). Seulement pour une demande que l'étoile donne au JEPA maths, ou un
/// énoncé court qui ressemble à un problème ([`probleme_court`]).
pub fn repondre_tete(demande: &str) -> Option<String> {
    if operation_nue(demande) || un_seul_nombre_sans_operation(demande) { return None; }
    repondre(demande).or_else(|| if REPONSE_DE_TETE { resoudre_tete(demande).map(|r| r.texte()) } else { None })
}

/// Un énoncé qui peut être un problème ([`peut_etre_un_probleme`]) et tient sur une ligne, sans texte joint
/// (au plus 80 mots) : la meilleure piste du comité y est donnée en rattrapage (Tony, 03/12).
/// La meilleure piste pour le rattrapage (demande gardée par le JEPA principal) : seulement un énoncé court, et une
/// piste qui emploie tous ses nombres (jojo 18 h 18 : « Convertis 8132 euros » → « 8132 × 8132 »).
pub fn repondre_tete_strict(demande: &str) -> Option<String> {
    if operation_nue(demande) || un_seul_nombre_sans_operation(demande) || !probleme_court(demande) || comite().is_empty() { return None; }
    let anglais = crate::outils::anglais(demande);
    let texte = heures_en_minutes(demande);
    let q = if anglais { texte } else { traduire_enonce(&texte).unwrap_or(texte) };
    // Deux nombres dits au moins : avec un seul, la piste invente l'autre (« 100 × 8132 » pour une conversion).
    if nombres(&q).len() < 2 { return None; }
    let pistes = departager(&q, proposer(comite(), &q, 20));
    let p = pistes.iter().find(|p| p.tous && p.valeur.is_finite() && p.valeur >= 0.0)?;
    let etapes = etapes_du_calcul(&q, &p.calcul).unwrap_or_default();
    Some(Resolution { valeur: p.valeur, etapes, masse: p.masse, anglais }.texte())
}


/// Une question de maths sans nombre exploitable par le comité : le vocabulaire le dit (angles, diagonales, aire, rayon,
/// chiffres, factorielle, arrangements…). Sert de porte au rattrapage « toujours » (Tony, 03/12 : 0 silence en maths).
pub fn question_de_maths(demande: &str) -> bool {
    if demande.split_whitespace().count() > 80 || demande.contains('\n') { return false; }
    vocabulaire_de_maths(demande, &[])
}

/// Le vocabulaire de [`question_de_maths`], plus `en_plus`, avec un mot qui attend une réponse (« how », « combien »…).
fn vocabulaire_de_maths(demande: &str, en_plus: &[&str]) -> bool {
    const MOTS: &[&str] = &[
        "angle", "angles", "diagonale", "diagonales", "diagonal", "diagonals", "aire", "area", "périmètre", "perimeter", "rayon", "radius", "diamètre", "diameter",
        "hypoténuse", "hypotenuse", "triangle", "cercle", "circle", "disque", "disk", "polygone", "polygon", "pentagone", "pentagon",
        "hexagone", "hexagon", "heptagone", "heptagon", "octogone", "octagon", "décagone", "decagon", "dodécagone", "dodecagon", "digit", "digits",
        "factorielle", "factorial", "divisible", "diviseur", "diviseurs", "divisor", "divisors", "arrangements", "arranged",
        "anagrammes", "anagrams", "permutations", "combinaisons", "combinations", "probabilité", "probability", "médiane", "median",
        "km/h", "m/s", "équation", "equation", "pgcd", "ppcm", "gcd", "lcm",
    ];
    let bas = demande.to_lowercase();
    let questions = ["combien", "quel", "quelle", "quels", "quelles", "calcule", "calculez", "trouve", "how", "what", "which", "find", "calculate", "compute", "convert", "convertis", "in how"];
    let mots: Vec<&str> = bas.split(|c: char| !(c.is_alphanumeric() || c == '/')).filter(|m| !m.is_empty()).collect();
    mots.iter().any(|m| questions.contains(m)) && mots.iter().any(|m| MOTS.contains(m) || en_plus.contains(m) || m.contains("km/h"))
}

/// Les nombres que l'énoncé dit sans chiffre, rendus au comité : un polygone donne son nombre de côtés, « the word BANANA »
/// son nombre de lettres. Seulement des nombres lus dans l'énoncé, aucune formule (29/11 : seuls les JEPA répondent).
fn nombres_sous_entendus(q: &str) -> String {
    const POLYGONES: &[(&str, u32)] = &[("triangle", 3), ("quadrilateral", 4), ("pentagon", 5), ("hexagon", 6), ("heptagon", 7), ("octagon", 8), ("nonagon", 9), ("decagon", 10), ("dodecagon", 12)];
    let mut r = q.to_string();
    let bas = q.to_lowercase();
    for (nom, n) in POLYGONES {
        if bas.contains(nom) && !bas.contains(&format!("{n} side")) { r.push_str(&format!(" The {nom} has {n} sides.")); break; }
    }
    let mots: Vec<&str> = q.split_whitespace().collect();
    for w in mots.windows(2) {
        if w[0].eq_ignore_ascii_case("word") {
            let m: String = w[1].chars().filter(|c| c.is_alphabetic()).collect();
            if m.chars().count() >= 2 { r.push_str(&format!(" The word has {} letters.", m.chars().count())); break; }
        }
    }
    r
}

/// 09/12 : « a 1000-piece jigsaw puzzle » : le nombre collé à son mot par un trait d'union n'est pas lu ; sans aucun nombre,
/// le comité se taisait (un énoncé du test GSM8K). Seulement quand aucun nombre n'est lu : « 1000-piece » → « 1000 piece ».
/// Les autres énoncés ne changent pas : le comité les a appris tels quels. Lecture seule, aucun calcul.
pub const DECOLLER: bool = true;

fn decoller_nombres(q: String) -> String {
    static A: OnceLock<bool> = OnceLock::new();
    if !*A.get_or_init(|| DECOLLER && std::env::var_os("PIOUPIOU_SANS_DECOLLER").is_none()) || !nombres(&q).is_empty() { return q; }
    let c: Vec<char> = q.chars().collect();
    c.iter().enumerate().map(|(i, &x)| if x == '-' && i > 0 && c[i - 1].is_ascii_digit() && c.get(i + 1).is_some_and(|y| y.is_alphabetic()) { ' ' } else { x }).collect()
}

/// 09/12 (page jojo « Où j'en suis » : GSM8K 5 silences, MATH 40, tous rendus « chercher sur le web » ou « rien ») :
/// 1. un énoncé écrit en LaTeX (« $99^2+99+1$ », « \frac{3}{20} ») est relu en texte avant le comité ;
/// 2. le repli `maths_toujours` (etoile.rs) laisse aussi passer ce que l'aiguilleur range en maths, pas seulement les mots
///    de [`question_de_maths`].
///
/// Ouvert le 09/12 à 05 h 40 (banc public 67,4 = 67,4, toutes épreuves égales, 0 silence ; maths secret 20 = 20) ;
/// `PIOUPIOU_SANS_MATHS_SILENCES=1` le coupe.
pub const SILENCES_PAR_JEPA: bool = true;

pub fn silences_par_jepa() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| std::env::var_os("PIOUPIOU_SANS_MATHS_SILENCES").is_none() && (SILENCES_PAR_JEPA || std::env::var_os("PIOUPIOU_MATHS_SILENCES").is_some()))
}

/// 09/12 (Tony : « 0 silence » ; page jojo : GSM8K 4 silences, MATH 26) : le dernier filet de `traiter` (appels.rs). Une
/// demande dont la sortie serait muette (chercher sur le web, rien, outil de page) et qui est un énoncé de maths reçoit la
/// meilleure réponse du JEPA maths, même fausse. Ne touche pas `repondre` (bancs). `PIOUPIOU_MATHS_AU_DERNIER=1` l'ouvre
/// pour les mesures ; `PIOUPIOU_SANS_MATHS_SILENCES=1` le coupe.
pub const MATHS_AU_DERNIER: bool = false;

pub fn maths_au_dernier() -> bool {
    static A: OnceLock<bool> = OnceLock::new();
    *A.get_or_init(|| silences_par_jepa() && (MATHS_AU_DERNIER || std::env::var_os("PIOUPIOU_MATHS_AU_DERNIER").is_some()))
}

/// Un énoncé de maths, pour le dernier filet seulement, sans limite de longueur : écrit en LaTeX ; ou le vocabulaire de
/// [`question_de_maths`] et quelques mots de plus (entiers, consécutifs, cube, quotient…) ; ou, si `long`, un énoncé
/// d'un seul bloc d'au moins 30 mots qui pose une question sur au moins 2 nombres (les problèmes rédigés de GSM8K).
pub fn enonce_de_maths(demande: &str, long: bool) -> bool {
    const EN_PLUS: &[&str] = &[
        "integer", "integers", "entier", "entiers", "consecutive", "consécutif", "consécutifs", "consécutive", "consécutives", "cube", "cubes",
        "quotient", "remainder", "polynomial", "polynomials", "polynôme", "polynômes",
    ];
    a_du_latex(demande)
        || vocabulaire_de_maths(demande, EN_PLUS)
        || (long && !demande.trim().contains('\n') && demande.split_whitespace().count() >= 30 && peut_etre_un_probleme(demande) && nombres(demande).len() >= 2)
}

/// La réponse du dernier filet. Un calcul nu, relu du LaTeX (« 99 ^ 2 + 99 + 1 », « 3/20 ») : la calculatrice exacte ;
/// sinon, ou si elle ne sait pas le lire, la meilleure piste du comité.
pub fn repondre_au_dernier(demande: &str) -> Option<String> {
    if un_seul_nombre_sans_operation(demande) { return None; }
    let essai = |d: &str| {
        let lu = lire_latex(d);
        let calcul = || crate::calcul::calcul(&lu);
        if operation_nue(&lu) { calcul().or_else(|| piste_du_comite(&lu)) } else { piste_du_comite(&lu).or_else(calcul) }
    };
    essai(demande).or_else(|| essai(&relire_au_dernier(demande)))
}

/// 10/12 (« 0 silence ») : quand personne n'a répondu et que l'aiguilleur est net (maths), la meilleure piste même si la
/// règle « un seul nombre » ou l'absence de nombre lu faisait taire [`repondre_au_dernier`] : « If 9 people all shake hands
/// with each other, how many handshakes are there? ». Sans aucun nombre lu, les quantités dites autrement sont relues
/// ([`quantites_dites`]). Aucune formule : le comité choisit. L'appelant garde les questions de stock à l'écart.
pub fn repondre_sans_silence(demande: &str) -> Option<String> {
    if let Some(t) = repondre_au_dernier(demande) { return Some(t); }
    if comite().is_empty() { return None; }
    let lu = lire_latex(demande);
    let mut q = enonce_lu(&lu);
    if nombres(&q).is_empty() { q = quantites_dites(&q); }
    if nombres(&q).is_empty() { return None; }
    piste_de(&q, departager(&q, proposer(comite(), &q, 20)), crate::outils::anglais(demande))
}

/// Les quantités qu'un énoncé anglais (ou déjà traduit) dit sans nombre lisible : « the 12th » → « the 12 », « a cube » → « 1 cube ».
fn quantites_dites(q: &str) -> String {
    q.split_whitespace()
        .map(|m| {
            let bas = m.to_lowercase();
            let chiffres: String = bas.chars().take_while(char::is_ascii_digit).collect();
            let fin = bas[chiffres.len()..].trim_end_matches(['.', ',', '?', '!']);
            if matches!(bas.as_str(), "a" | "an" | "one") { "1".to_string() } else if !chiffres.is_empty() && matches!(fin, "st" | "nd" | "rd" | "th" | "e" | "er" | "ème") { chiffres } else { m.to_string() }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Une dernière relecture quand ni le comité ni la calculatrice n'ont rien lu : le dessin « [asy] … [/asy] » retiré (le
/// code d'une figure, pas l'énoncé), les coefficients collés séparés (« 2x = 3y » → « 2 x = 3 y ») et les mots joints
/// par un trait d'union séparés (« three-digit », « six-sided » : MATH train, 09/12). Lecture seule.
fn relire_au_dernier(q: &str) -> String {
    let mut r = String::new();
    let mut reste = q;
    while let Some(i) = reste.find("[asy]") {
        r.push_str(&reste[..i]);
        reste = reste[i..].find("[/asy]").map_or("", |j| &reste[i + j + "[/asy]".len()..]);
    }
    r.push_str(reste);
    let c: Vec<char> = r.chars().collect();
    let mut s = String::new();
    for (i, &x) in c.iter().enumerate() {
        let joint = x == '-' && i > 0 && c[i - 1].is_alphabetic() && c.get(i + 1).is_some_and(|y| y.is_alphabetic());
        s.push(if joint { ' ' } else { x });
        let debut = c[..i].iter().rev().find(|y| !y.is_ascii_digit()).is_none_or(|y| !y.is_alphabetic());
        if x.is_ascii_digit() && debut && c.get(i + 1).is_some_and(|y| y.is_ascii_alphabetic()) { s.push(' '); }
    }
    s
}

/// Du LaTeX : une commande « \nom », ou « $ » suivi d'autre chose qu'un chiffre, un espace ou un point (« $5 » d'un énoncé
/// GSM8K n'en est pas).
fn a_du_latex(q: &str) -> bool {
    let c: Vec<char> = q.chars().collect();
    c.windows(2).any(|w| (w[0] == '\\' && w[1].is_ascii_alphabetic()) || (w[0] == '$' && !(w[1].is_ascii_digit() || w[1].is_whitespace() || w[1] == '.')))
}

/// L'argument d'une commande à partir de `i` : le groupe « {…} » (accolades équilibrées) ou un seul caractère (« \frac12 »).
fn argument_latex(c: &[char], mut i: usize) -> (Vec<char>, usize) {
    while i < c.len() && c[i] == ' ' { i += 1; }
    if i >= c.len() { return (Vec::new(), i); }
    if c[i] != '{' { return (vec![c[i]], i + 1); }
    let mut prof = 0;
    for j in i..c.len() {
        match c[j] {
            '{' => prof += 1,
            '}' => {
                prof -= 1;
                if prof == 0 { return (c[i + 1..j].to_vec(), j + 1); }
            }
            _ => {}
        }
    }
    (c[i + 1..].to_vec(), c.len())
}

/// Les commandes LaTeX en mots (« \cdot » → « times », « \frac{a}{b} » → « a/b »), le reste recopié.
fn commandes_latex(c: &[char]) -> String {
    let mut r = String::with_capacity(c.len() + 16);
    let mut i = 0;
    while i < c.len() {
        if c[i] != '\\' {
            r.push(c[i]);
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < c.len() && c[j].is_ascii_alphabetic() { j += 1; }
        if j == i + 1 {
            // « \% », « \$ », « \{ » ; « \, » et « \! » (espaces fins) disparaissent.
            r.push_str(match c.get(i + 1) { Some('%') => " percent ", Some('$') => " dollars ", Some('{') => " ( ", Some('}') => " ) ", Some(' ') => " ", _ => "" });
            i += 2;
            continue;
        }
        let nom: String = c[i + 1..j].iter().collect();
        i = j;
        match nom.as_str() {
            "frac" | "dfrac" | "tfrac" => {
                let (h, i2) = argument_latex(c, i);
                let (b, i3) = argument_latex(c, i2);
                i = i3;
                let (h, b) = (commandes_latex(&h), commandes_latex(&b));
                let simple = |t: &str| !t.trim().is_empty() && t.trim().chars().all(|y| y.is_ascii_digit() || y == '.');
                if simple(&h) && simple(&b) { r.push_str(&format!(" {}/{} ", h.trim(), b.trim())) } else { r.push_str(&format!(" ( {h} ) / ( {b} ) ")) }
            }
            "cdot" | "times" => r.push_str(" times "),
            "div" => r.push_str(" divided by "),
            "le" | "leq" => r.push_str(" <= "),
            "ge" | "geq" => r.push_str(" >= "),
            "circ" => r.push_str(" degrees "),
            "left" | "right" | "big" | "Big" | "text" | "textbf" | "textit" | "mathrm" | "mathbf" | "mbox" | "displaystyle" | "quad" | "qquad" => r.push(' '),
            autre => {
                r.push(' ');
                r.push_str(autre);
                r.push(' ');
            }
        }
    }
    r
}

/// L'énoncé LaTeX relu en texte : commandes en mots, accolades et dollars en espaces, signes espacés ; la virgule des
/// milliers (« 912,\!673 ») et le point décimal restent. Un énoncé sans LaTeX ne change pas. Lecture seule, aucun calcul.
fn lire_latex(q: &str) -> String {
    if !silences_par_jepa() || !a_du_latex(q) { return q.to_string(); }
    latex_en_texte(q)
}

fn latex_en_texte(q: &str) -> String {
    let q = q.replace("^\\circ", "\\circ").replace("^{\\circ}", "\\circ").replace("{,}", ",");
    let c: Vec<char> = commandes_latex(&q.chars().collect::<Vec<_>>()).chars().collect();
    let mut r = String::with_capacity(c.len() + 16);
    for (i, &x) in c.iter().enumerate() {
        let chiffre_avant = i > 0 && c[i - 1].is_ascii_digit();
        let chiffre_apres = c.get(i + 1).is_some_and(|y| y.is_ascii_digit());
        match x {
            '$' | '{' | '}' | '[' | ']' | '&' => r.push(' '),
            ',' if chiffre_avant && c.get(i + 1..i + 4).is_some_and(|g| g.iter().all(|y| y.is_ascii_digit())) && c.get(i + 4).is_none_or(|y| !y.is_ascii_digit()) => r.push(','),
            '.' if chiffre_avant && chiffre_apres => r.push('.'),
            '(' | ')' | ',' | '=' | '+' | '-' | '*' | '^' | '<' | '>' | ':' | ';' | '|' | '_' => {
                r.push(' ');
                r.push(x);
                r.push(' ');
            }
            _ => r.push(x),
        }
    }
    r.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Toujours la meilleure piste du comité pour une question de maths que personne n'a prise (Tony, 03/12 : 0 silence en
/// maths, la meilleure réponse même fausse). Les nombres sous-entendus sont ajoutés ; un seul nombre suffit.
pub fn repondre_toujours(demande: &str) -> Option<String> {
    let lu = lire_latex(demande);
    if operation_nue(&lu) || un_seul_nombre_sans_operation(&lu) { return None; }
    piste_du_comite(&lu)
}

/// La meilleure piste du comité, sans seuil de sûreté (déjà relue du LaTeX).
fn piste_du_comite(demande: &str) -> Option<String> {
    if un_seul_nombre_sans_operation(demande) { return None; }
    if let Some(r) = par_la_bibliotheque(demande) { return Some(r.texte()); }
    let anglais = crate::outils::anglais(demande);
    let (q, pistes) = pistes_du_comite(demande, 20)?;
    piste_de(&q, pistes, anglais)
}

/// La première piste qui sert tous les nombres, sinon la première finie, sinon la première.
fn piste_de(q: &str, pistes: Vec<Proposition>, anglais: bool) -> Option<String> {
    let p = pistes.iter().find(|p| p.tous && p.valeur.is_finite() && p.valeur >= 0.0).or_else(|| pistes.iter().find(|p| p.valeur.is_finite())).or_else(|| pistes.first())?;
    let etapes = etapes_du_calcul(q, &p.calcul).unwrap_or_default();
    Some(Resolution { valeur: p.valeur, etapes, masse: p.masse, anglais }.texte())
}

/// L'énoncé tel que le comité le lit : traduit en anglais s'il est en français, heures en minutes,
/// nombres sous-entendus écrits, nombres décollés. Sert aussi à écrire des exemples d'apprentissage
/// lus exactement comme l'appli les lira.
pub fn enonce_lu(demande: &str) -> String {
    let texte = heures_en_minutes(demande);
    let q = if crate::outils::anglais(demande) { texte } else { traduire_enonce(&texte).unwrap_or(texte) };
    decoller_nombres(nombres_sous_entendus(&q))
}

/// L'énoncé tel que le comité le lit (anglais, nombres décollés) et toutes ses pistes, départagées,
/// la première étant la plus sûre. `None` sans comité ou sans nombre lisible.
pub fn pistes_du_comite(demande: &str, largeur: usize) -> Option<(String, Vec<Proposition>)> {
    if comite().is_empty() { return None; }
    let q = enonce_lu(demande);
    if nombres(&q).is_empty() { return None; }
    let pistes = departager(&q, proposer(comite(), &q, largeur));
    Some((q, pistes))
}

pub fn probleme_court(demande: &str) -> bool {
    !demande.trim().contains('\n') && demande.split_whitespace().count() <= 80 && peut_etre_un_probleme(demande)
}

/// Tony, 03/12 : moins de 20 % de silences en maths. Quand le comité n'est pas sûr, il donne sa meilleure
/// piste (la plus massive des propositions qui servent tous les nombres), sans seuil de sûreté.
pub const REPONSE_DE_TETE: bool = true;

fn resoudre_tete(demande: &str) -> Option<Resolution> {
    if comite().is_empty() { return None; }
    let anglais = crate::outils::anglais(demande);
    // Les heures lues en minutes (« 9 h 40 », « 9:40 » → « 580 minutes ») : sans cela le comité ne voit aucun nombre.
    let texte = heures_en_minutes(demande);
    // Un énoncé que le traducteur ne rend pas : le comité lit quand même ses nombres (meilleure piste, jamais de silence).
    let q = decoller_nombres(if anglais { texte } else { traduire_enonce(&texte).unwrap_or(texte) });
    let pistes = departager(&q, proposer(comite(), &q, 20));
    let p = pistes.iter().find(|p| p.tous && p.valeur.is_finite() && p.valeur >= 0.0).or_else(|| pistes.first())?;
    let etapes = etapes_du_calcul(&q, &p.calcul).unwrap_or_default();
    Some(Resolution { valeur: p.valeur, etapes, masse: p.masse, anglais })
}

/// « 9 h 40 », « 9h40 », « 22 h 00 », « 9:40 » → « 580 minutes » ; le reste du texte ne change pas.
pub fn heures_en_minutes(texte: &str) -> String {
    let c: Vec<char> = texte.chars().collect();
    let chiffres = |i: usize| { let mut j = i; while j < c.len() && c[j].is_ascii_digit() { j += 1; } j };
    let blancs = |i: usize| { let mut j = i; while j < c.len() && c[j] == ' ' { j += 1; } j };
    let mut r = String::new();
    let mut i = 0;
    while i < c.len() {
        let debut_mot = i == 0 || !c[i - 1].is_alphanumeric();
        if debut_mot && c[i].is_ascii_digit() {
            let f = chiffres(i);
            if f - i <= 2 {
                let j = blancs(f);
                let (sep, k) = if j < c.len() && (c[j] == 'h' || c[j] == 'H') { (true, blancs(j + 1)) } else if f < c.len() && c[f] == ':' { (true, f + 1) } else { (false, f) };
                let g = chiffres(k);
                if sep && g - k == 2 && (g == c.len() || !c[g].is_alphanumeric()) {
                    let h: u32 = c[i..f].iter().collect::<String>().parse().unwrap_or(0);
                    let m: u32 = c[k..g].iter().collect::<String>().parse().unwrap_or(0);
                    if h <= 24 && m < 60 {
                        r.push_str(&format!("{} minutes", h * 60 + m));
                        i = g;
                        continue;
                    }
                }
            }
            r.extend(&c[i..f]);
            i = f;
            continue;
        }
        r.push(c[i]);
        i += 1;
    }
    r
}

fn resoudre_sur(demande: &str) -> Option<Resolution> {
    let anglais = crate::outils::anglais(demande);
    // Anglais : le comité vérifié à l'envers. Français : l'ancien comité d'abord (il répond mieux aux énoncés
    // traduits), puis le nouveau. Sans poids installés, rien (et pas de traduction pour rien).
    if anglais {
        let p = if comite().is_empty() || comite_retour().is_empty() { decider_ancien(demande)? } else { decider_verifie(demande)? };
        return Some(Resolution { valeur: p.valeur, etapes: etapes_du_calcul(demande, &p.calcul)?, masse: p.masse, anglais });
    }
    if ancien_comite().is_empty() && comite().is_empty() { return None; }
    let q = traduire_enonce(demande)?;
    let (p, etapes) = match decider_ancien(&q) {
        Some(p) => { let e = avec_ancien(|| etapes_du_calcul(&q, &p.calcul))?; (p, e) }
        None => { let p = decider_verifie(&q)?; let e = etapes_du_calcul(&q, &p.calcul)?; (p, e) }
    };
    Some(Resolution { valeur: p.valeur, etapes, masse: p.masse, anglais })
}

/// La demande peut-elle être un problème de maths : un nombre, et une question qui en attend un
/// (« combien », « quel », « how », « what », « find »…) ? Regardé avant le rattrapage (01/12) : le comité
/// coûte des dizaines de ms. Mesuré (examples/perf_maths_filtre.rs) : aucune réponse perdue sur GSM8K
/// test, MGSM français et SVAMP (2 569 énoncés, 1 seul écarté) ; 2 023 demandes sur 2 128 du jeu 4242 évitées.
pub fn peut_etre_un_probleme(demande: &str) -> bool {
    const NOMBRES_FR: &[&str] = &[
        "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize", "vingt", "trente", "quarante",
        "cinquante", "soixante", "cent", "cents", "mille", "million", "millions", "demi", "demie", "moitié", "double", "triple", "tiers", "quart", "quarts", "douzaine", "douzaines",
        "dizaine", "dizaines", "vingtaine", "centaine", "quinzaine",
    ];
    const QUESTIONS: &[&str] = &[
        "combien", "quel", "quelle", "quels", "quelles", "calcule", "calculer", "calculez", "trouve", "trouver", "trouvez", "détermine", "déterminer", "déterminez", "how", "what", "find",
        "calculate", "compute", "determine", "convert", "convertis", "convertir", "convertissez", "vaut",
    ];
    let bas = demande.to_lowercase();
    let un_mot = |liste: &[&str]| bas.split(|c: char| !c.is_alphanumeric()).any(|m| liste.contains(&m));
    if !un_mot(QUESTIONS) { return false; }
    if crate::outils::anglais(demande) { !nombres(demande).is_empty() } else { bas.chars().any(|c| c.is_ascii_digit()) || un_mot(NOMBRES_FR) }
}

/// La réponse de Pioupiou : les étapes, puis « Réponse : N » (« Answer: N » en anglais), ou `None`.
pub fn repondre(demande: &str) -> Option<String> {
    if operation_nue(demande) || un_seul_nombre_sans_operation(demande) { return None; }
    resoudre(demande).map(|r| r.texte())
}

/// « 9163 divisé par 23 », « 27 fois 16 », « 991 divided by 9 », « 27 × 14 » : un calcul nu, travail de la calculatrice
/// exacte, jamais du comité (jojo 18 h 18 : le comité rendait « 23 × 9163 » pour une division, en se croyant sûr).
pub fn operation_nue(demande: &str) -> bool {
    const OPS: &[&str] = &["divisé par", "divise par", "divided by", "multiplié par", "multiplied by", "fois", "times", "plus", "moins", "minus", "×", "x", "*", "/", "÷", "+", "-"];
    // Une demande courte seulement : « 1/25 000 » ou « x^2 - 5x » dans un énoncé ne sont pas des calculs nus.
    if demande.split_whitespace().count() > 15 { return false; }
    let bas = demande.to_lowercase().replace(['\u{a0}', '\u{202f}'], " ");
    let c: Vec<char> = bas.chars().collect();
    let mut i = 0;
    while i < c.len() {
        if c[i].is_ascii_digit() && (i == 0 || !c[i - 1].is_alphanumeric()) {
            // Le nombre (« 9163 », « 12,5 ») ; un espace le termine.
            let mut j = i;
            while j < c.len() && (c[j].is_ascii_digit() || ((c[j] == ',' || c[j] == '.') && c.get(j + 1).is_some_and(|x| x.is_ascii_digit()))) { j += 1; }
            let reste: String = c[j..].iter().collect();
            let reste = reste.trim_start();
            if let Some(op) = OPS.iter().find(|o| reste.starts_with(*o)) {
                if reste[op.len()..].trim_start().chars().next().is_some_and(|x| x.is_ascii_digit()) { return true; }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    false
}

/// Charge le comité dans un fil à part (les poids sont lus une seule fois, à la première question sinon).
pub fn prechauffer() { std::thread::spawn(|| { comite(); comite_retour(); ancien_comite(); if analogie_active() { memoire_analogie(); } }); }

/// Un énoncé français traduit en anglais phrase par phrase (traducteur de Pioupiou).
pub fn traduire_enonce(texte: &str) -> Option<String> {
    thread_local! { static TRADUITS: std::cell::RefCell<std::collections::HashMap<String, Option<String>>> = std::cell::RefCell::new(std::collections::HashMap::new()); }
    if let Some(r) = TRADUITS.with(|m| m.borrow().get(texte).cloned()) { return r; }
    let r = traduire_enonce_sans_memoire(texte);
    TRADUITS.with(|m| { let mut m = m.borrow_mut(); if m.len() > 256 { m.clear(); } m.insert(texte.to_string(), r.clone()); });
    r
}

fn traduire_enonce_sans_memoire(texte: &str) -> Option<String> {
    let t = crate::traducteur::traducteur(true)?;
    // 09/12 : inversions_fr mesurée (banc public maths 45 = 45, banc secret 20 → 16) : débranchée.
    let texte = &lettres_fr(&nombres_fr(texte));
    let c: Vec<char> = texte.chars().collect();
    let (mut v, mut cur) = (Vec::new(), String::new());
    for i in 0..c.len() {
        cur.push(c[i]);
        if ".?!".contains(c[i]) && (i + 1 == c.len() || (c[i + 1] == ' ' && !c.get(i + 2).is_some_and(|x| x.is_ascii_digit()))) {
            v.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() { v.push(cur.trim().to_string()); }
    let en: Vec<String> = v.iter().map(|p| signes_anglais(&t.traduire(p))).collect();
    // Un nombre en chiffres perdu ou changé par la traduction : l'énoncé n'est plus le même, on se tait.
    if v.iter().zip(&en).any(|(a, b)| chiffres_de(a) != chiffres_de(b)) { return None; }
    Some(en.join(" "))
}

/// 09/12 (Tony : « corriger la traduction ») : le traducteur ne connaît pas les questions retournées
/// (« Combien paie-t-on » → « How many paie-t-on ») ni les unités au carré (« cm² » → « fifth-graders »).
/// On remet le sujet devant : « paie-t-on » → « on paie », « y a-t-il » → « il y a », « cm² » → « centimètres carrés ».
#[allow(dead_code)]
fn inversions_fr(t: &str) -> String {
    // « y a-t-il » et « reste-t-il » se traduisent déjà bien (« are there », « is there left ») : on les garde.
    let gardes = [("y a-t-il", "\u{1}"), ("Y a-t-il", "\u{2}"), ("reste-t-il", "\u{3}")];
    let mut t = gardes.iter().fold(t.to_string(), |t, (a, b)| t.replace(a, b)).replace("km²", " kilomètres carrés").replace("cm²", " centimètres carrés").replace("m²", " mètres carrés").replace("  ", " ");
    for pr in ["t-on", "t-il", "t-elle", "t-ils", "t-elles", "on", "il", "elle", "ils", "elles"] {
        let motif = format!("-{pr}");
        let mut i = 0;
        while let Some(k) = t[i..].find(&motif).map(|k| k + i) {
            let fin = k + motif.len();
            // Le pronom doit finir le mot (« -il » mais pas « -ils » pris pour « -il »).
            if t[fin..].chars().next().is_some_and(|c| c.is_alphabetic() || c == '-') { i = fin; continue; }
            let debut = t[..k].rfind(|c: char| !(c.is_alphabetic())).map_or(0, |x| x + t[x..].chars().next().map_or(1, |c| c.len_utf8()));
            if debut == k { i = fin; continue; }
            let verbe = t[debut..k].to_string();
            let pronom = pr.trim_start_matches("t-");
            t.replace_range(debut..fin, &format!("{pronom} {verbe}"));
            i = debut + pronom.len() + 1 + verbe.len();
        }
    }
    gardes.iter().fold(t, |t, (a, b)| t.replace(b, a))
}

/// Les nombres en chiffres d'une phrase, triés.
fn chiffres_de(t: &str) -> Vec<String> {
    let mut v: Vec<String> = t.split(|c: char| !(c.is_ascii_digit() || c == '.')).map(|w| w.trim_matches('.').to_string()).filter(|w| !w.is_empty()).collect();
    v.sort();
    v
}

/// Les signes remis à l'anglaise après la traduction : « $ 15 » → « $15 », « 25 % » → « 25% », « 80 km / H » → « 80 km/h ».
fn signes_anglais(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut r = String::new();
    for i in 0..c.len() {
        let chiffre = |k: usize| c.get(k).is_some_and(|x| x.is_ascii_digit());
        if c[i] == ' ' && ((i > 0 && c[i - 1] == '$' && chiffre(i + 1)) || (i > 0 && chiffre(i - 1) && c.get(i + 1) == Some(&'%'))) { continue; }
        r.push(c[i]);
    }
    // « 1 / 4 » → « 1/4 ».
    let c: Vec<char> = r.chars().collect();
    let barre = |k: usize| c.get(k) == Some(&'/') && k >= 2 && c[k - 1] == ' ' && c[k - 2].is_ascii_digit() && c.get(k + 1) == Some(&' ') && c.get(k + 2).is_some_and(|x| x.is_ascii_digit());
    let r: String = (0..c.len()).filter(|&i| !(c[i] == ' ' && (barre(i + 1) || (i > 0 && barre(i - 1))))).map(|i| c[i]).collect();
    r.replace("km / H", "km/h").replace("km / h", "km/h")
}

/// Un nombre français en lettres, d'un seul mot (« vingt-cinq » → 25), jusqu'à 99.
fn nombre_en_lettres(m: &str) -> Option<u32> {
    let m = m.to_lowercase();
    let unite = |x: &str| ["zéro", "un", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze", "treize", "quatorze", "quinze", "seize"].iter().position(|y| *y == x).map(|n| n as u32);
    let dizaine = |x: &str| [("vingt", 20), ("trente", 30), ("quarante", 40), ("cinquante", 50), ("soixante", 60)].iter().find(|y| y.0 == x).map(|y| y.1);
    if let Some(n) = dizaine(&m) { return Some(n); }
    if m == "quatre-vingts" || m == "quatre-vingt" { return Some(80); }
    let fin = |r: &str| -> Option<u32> { unite(r).or(match r { "une" => Some(1), "dix-sept" => Some(17), "dix-huit" => Some(18), "dix-neuf" => Some(19), _ => None }).filter(|n| *n > 0) };
    if let Some(r) = m.strip_prefix("quatre-vingt-") { return fin(r).map(|n| 80 + n); }
    if let Some(r) = m.strip_prefix("dix-") { return ["sept", "huit", "neuf"].contains(&r).then(|| 10 + unite(r).unwrap_or(0)); }
    let (d, r) = m.split_once('-')?;
    let d = dizaine(d)?;
    let n = fin(r.strip_prefix("et-").unwrap_or(r))?;
    ((d == 60 && n <= 19) || n <= 9).then_some(d + n)
}

/// Les nombres en lettres composés et les fractions, mis en chiffres : « vingt-cinq » → « 25 »,
/// « les deux tiers des » → « 2/3 des », « un quart de » → « 1/4 de ».
fn lettres_fr(t: &str) -> String {
    let mut t = t.to_string();
    for (a, b) in [("es deux tiers d", "es 2/3 d"), ("es trois quarts d", "es 3/4 d"), ("n tiers d", "n 1/3 d"), ("e tiers d", "e 1/3 d"), ("n quart d", "n 1/4 d"), ("e quart d", "e 1/4 d")] {
        // L'article devant (« les », « un », « le ») part avec la fraction.
        let mut i = 0;
        while let Some(k) = t[i..].to_lowercase().find(a).map(|k| k + i).filter(|k| t.is_char_boundary(*k) && t.is_char_boundary(*k + a.len())) {
            let debut = t[..k].rfind(' ').map_or(0, |x| x + 1);
            let article = t[debut..k + a.find(' ').unwrap_or(0)].to_lowercase();
            if ["les", "un", "le"].contains(&article.as_str()) {
                let f = b.split(' ').nth(1).unwrap_or("");
                t.replace_range(debut..k + a.len() - 1, &format!("{f} "));
                i = debut + f.len();
            } else { i = k + a.len(); }
        }
    }
    t.split(' ').map(|w| {
        let nu = w.trim_matches(|c: char| !c.is_alphanumeric());
        if nu.contains('-') && let Some(n) = nombre_en_lettres(nu) { w.replace(nu, &n.to_string()) } else { w.to_string() }
    }).collect::<Vec<_>>().join(" ")
}

/// Les nombres écrits à la française, mis à l'anglaise avant la traduction (le traducteur les abîmait) :
/// « 80 000 » → « 80000 », « 1,50 » → « 1.50 », « 20 $ » ou « 74 € » → « $20 », « $74 », « 20 % » → « 20% ».
pub fn nombres_fr(texte: &str) -> String {
    let t = texte.replace(['\u{a0}', '\u{202f}'], " ");
    let chiffres = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_digit());
    let mots: Vec<&str> = t.split(' ').collect();
    let mut r: Vec<String> = Vec::new();
    let mut i = 0;
    while i < mots.len() {
        let mut w = mots[i].to_string();
        // Milliers : « 80 000 », « 1 250 000 » (le groupe suivant a trois chiffres, suivi ou non d'une ponctuation).
        if chiffres(&w) && w.len() <= 3 {
            while i + 1 < mots.len() {
                let s = mots[i + 1];
                let corps = s.trim_end_matches(|c: char| !c.is_ascii_digit());
                if corps.len() == 3 && chiffres(corps) { w.push_str(s); i += 1; } else { break; }
            }
        }
        // Virgule décimale : un chiffre, une virgule, un chiffre.
        let cs: Vec<char> = w.chars().collect();
        let w: String = cs.iter().enumerate().map(|(k, &c)| if c == ',' && k > 0 && cs[k - 1].is_ascii_digit() && cs.get(k + 1).is_some_and(|x| x.is_ascii_digit()) { '.' } else { c }).collect();
        // « 20 $ », « 74 € », « 20 % » : le signe collé au nombre.
        let nombre = w.chars().next().is_some_and(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || c == '.');
        if nombre && i + 1 < mots.len() {
            let s = mots[i + 1];
            if let Some(reste) = s.strip_prefix('$').or_else(|| s.strip_prefix('€')) { r.push(format!("${w}{reste}")); i += 2; continue; }
            if let Some(reste) = s.strip_prefix('%') { r.push(format!("{w}%{reste}")); i += 2; continue; }
        }
        r.push(w);
        i += 1;
    }
    r.join(" ")
}

#[cfg(test)]
mod tests_nombres_fr {
    #[test]
    fn enonce_pour_le_dernier_filet() {
        let long = "Tom buys 3 boxes of 12 eggs each week for his bakery and uses 5 eggs every day except Sunday, when the bakery stays closed for the whole day. How many eggs are left at the end of the week?";
        for d in ["Compute $\\frac{1}{2}+1$.", "Find the least possible sum of three distinct positive integers.", long] { assert!(super::enonce_de_maths(d, true), "{d}"); }
        assert!(!super::enonce_de_maths(long, false));
        for d in ["What is the capital of France?", "Who won the World Cup in 2014?", "I paid $5 for 2 coffees, is that a lot?"] { assert!(!super::enonce_de_maths(d, true), "{d}"); }
        assert_eq!(super::relire_au_dernier("A square: [asy]\ndraw((0,0)--(1,1));\n[/asy] Solve \\[2x = 3y\\], x2 and A12b, a six-sided die."), "A square:  Solve \\[2 x = 3 y\\], x2 and A12b, a six sided die.");
    }
    #[test]
    fn latex_relu_en_texte() {
        assert_eq!(super::latex_en_texte("Compute $99^2+99+1$ in your head."), "Compute 99 ^ 2 + 99 + 1 in your head.");
        assert_eq!(super::latex_en_texte("Write $\\frac{3}{20}$ as a decimal."), "Write 3/20 as a decimal.");
        assert_eq!(super::latex_en_texte("the value is $912,\\!673$."), "the value is 912,673 .");
        assert_eq!(super::latex_en_texte("If $\\frac{\\sqrt{2x}}{\\sqrt{3x-1}}=\\frac32$"), "If ( sqrt 2x ) / ( sqrt 3x - 1 ) = 3/2");
        assert_eq!(super::latex_en_texte("$\\left( -\\frac{1}{2} \\right)$ and $5^\\circ$"), "( - 1/2 ) and 5 degrees");
        assert!(super::a_du_latex("Find $x$.") && super::a_du_latex("\\sqrt{2}"));
        assert!(!super::a_du_latex("It costs $5 and $ 3.") && !super::a_du_latex("He paid $.50 for 2 apples."));
    }

    #[test]
    fn question_de_maths_par_son_vocabulaire() {
        for d in ["Combien de diagonales a un hexagone ?", "What is the sum of the interior angles of a pentagon?", "Convert 90 km/h into metres per second."] { assert!(super::question_de_maths(d), "{d}"); }
        for d in ["Quel est le premier ministre ?", "What is the capital of France?", "Quel est le chiffre d'affaires de 2024 ?", "Which multiple choice answer is right?"] { assert!(!super::question_de_maths(d), "{d}"); }
    }
    #[test]
    fn calcul_nu_laisse_a_la_calculatrice() {
        for d in ["Pour le cabinet, combien font 9163 divisé par 23 ? Merci !", "What is 991 divided by 9? Thanks!", "27 × 14 = ? Pour ce soir si possible.", "Combien font 21 fois 6 ?", "calcule 33 + 22 - 76"] { assert!(super::operation_nue(d), "{d}"); }
        for d in ["Tom has 3 apples and buys 5 more. How many does he have?", "Un train part à 9 h 40 et arrive à 12 h 15.", "Il a 12 ans et sa sœur 3 de plus.", "What is the median of 7, 3, 9, 1, 12, 5?"] { assert!(!super::operation_nue(d), "{d}"); }
    }
    #[test]
    fn heures_lues_en_minutes() {
        assert_eq!(super::heures_en_minutes("Un train part à 9 h 40 et arrive à 12h15."), "Un train part à 580 minutes et arrive à 735 minutes.");
        assert_eq!(super::heures_en_minutes("It leaves at 9:40."), "It leaves at 580 minutes.");
        assert_eq!(super::heures_en_minutes("Il a 12 ans et 3 h de libre, page 145:30."), "Il a 12 ans et 3 h de libre, page 145:30.");
    }
    #[test]
    fn filtre_du_rattrapage() {
        for d in ["Paul a 3 pommes et en achète deux. Combien en a-t-il ?", "Tom has 3 apples and buys two more. How many does he have?", "Il lit la moitié de ses vingt livres. Combien lui en reste-t-il ?"] { assert!(super::peut_etre_un_probleme(d), "{d}"); }
        for d in ["Put Ms Patel in my calendar for Tuesday 28 at 2 pm", "Tu sais quel temps il fera à Lille ?", "Prépare un devis pour 10 chaises"] { assert!(!super::peut_etre_un_probleme(d), "{d}"); }
    }

    #[test]
    fn lettres_et_signes() {
        assert_eq!(super::lettres_fr("Vingt-cinq élèves, dont les deux tiers des filles et un quart des garçons, le tiers du reste."), "25 élèves, dont 2/3 des filles et 1/4 des garçons, 1/3 du reste.");
        assert_eq!(super::lettres_fr("Soixante-dix-sept moins quatre-vingt-douze et vingt-et-un ; peut-être."), "77 moins 92 et 21 ; peut-être.");
        assert_eq!(super::signes_anglais("She earned $ 15 and 25 % at 80 km / H, 1 / 4 of it."), "She earned $15 and 25% at 80 km/h, 1/4 of it.");
        assert_ne!(super::chiffres_de("12 pommes"), super::chiffres_de("2 apples"));
    }
    #[test]
    fn nombres_a_la_francaise() {
        assert_eq!(super::nombres_fr("Il achète une maison 80 000 $ et paie 1,50 € de plus, soit 20 %."), "Il achète une maison $80000 et paie $1.50 de plus, soit 20%.");
        assert_eq!(super::nombres_fr("1 250 000 personnes, puis 3, 4 et 5."), "1250000 personnes, puis 3, 4 et 5.");
    }
}


#[cfg(test)]
mod tests_un_seul_nombre {
    use super::un_seul_nombre_sans_operation as u;
    #[test]
    fn stock_sans_calcul() {
        assert!(u("Il nous reste combien de écrans 27 pouces ?"));
        assert!(u("How many 4K screens do we have left?"));
        assert!(!u("Combien de secondes y a-t-il dans 3 heures ?"));
        assert!(!u("Combien font 12 fois 3 ?"));
        assert!(!u("Quelle est la racine carrée de 144 ?"));
        assert!(!u("Combien de façons de ranger 5 livres ?"));
        assert!(!u("Tom a 3 pommes et 5 poires."));
    }

    #[test]
    fn aucune_entree_ne_calcule_le_stock() {
        let q = "Il nous reste combien de écrans 27 pouces ?";
        for r in [super::repondre(q), super::repondre_tete(q), super::repondre_tete_strict(q), super::repondre_toujours(q), super::repondre_au_dernier(q)] { assert_eq!(r, None); }
    }
    /// 10/12 : le faisceau ne change pas jusqu'à 16 nombres, puis se resserre, puis s'arrête.
    #[test]
    fn faisceau_borne() {
        for n in 0..=16 { for sure in [true, false] { assert_eq!(super::largeur_bornee(n, 20, sure), Some(20)); } }
        assert_eq!(super::largeur_bornee(17, 20, true), None, "pas de décision sûre au-delà");
        assert_eq!((super::largeur_bornee(40, 20, false), super::largeur_bornee(96, 20, false), super::largeur_bornee(97, 20, false)), (Some(7), Some(2), None));
    }
    /// 10/12 : des quantités dites sans nombre lisible.
    #[test]
    fn quantites_dites_sans_chiffre() {
        assert_eq!(super::quantites_dites("How many faces does a cube have?"), "How many faces does 1 cube have?");
        assert_eq!(super::quantites_dites("What is the 12th term?"), "What is the 12 term?");
    }
}
