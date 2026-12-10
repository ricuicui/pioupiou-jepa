// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Démarrage rapide de l'assistant : l'extracteur et le résumeur, appris une fois, sont
//! « figés » dans un fichier de poids chiffré (`poids/appris.bin`, coffre AES-256-GCM)
//! au lieu d'être réappris à chaque lancement de Ricuicui (≈ 0,6 s sur un cœur).
//!
//! Le fichier garde l'empreinte de ce qui a servi à apprendre (exemples de l'extracteur,
//! pages d'essai, encodeur du JEPA, version du code d'apprentissage). Au démarrage, si
//! l'empreinte ne correspond plus (jeu ou JEPA réentraînés), la pièce est réapprise comme
//! avant : les réponses restent toujours celles d'un apprentissage neuf.
//!
//! Les étapes indépendantes du démarrage tournent en même temps (un fil chacune).
//!
//! La bibliothèque de courriers, réponses et prompts y est figée aussi (ses classeurs, avec
//! le sens appris quand l'encodeur pré-entraîné est là) ; elle vérifie elle-même son empreinte.
//!
//! Format (avant chiffrement) : `PFIG2`, nombre de sections (4 octets), puis pour chaque
//! section (extracteur, résumeur, bibliothèque) : empreinte (8 octets) + longueur (4 octets)
//! + poids. L'ancien `PFIG1` (extracteur et résumeur seuls) se lit toujours.

use std::hash::{Hash, Hasher};

use crate::assistant::Assistant;
use crate::bibliotheque::Bibliotheque;
use crate::coffre;
use crate::extracteur::{self, Extracteur, Lecteur, ecrire_u32};
use crate::jeu::{Options, generer};
use crate::modele::{Encodeur, Modele, Vote};
use crate::pages::{Page, generer_pages};
use crate::redacteur::Redacteur;
use crate::resumeur::Resumeur;

/// À changer quand le code d'apprentissage de l'extracteur ou du résumeur change (traits,
/// époques, mots…) : les poids figés d'avant sont alors ignorés et réappris.
const VERSION: u64 = 1;
const EPOQUES_EXTRACTEUR: usize = 10;
const EPOQUES_RESUMEUR: usize = 4;
const ENTETE: &[u8] = b"PFIG2";
const ENTETE_1: &[u8] = b"PFIG1";

type Exemples = Vec<(String, Vec<(String, usize, usize)>)>;

/// FNV-1a 64 bits : une empreinte qui ne change pas d'une version de Rust à l'autre.
struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for Fnv {
    fn write(&mut self, octets: &[u8]) {
        for b in octets {
            self.0 = (self.0 ^ *b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

fn empreinte_extracteur(ex: &Exemples) -> u64 {
    let mut h = Fnv::new();
    (VERSION, EPOQUES_EXTRACTEUR, ex).hash(&mut h);
    h.finish()
}

/// Les pages d'essai du résumeur (toujours les mêmes : graine 7).
fn pages_resumeur() -> Vec<Page> {
    generer_pages(2000, false, 7)
}

/// Empreinte des pages d'essai et de l'encodeur (le sens de quelques phrases témoins, au
/// bit près : un JEPA réentraîné les encode autrement).
fn empreinte_resumeur(enc: &Encodeur, pages: &[Page]) -> u64 {
    let mut h = Fnv::new();
    (VERSION, EPOQUES_RESUMEUR).hash(&mut h);
    for p in pages {
        p.titre.hash(&mut h);
        for l in &p.lignes {
            (&l.texte, format!("{:?}", l.sorte)).hash(&mut h);
        }
    }
    for t in ["Relance M. Martin pour la facture F-118.", "Our shop opens at 9 am, every day.", "Écris un e-mail à Zoé."] {
        for x in enc.encoder(t) {
            x.to_bits().hash(&mut h);
        }
    }
    h.finish()
}

/// Les sections d'un fichier figé : (empreinte, poids en clair) de l'extracteur, du résumeur
/// et, s'il y est, de la bibliothèque.
fn lire(octets: &[u8]) -> Result<Vec<(u64, Vec<u8>)>, String> {
    let clair = coffre::dechiffrer(octets)?;
    let mut l = Lecteur { o: &clair, pos: 0 };
    let n = match l.prendre(ENTETE.len())? {
        e if e == ENTETE => l.u32()?,
        e if e == ENTETE_1 => 2,
        _ => return Err("fichier de poids figés inconnu".into()),
    };
    if !(2..=16).contains(&n) {
        return Err("fichier de poids figés : nombre de sections invalide".into());
    }
    let mut v = Vec::new();
    for _ in 0..n {
        let e = u64::from_le_bytes(l.prendre(8)?.try_into().unwrap());
        let t = l.u32()?;
        v.push((e, l.prendre(t)?.to_vec()));
    }
    if l.pos != clair.len() {
        return Err("fichier de poids figés : octets en trop".into());
    }
    Ok(v)
}

/// La bibliothèque lue et préparée, avec l'encodeur de sens s'il est lisible, sans classeurs.
fn bibliotheque_preparee(sens: Option<&[u8]>) -> Result<Bibliotheque, String> {
    let mut b = Bibliotheque::nouvelle_sans_apprendre()?;
    // Un encodeur de sens illisible (autre clé, fichier abîmé) : la bibliothèque marche sans,
    // plutôt que de priver l'appli de tout l'assistant. Le même exemplaire que l'aiguilleur
    // (installé une fois pour tout le programme : pas 68 Mo de plus en mémoire).
    if let Some(Ok(e)) = sens.map(crate::modele::installer_sens) {
        b.ajouter_sens_sans_apprendre(e);
    }
    Ok(b)
}

fn section(o: &mut Vec<u8>, empreinte: u64, poids: &[u8]) {
    o.extend_from_slice(&empreinte.to_le_bytes());
    ecrire_u32(o, poids.len());
    o.extend_from_slice(poids);
}

/// Apprend l'extracteur, le résumeur et la bibliothèque (en même temps) et rend le fichier
/// figé, chiffré. La bibliothèque est figée avec le sens appris si l'encodeur pré-entraîné
/// du dépôt est là (c'est ainsi que Ricuicui la prépare).
pub fn figer(jepa: &[u8]) -> Result<Vec<u8>, String> {
    figer_avec_sens(jepa, sens_du_depot().as_deref())
}

/// Comme `figer`, avec l'encodeur de sens donné (ou aucun).
pub fn figer_avec_sens(jepa: &[u8], sens: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let m = Modele::depuis_octets(jepa)?;
    let bib = std::thread::scope(|s| s.spawn(|| -> Result<Vec<u8>, String> {
        let mut b = bibliotheque_preparee(sens)?;
        b.apprendre();
        Ok(b.classeurs_en_octets())
    }).join().expect("bibliothèque"))?;
    let (ext, res) = std::thread::scope(|s| {
        let ext = s.spawn(|| {
            let ex = extracteur::exemples(&generer(&Options::default()).extracteur[0]);
            (empreinte_extracteur(&ex), Extracteur::apprendre(&ex, EPOQUES_EXTRACTEUR).vers_octets())
        });
        let pages = pages_resumeur();
        let res = (empreinte_resumeur(&m.cible, &pages), Resumeur::apprendre(&m.cible, &pages, EPOQUES_RESUMEUR).vers_octets());
        (ext.join().expect("extracteur"), res)
    });
    let mut o = ENTETE.to_vec();
    ecrire_u32(&mut o, 3);
    section(&mut o, ext.0, &ext.1);
    section(&mut o, res.0, &res.1);
    // La bibliothèque porte sa propre empreinte dans ses octets.
    section(&mut o, 0, &bib);
    coffre::chiffrer(&o)
}

/// L'assistant, avec l'extracteur et le résumeur repris de `figes` (`poids/appris.bin`)
/// quand leur empreinte correspond, sinon réappris. Mêmes réponses qu'`Assistant::depuis_poids`
/// d'origine. Un fichier figé absent, illisible ou altéré fait simplement tout réapprendre.
pub fn assistant(aiguilleur: &[u8], jepa: &[u8], figes: Option<&[u8]>) -> Result<Assistant, String> {
    assistant_avec_sens(aiguilleur, jepa, figes, None)
}

/// L'encodeur de sens pré-entraîné (`poids-preentraines/leger/encodeur.bin`, 34 Mo chiffrés),
/// lu sur le disque du dépôt : pour les outils de développement (bancs, perf, essayer). `None`

/// L'extracteur, le résumeur et les classeurs figés (`cargo run --release --bin figer`), chiffrés.
/// Une seule copie dans le programme : l'assistant et Ricuicui (src/commandes.rs) s'en servent.
pub const APPRIS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/integres/poids/appris.bin"));

/// s'il manque. Ricuicui l'embarque (`src/commandes.rs`, décision de l'utilisateur du 23/11).
pub fn sens_du_depot() -> Option<Vec<u8>> {
    std::fs::read(crate::dossier_poids().join("poids-preentraines/leger/encodeur.bin")).ok()
}

/// Comme `assistant`, avec en plus l'encodeur de sens pré-entraîné pour la bibliothèque
/// (`sens` : ses octets chiffrés). Coût mesuré le 23/11 : ≈ +0,9 s de calcul (dans le fil
/// de la bibliothèque, en même temps que le reste) et ≈ +67 Mo de mémoire. Sans `sens` (ou
/// s'il est illisible), la bibliothèque marche comme avant.
pub fn assistant_avec_sens(aiguilleur: &[u8], jepa: &[u8], figes: Option<&[u8]>, sens: Option<&[u8]>) -> Result<Assistant, String> {
    let sections = figes.and_then(|f| lire(f).ok()).unwrap_or_default();
    let (ext_fige, res_fige, bib_fige) = (sections.first(), sections.get(1), sections.get(2).map(|(_, o)| o.as_slice()));
    // L'encodeur de sens d'abord : un aiguilleur hybride (PAIG4) en a besoin pour se charger.
    if let Some(o) = sens {
        let _ = crate::modele::installer_sens(o);
    }
    let assistant = std::thread::scope(|s| -> Result<Assistant, String> {
        let aiguilleur = s.spawn(|| Vote::depuis_octets(aiguilleur));
        // Le jeu d'entraînement (graine 2026) : la banque du rédacteur et les exemples de
        // l'extracteur, qui vérifient l'empreinte.
        let ext_red = s.spawn(move || -> Result<(Extracteur, Redacteur), String> {
            let jeu = generer(&Options::default());
            let ex = extracteur::exemples(&jeu.extracteur[0]);
            let x = match ext_fige {
                Some((e, o)) if *e == empreinte_extracteur(&ex) => Extracteur::depuis_octets(o)?,
                _ => Extracteur::apprendre(&ex, EPOQUES_EXTRACTEUR),
            };
            Ok((x, Redacteur::depuis(&jeu.redacteur[0])))
        });
        let pages = s.spawn(pages_resumeur);
        let jepa = Modele::depuis_octets(jepa)?;
        let (resumeur, bibliotheque) = std::thread::scope(|s2| -> Result<_, String> {
            let bibliotheque = s2.spawn(|| -> Result<Bibliotheque, String> {
                // Les classeurs figés s'ils correspondent (mêmes modèles, même encodeur de sens),
                // sinon appris comme avant.
                let mut b = bibliotheque_preparee(sens)?;
                if !bib_fige.is_some_and(|o| b.reprendre_classeurs(o)) {
                    b.apprendre();
                }
                Ok(b)
            });
            let pages = pages.join().expect("pages d'essai");
            let resumeur = match res_fige {
                Some((e, o)) if *e == empreinte_resumeur(&jepa.cible, &pages) => Resumeur::depuis_octets(o)?,
                _ => Resumeur::apprendre(&jepa.cible, &pages, EPOQUES_RESUMEUR),
            };
            Ok((resumeur, bibliotheque.join().expect("bibliothèque")?))
        })?;
        let (extracteur, redacteur) = ext_red.join().expect("extracteur")?;
        let aiguilleur = aiguilleur.join().expect("aiguilleur")?;
        Ok(Assistant { aiguilleur, jepa, extracteur, redacteur, resumeur, bibliotheque })
    })?;
    Ok(assistant)
}

/// Appelée par Ricuicui quand Pioupiou est l'IA choisie (01/12) ; sinon chargés à la première demande.
/// Charge en fond les traducteurs statistiques (une fois par
/// programme) pour qu'aucune demande de traduction n'attende leur chargement : avant,
/// la première traduction prenait ≈ 380 ms. Une demande qui arrive pendant le chargement
/// attend simplement sa fin. Rien ne bloque : deux fils détachés.
pub fn precharger_traducteurs() {
    static LANCE: std::sync::Once = std::sync::Once::new();
    LANCE.call_once(|| {
        for vers_anglais in [true, false] {
            std::thread::spawn(move || {
                let _ = crate::traducteur::traducteur(vers_anglais);
            });
        }
        // L'encodeur du traducteur. La rédaction et la bibliothèque de code ne répondent plus depuis le 29/11 :
        // elles ne sont plus chargées d'avance (plusieurs centaines de Mo).
        std::thread::spawn(crate::traducteur::precharger_encodeur);
        // 10/12 (Tony : « la vitesse du JEPA principal ») : les poids lus à la toute première demande (commandes, graines,
        // sécurité, orthographe, listes de mots des langues), préparés l'un après l'autre dans un seul fil.
        std::thread::spawn(|| {
            let _ = crate::jepa_action::installe();
            let _ = crate::jepa_securite::conseils::repondre("mot de passe");
            for en in [false, true] {
                let _ = crate::assistant::orthographe::table(en);
            }
            for l in ["es", "de", "it"] {
                let _ = crate::traducteur::vocabulaire_langue(l);
            }
        });
        // Le JEPA maths (≈ 0,78 Go) chargé d'avance s'il est branché : la première question de maths
        // passe de 1,5 s à 0,16 s, contre ≈ 0,78 Go de mémoire dès le démarrage (02/12, « accélère Pioupiou »).
        if crate::assistant::etoile::est_branche(crate::assistant::etoile::Destination::Maths) {
            crate::assistant::jepa_maths::prechauffer();
        }
    });
}

/// La bibliothèque figée correspond-elle (avec cet encodeur de sens, ou sans) ?
pub fn bibliotheque_a_jour(figes: &[u8], sens: Option<&[u8]>) -> Result<bool, String> {
    let v = lire(figes)?;
    let Some((_, o)) = v.get(2) else { return Ok(false) };
    Ok(bibliotheque_preparee(sens)?.reprendre_classeurs(o))
}

/// Les pièces que `figes` permet de reprendre telles quelles (extracteur, résumeur), pour
/// les mesures et pour savoir s'il faut refiger.
pub fn a_jour(jepa: &[u8], figes: &[u8]) -> Result<(bool, bool), String> {
    let v = lire(figes)?;
    let (e, r) = (v[0].0, v[1].0);
    let m = Modele::depuis_octets(jepa)?;
    let ex = extracteur::exemples(&generer(&Options::default()).extracteur[0]);
    Ok((e == empreinte_extracteur(&ex), r == empreinte_resumeur(&m.cible, &pages_resumeur())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichier_fige_altere_refuse_et_sections_relues() {
        let mut o = ENTETE.to_vec();
        ecrire_u32(&mut o, 3);
        section(&mut o, 42, b"abc");
        section(&mut o, 7, b"");
        section(&mut o, 0, b"PBIB");
        let c = coffre::chiffrer(&o).unwrap();
        let v = lire(&c).unwrap();
        assert_eq!(v, [(42, b"abc".to_vec()), (7, Vec::new()), (0, b"PBIB".to_vec())]);
        // L'ancien format (extracteur et résumeur seuls) se lit toujours.
        let mut ancien = ENTETE_1.to_vec();
        section(&mut ancien, 42, b"abc");
        section(&mut ancien, 7, b"");
        assert_eq!(lire(&coffre::chiffrer(&ancien).unwrap()).unwrap().len(), 2);
        let mut altere = c.clone();
        let i = altere.len() - 1;
        altere[i] ^= 1;
        assert!(lire(&altere).is_err());
        assert!(lire(&coffre::chiffrer(b"PFIG1\x01").unwrap()).is_err());
    }

    /// L'assistant repris des poids figés répond exactement comme celui qui réapprend.
    #[test]
    fn poids_figes_memes_reponses_que_reapprendre() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids");
        let (Ok(a), Ok(j)) = (std::fs::read(d.join("aiguilleur.bin")), std::fs::read(d.join("jepa.bin"))) else {
            eprintln!("poids absents : test sauté (cargo run --release --bin entrainer)");
            return;
        };
        let f = figer(&j).unwrap();
        assert_eq!(a_jour(&j, &f).unwrap(), (true, true));
        // La bibliothèque figée (avec le sens du dépôt s'il est là) = la bibliothèque apprise.
        let sens = sens_du_depot();
        assert!(bibliotheque_a_jour(&f, sens.as_deref()).unwrap());
        let reprise = assistant_avec_sens(&a, &j, Some(&f), sens.as_deref()).unwrap();
        let apprise = assistant_avec_sens(&a, &j, None, sens.as_deref()).unwrap();
        assert_eq!(reprise.bibliotheque.classeurs_en_octets(), apprise.bibliotheque.classeurs_en_octets());
        drop((reprise, apprise));
        let fige = assistant(&a, &j, Some(&f)).unwrap();
        let neuf = assistant(&a, &j, None).unwrap();
        assert_eq!(fige.extracteur.vers_octets(), neuf.extracteur.vers_octets());
        assert_eq!(fige.resumeur.vers_octets(), neuf.resumeur.vers_octets());
        for p in generer_pages(50, true, 3) {
            let phrases: Vec<String> = p.lignes.iter().map(|l| l.texte.clone()).collect();
            assert_eq!(fige.resumeur.resumer(&fige.jepa.cible, &phrases, &p.titre, 5), neuf.resumeur.resumer(&neuf.jepa.cible, &phrases, &p.titre, 5));
        }
        // Un fichier altéré ou d'une autre version : tout est réappris, sans erreur.
        let mut altere = f.clone();
        altere[10] ^= 1;
        assert_eq!(assistant(&a, &j, Some(&altere)).unwrap().extracteur.vers_octets(), neuf.extracteur.vers_octets());
    }

    /// Un aiguilleur hybride (PAIG4, sens de l'encodeur pré-entraîné) se charge dans l'assistant
    /// quand on lui passe l'encodeur de sens, comme Ricuicui le fait.
    #[test]
    fn assistant_charge_un_aiguilleur_paig4() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids");
        let (Ok(j), Some(sens)) = (std::fs::read(d.join("jepa.bin")), sens_du_depot()) else {
            eprintln!("poids absents : test sauté");
            return;
        };
        let e = crate::modele::installer_sens(&sens).unwrap();
        let ex: Vec<(String, String)> = [("Quelle heure est-il ?", "heure"), ("Donne-moi l'heure", "heure"), ("Mets le mode sombre", "apparence.sombre"), ("Passe en thème sombre", "apparence.sombre")]
            .iter()
            .map(|(d, a)| (d.to_string(), a.to_string()))
            .collect();
        let v = Vote::apprendre_sens(&crate::modele::Modele::new(1).encodeur, &ex, 10, 2, 5, crate::modele::Reglage { large_bits: 10, ..crate::modele::Reglage::recommande() }, e);
        let paig4 = coffre::chiffrer(&v.en_octets()).unwrap();
        let a = assistant_avec_sens(&paig4, &j, std::fs::read(d.join("appris.bin")).ok().as_deref(), Some(&sens)).unwrap();
        assert_eq!(a.aiguilleur.choisir("Quelle heure est-il ?").0, "heure");
    }
}
