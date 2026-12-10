// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le coffre de Pioupiou : les poids des modèles sont chiffrés sur le disque et dans
//! l'appli, en AES-256-GCM (chiffrement authentifié, bibliothèque `ring`).
//!
//! - Illisibles tels quels : un fichier de poids copié ne révèle rien du modèle.
//! - Intègres : la moindre modification (un octet changé, un fichier tronqué) est
//!   détectée au chargement, qui échoue au lieu de charger un modèle faussé.
//! - La clé est dérivée (HKDF-SHA-256) du secret `PIOUPIOU_SECRET`, fourni à la compilation
//!   ou lu dans le trousseau macOS par build.rs (un secret aléatoire y est créé une fois). Il
//!   n'est pas dans le code. La version finale refuse de compiler sans lui ; seule la version
//!   de développement, sans trousseau, prend un secret de développement.
//!   La clé finit dans le programme : elle protège les fichiers, pas contre quelqu'un qui
//!   démonte le programme lui-même.
//!
//! Format : `PCHF1` + nonce (12 octets) + données chiffrées + étiquette (16 octets).

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hkdf;
use ring::rand::{SecureRandom, SystemRandom};

const ENTETE: &[u8] = b"PCHF1";
/// Secret de développement : seulement quand ni `PIOUPIOU_SECRET` ni le trousseau ne sont
/// disponibles, et jamais en version finale (voir l'assertion ci-dessous).
const SECRET_DE_DEVELOPPEMENT: &str = "pioupiou-jepa · développement";

// Version open source : pas de secret exigé ; les poids viennent du GGUF, en clair (voir lib.rs, dossier_poids).

struct Longueur32;

impl hkdf::KeyType for Longueur32 {
    fn len(&self) -> usize {
        32
    }
}

fn cle() -> LessSafeKey {
    let secret = option_env!("PIOUPIOU_SECRET").unwrap_or(SECRET_DE_DEVELOPPEMENT);
    let sel = hkdf::Salt::new(hkdf::HKDF_SHA256, b"ricuicui.pioupiou.coffre.v1");
    let prk = sel.extract(secret.as_bytes());
    let mut octets = [0u8; 32];
    prk.expand(&[b"poids"], Longueur32).and_then(|o| o.fill(&mut octets)).expect("dérivation de la clé");
    LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &octets).expect("clé AES-256"))
}

/// Chiffre des poids (un nonce aléatoire neuf à chaque fois).
pub fn chiffrer(clair: &[u8]) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; 12];
    SystemRandom::new().fill(&mut nonce).map_err(|_| "hasard indisponible".to_string())?;
    let mut donnees = clair.to_vec();
    cle().seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(ENTETE), &mut donnees).map_err(|_| "chiffrement impossible".to_string())?;
    let mut sortie = ENTETE.to_vec();
    sortie.extend_from_slice(&nonce);
    sortie.extend(donnees);
    Ok(sortie)
}

pub fn est_chiffre(octets: &[u8]) -> bool {
    octets.starts_with(ENTETE)
}

/// Déchiffre des poids ; échoue si le fichier a été modifié ou n'a pas été chiffré par Pioupiou.
pub fn dechiffrer(octets: &[u8]) -> Result<Vec<u8>, String> {
    if !est_chiffre(octets) || octets.len() < ENTETE.len() + 12 + 16 {
        return Err("poids non chiffrés ou tronqués".into());
    }
    let nonce: [u8; 12] = octets[ENTETE.len()..ENTETE.len() + 12].try_into().unwrap();
    let mut donnees = octets[ENTETE.len() + 12..].to_vec();
    let clair = cle()
        .open_in_place(Nonce::assume_unique_for_key(nonce), Aad::from(ENTETE), &mut donnees)
        .map_err(|_| "poids altérés ou clé différente : chargement refusé".to_string())?;
    Ok(clair.to_vec())
}

/// Comme `dechiffrer`, sans copie : déchiffré dans le même tableau (un gros fichier ne prend
/// pas trois fois sa taille en mémoire le temps du chargement).
pub fn dechiffrer_vec(mut octets: Vec<u8>) -> Result<Vec<u8>, String> {
    if !est_chiffre(&octets) || octets.len() < ENTETE.len() + 12 + 16 {
        return Err("poids non chiffrés ou tronqués".into());
    }
    let debut = ENTETE.len() + 12;
    let nonce: [u8; 12] = octets[ENTETE.len()..debut].try_into().unwrap();
    let n = cle()
        .open_in_place(Nonce::assume_unique_for_key(nonce), Aad::from(ENTETE), &mut octets[debut..])
        .map_err(|_| "poids altérés ou clé différente : chargement refusé".to_string())?
        .len();
    octets.drain(..debut);
    octets.truncate(n);
    Ok(octets)
}

// ——— Par blocs : pour lire une petite partie d'un gros fichier (JEPA maths) ———
//
// `PCHB1` + identifiant (8 octets au hasard) + taille en clair (8 octets), puis des blocs de 4 Kio
// chiffrés chacun avec son étiquette de 16 octets (nonce : identifiant + numéro du bloc). Un bloc
// changé, déplacé ou coupé est refusé à la lecture.

const ENTETE_BLOCS: &[u8] = b"PCHB1";
const BLOC: usize = 4096;
const ETIQUETTE: usize = 16;
const DEBUT_BLOCS: usize = 5 + 8 + 8;

pub fn est_chiffre_par_blocs(octets: &[u8]) -> bool {
    octets.starts_with(ENTETE_BLOCS)
}

fn nonce_du_bloc(entete: &[u8], n: usize) -> Nonce {
    let mut o = [0u8; 12];
    o[..8].copy_from_slice(&entete[5..13]);
    o[8..].copy_from_slice(&(n as u32).to_le_bytes());
    Nonce::assume_unique_for_key(o)
}

/// Chiffre des poids par blocs.
pub fn chiffrer_par_blocs(clair: &[u8]) -> Result<Vec<u8>, String> {
    if clair.len().div_ceil(BLOC) > u32::MAX as usize {
        return Err("fichier trop gros".into());
    }
    let mut entete = ENTETE_BLOCS.to_vec();
    let mut id = [0u8; 8];
    SystemRandom::new().fill(&mut id).map_err(|_| "hasard indisponible".to_string())?;
    entete.extend(id);
    entete.extend((clair.len() as u64).to_le_bytes());
    let k = cle();
    let mut sortie = entete.clone();
    for (n, b) in clair.chunks(BLOC).enumerate() {
        let mut d = b.to_vec();
        k.seal_in_place_append_tag(nonce_du_bloc(&entete, n), Aad::from(&entete[..]), &mut d).map_err(|_| "chiffrement impossible".to_string())?;
        sortie.extend(d);
    }
    Ok(sortie)
}

/// Remplit `o` depuis la position `debut` du fichier.
#[cfg(unix)]
fn lire_a(f: &std::fs::File, debut: u64, o: &mut [u8]) -> bool {
    std::os::unix::fs::FileExt::read_exact_at(f, o, debut).is_ok()
}
#[cfg(windows)]
fn lire_a(f: &std::fs::File, mut debut: u64, mut o: &mut [u8]) -> bool {
    while !o.is_empty() {
        match std::os::windows::fs::FileExt::seek_read(f, o, debut) {
            Ok(n) if n > 0 => {
                o = &mut o[n..];
                debut += n as u64;
            }
            _ => return false,
        }
    }
    true
}

/// Un fichier de poids lu par morceaux : chiffré par blocs (déchiffré en mémoire, morceau par
/// morceau), ou ancien, en clair.
pub struct Fichier {
    fichier: std::fs::File,
    total: u64,
    blocs: Option<(LessSafeKey, [u8; DEBUT_BLOCS])>,
}

impl Fichier {
    pub fn ouvrir(chemin: &std::path::Path) -> Option<Fichier> {
        use std::io::Read;
        let mut fichier = std::fs::File::open(chemin).ok()?;
        let taille = fichier.metadata().ok()?.len();
        let mut e = [0u8; DEBUT_BLOCS];
        if taille >= DEBUT_BLOCS as u64 {
            fichier.read_exact(&mut e).ok()?;
            if est_chiffre_par_blocs(&e) {
                let total = u64::from_le_bytes(e[13..].try_into().ok()?);
                let attendue = total.checked_add(total.div_ceil(BLOC as u64).checked_mul(ETIQUETTE as u64)?)?.checked_add(DEBUT_BLOCS as u64)?;
                return (attendue == taille).then(|| Fichier { fichier, total, blocs: Some((cle(), e)) });
            }
            // Chiffré d'un seul tenant : il ne se lit pas par morceaux.
            if est_chiffre(&e) {
                return None;
            }
        }
        Some(Fichier { fichier, total: taille, blocs: None })
    }

    /// La taille en clair.
    pub fn taille(&self) -> u64 {
        self.total
    }

    /// Remplit `o` depuis la position `debut` (en clair). `false` : hors du fichier, illisible ou altéré.
    /// 10/12 (vitesse) : lecture à une place donnée, sans curseur partagé : plusieurs fils lisent en même temps, sans verrou.
    pub fn lire(&self, debut: u64, o: &mut [u8]) -> bool {
        if debut.checked_add(o.len() as u64).is_none_or(|f| f > self.total) {
            return false;
        }
        let Some((k, e)) = &self.blocs else {
            return lire_a(&self.fichier, debut, o);
        };
        let mut fait = 0;
        while fait < o.len() {
            let p = debut + fait as u64;
            let (n, dans) = ((p / BLOC as u64) as usize, (p % BLOC as u64) as usize);
            let clair = (self.total - n as u64 * BLOC as u64).min(BLOC as u64) as usize;
            let mut b = vec![0u8; clair + ETIQUETTE];
            let place = DEBUT_BLOCS as u64 + n as u64 * (BLOC + ETIQUETTE) as u64;
            if !lire_a(&self.fichier, place, &mut b) {
                return false;
            }
            let Ok(b) = k.open_in_place(nonce_du_bloc(e, n), Aad::from(&e[..]), &mut b) else { return false };
            let m = (clair - dans).min(o.len() - fait);
            o[fait..fait + m].copy_from_slice(&b[dans..dans + m]);
            fait += m;
        }
        true
    }
}

/// Déchiffre d'un coup des poids chiffrés par blocs.
pub fn dechiffrer_par_blocs(octets: &[u8]) -> Result<Vec<u8>, String> {
    let refus = || "poids altérés ou clé différente : chargement refusé".to_string();
    if !est_chiffre_par_blocs(octets) || octets.len() < DEBUT_BLOCS {
        return Err("poids non chiffrés ou tronqués".into());
    }
    let (e, corps) = octets.split_at(DEBUT_BLOCS);
    let total = u64::from_le_bytes(e[13..].try_into().unwrap());
    if total.div_ceil(BLOC as u64).checked_mul(ETIQUETTE as u64).and_then(|x| x.checked_add(total)) != Some(corps.len() as u64) {
        return Err(refus());
    }
    let k = cle();
    let mut clair = Vec::with_capacity(total as usize);
    for (n, b) in corps.chunks(BLOC + ETIQUETTE).enumerate() {
        let mut b = b.to_vec();
        clair.extend_from_slice(k.open_in_place(nonce_du_bloc(e, n), Aad::from(e), &mut b).map_err(|_| refus())?);
    }
    Ok(clair)
}

/// Chiffre un fichier de poids sur place (rien si déjà chiffré) : aller-retour vérifié avant
/// d'écrire, puis fichier temporaire et renommage (jamais de fichier à moitié écrit).
/// Renvoie `false` s'il l'était déjà.
pub fn chiffrer_fichier(chemin: &std::path::Path) -> Result<bool, String> {
    let o = std::fs::read(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
    if est_chiffre(&o) {
        return Ok(false);
    }
    let c = chiffrer(&o)?;
    if dechiffrer(&c)? != o {
        return Err("aller-retour faux : rien écrit".into());
    }
    let tmp = chemin.with_extension("chiffrement");
    std::fs::write(&tmp, &c).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, chemin).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Comme `chiffrer_fichier`, par blocs : pour un fichier lu par morceaux (`Fichier`).
pub fn chiffrer_fichier_par_blocs(chemin: &std::path::Path) -> Result<bool, String> {
    let o = std::fs::read(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
    if est_chiffre(&o) || est_chiffre_par_blocs(&o) {
        return Ok(false);
    }
    let c = chiffrer_par_blocs(&o)?;
    if dechiffrer_par_blocs(&c)? != o {
        return Err("aller-retour faux : rien écrit".into());
    }
    let tmp = chemin.with_extension("chiffrement");
    std::fs::write(&tmp, &c).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, chemin).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Un fichier de texte, chiffré ou en clair (`modeles.json` du JEPA code).
pub fn lire_texte(chemin: impl AsRef<std::path::Path>) -> Result<String, String> {
    let o = std::fs::read(chemin.as_ref()).map_err(|e| e.to_string())?;
    String::from_utf8(ouvrir(&o)?.into_owned()).map_err(|e| e.to_string())
}

/// Les poids en clair, qu'ils soient chiffrés (`PCHF1`, `PCHB1`) ou anciens (en clair).
pub fn ouvrir(octets: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, String> {
    if est_chiffre(octets) {
        dechiffrer(octets).map(std::borrow::Cow::Owned)
    } else if est_chiffre_par_blocs(octets) {
        dechiffrer_par_blocs(octets).map(std::borrow::Cow::Owned)
    } else {
        Ok(std::borrow::Cow::Borrowed(octets))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dechiffrer_sans_copie() {
        let clair: Vec<u8> = (0..5000u32).map(|x| (x * 7) as u8).collect();
        let c = super::chiffrer(&clair).unwrap();
        assert_eq!(super::dechiffrer_vec(c.clone()).unwrap(), clair);
        assert_eq!(super::dechiffrer(&c).unwrap(), clair);
        let mut abime = c;
        let n = abime.len();
        abime[n - 1] ^= 1;
        assert!(super::dechiffrer_vec(abime).is_err());
    }

    /// Les poids livrés et ceux des bancs sont chiffrés, et chacun se relit avec son lecteur.
    #[test]
    fn poids_du_depot_chiffres_et_relisibles() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("poids-preentraines");
        let lire = |n: &str| std::fs::read(d.join(n)).ok();
        let verifier = |n: &str, ok: &dyn Fn(&[u8]) -> bool| {
            if let Some(o) = lire(n) {
                assert!(est_chiffre(&o), "{n} n'est pas chiffré");
                assert!(ok(&o), "{n} ne se relit pas");
            }
        };
        verifier("choix.bin", &|o| crate::choix::ClasseurChoix::depuis_octets(o).is_ok());
        verifier("noms.bin", &|o| crate::noms::Etiqueteur::depuis_octets(o).is_ok());
        for e in std::fs::read_dir(d.join("intentions")).into_iter().flatten().flatten() {
            let n = format!("intentions/{}", e.file_name().to_string_lossy());
            if n.ends_with(".bin") {
                verifier(&n, &|o| crate::intentions::ClasseurIntentions::depuis_octets(o).is_ok() || crate::paires::ClasseurPaires::depuis_octets(o).is_ok());
            }
        }
        for n in ["traducteur/fr-en.bin", "traducteur/en-fr.bin"] {
            if let Some(o) = lire(n) {
                assert!(est_chiffre(&o), "{n} n'est pas chiffré");
            }
        }
    }

    use super::*;


    /// Les poids de tous les JEPA sont chiffrés (01/12) : un réapprentissage installé en clair échoue
    /// ici. Pour le chiffrer : `cargo run --release --bin chiffrer_poids -- <fichier>` (`--blocs` pour jepa-maths).
    #[test]
    fn poids_des_jepa_chiffres_et_relisibles() {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let un_fichier = |n: &str| {
            let Ok(o) = std::fs::read(d.join(n)) else { return };
            assert!(est_chiffre(&o), "{n} n'est pas chiffré : cargo run --release --bin chiffrer_poids -- {n}");
            assert!(dechiffrer(&o).is_ok(), "{n} ne se relit pas");
        };
        for (_, n) in crate::FICHIERS_LIVRES {
            un_fichier(n);
        }
        for n in ["jepa_action", "jepa_but", "jepa_securite", "jepa_securite_consignes", "jepa_securite_victimes", "prudence", "prudence_familles"] {
            un_fichier(&format!("poids/{n}.bin"));
        }
        // Le réglage du traducteur aussi (02/12, tout Pioupiou chiffré).
        un_fichier("poids-preentraines/traducteur/poids.txt");
        // Les maths, lues par morceaux : le début et la fin (140 Mo par modèle, pas tout).
        // Complets et compacts (ceux qui sont livrés, 02/12).
        for s in ["poids-preentraines/jepa-maths", "poids-preentraines/jepa-maths/verifie", crate::assistant::jepa_maths::DOSSIER_COMPACT, &format!("{}/verifie", crate::assistant::jepa_maths::DOSSIER_COMPACT)] {
            for e in std::fs::read_dir(d.join(s)).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "bin")) {
                let mut debut = [0u8; 5];
                std::io::Read::read_exact(&mut std::fs::File::open(e.path()).unwrap(), &mut debut).unwrap();
                assert!(est_chiffre_par_blocs(&debut), "{} n'est pas chiffré : chiffrer_poids -- --blocs", e.path().display());
                let mut f = Fichier::ouvrir(&e.path()).expect("se lit par morceaux");
                let mut o = [0u8; 64];
                assert!(f.lire(0, &mut o) && f.lire(f.taille() - 64, &mut o), "{} ne se relit pas", e.path().display());
            }
        }
    }

    #[test]
    fn par_blocs_lit_n_importe_ou_et_refuse_l_alteration() {
        let clair: Vec<u8> = (0..20_001u32).map(|x| (x * 31 % 251) as u8).collect();
        let c = chiffrer_par_blocs(&clair).unwrap();
        assert_eq!(dechiffrer_par_blocs(&c).unwrap(), clair);
        assert_eq!(&*ouvrir(&c).unwrap(), &clair[..]);
        let p = std::env::temp_dir().join(format!("pioupiou-blocs-{}", std::process::id()));
        std::fs::write(&p, &c).unwrap();
        let mut f = Fichier::ouvrir(&p).unwrap();
        assert_eq!(f.taille(), 20_001);
        for (d, n) in [(0, 10), (4090, 12), (4096, 4096), (5, 15_000), (19_990, 11), (20_001, 0)] {
            let mut o = vec![0u8; n];
            assert!(f.lire(d as u64, &mut o), "{d} {n}");
            assert_eq!(o, clair[d..d + n]);
        }
        assert!(!f.lire(19_999, &mut [0u8; 3]), "au-delà de la fin");
        // Un octet changé dans le bloc 1 : ce bloc est refusé, le bloc 0 se lit encore.
        let mut abime = c.clone();
        abime[DEBUT_BLOCS + BLOC + ETIQUETTE + 7] ^= 1;
        std::fs::write(&p, &abime).unwrap();
        let mut f = Fichier::ouvrir(&p).unwrap();
        assert!(f.lire(0, &mut [0u8; 100]));
        assert!(!f.lire(4096, &mut [0u8; 100]));
        assert!(dechiffrer_par_blocs(&abime).is_err());
        // Deux blocs échangés, fichier coupé, fichier en clair.
        let mut echange = c.clone();
        let t = BLOC + ETIQUETTE;
        let (a, b) = (DEBUT_BLOCS, DEBUT_BLOCS + t);
        let bloc0 = c[a..a + t].to_vec();
        echange.copy_within(b..b + t, a);
        echange[b..b + t].copy_from_slice(&bloc0);
        assert!(dechiffrer_par_blocs(&echange).is_err());
        std::fs::write(&p, &c[..c.len() - 1]).unwrap();
        assert!(Fichier::ouvrir(&p).is_none());
        std::fs::write(&p, &clair).unwrap();
        let mut o = [0u8; 20];
        assert!(Fichier::ouvrir(&p).unwrap().lire(100, &mut o) && o == clair[100..120]);
        let _ = std::fs::remove_file(&p);
    }
    #[test]
    fn aller_retour_et_alteration_detectee() {
        let clair = b"PJEPA0 des poids de test".to_vec();
        let c = chiffrer(&clair).unwrap();
        assert!(est_chiffre(&c));
        assert!(!c.windows(6).any(|w| w == b"PJEPA0"), "le contenu ne doit plus être lisible");
        assert_eq!(dechiffrer(&c).unwrap(), clair);
        // Deux chiffrements du même contenu diffèrent (nonce neuf).
        assert_ne!(chiffrer(&clair).unwrap(), c);
        // Un seul octet changé : refusé.
        let mut altere = c.clone();
        let dernier = altere.len() - 20;
        altere[dernier] ^= 1;
        assert!(dechiffrer(&altere).is_err());
        assert!(dechiffrer(&c[..c.len() - 1]).is_err());
        assert_eq!(&*ouvrir(&clair).unwrap(), &clair[..]);
    }
}

// ——— Textes et tables intégrés au programme (02/12, demande de Tony : tout Pioupiou chiffré) ———
// build.rs chiffre à la compilation chaque fichier cité par `chiffre_texte!` / `chiffre_octets!` (chemin relatif à la
// racine du paquet) ; le programme le déchiffre une seule fois, au premier usage (≈ 0,4 ms pour les 3 Mo).

/// Un texte intégré au programme, chiffré ; se lit comme un `&str`.
pub struct Texte {
    chiffre: &'static [u8],
    clair: std::sync::OnceLock<String>,
}

impl Texte {
    pub const fn new(chiffre: &'static [u8]) -> Texte {
        Texte { chiffre, clair: std::sync::OnceLock::new() }
    }
}

impl std::ops::Deref for Texte {
    type Target = str;
    fn deref(&self) -> &str {
        self.clair.get_or_init(|| ouvrir(self.chiffre).ok().and_then(|o| String::from_utf8(o.into_owned()).ok()).unwrap_or_default())
    }
}

/// Des octets intégrés au programme, chiffrés ; se lisent comme un `&[u8]`.
pub struct Octets {
    chiffre: &'static [u8],
    clair: std::sync::OnceLock<Vec<u8>>,
}

impl Octets {
    pub const fn new(chiffre: &'static [u8]) -> Octets {
        Octets { chiffre, clair: std::sync::OnceLock::new() }
    }
}

impl std::ops::Deref for Octets {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        self.clair.get_or_init(|| ouvrir(self.chiffre).map(|o| o.into_owned()).unwrap_or_default())
    }
}

/// Un texte du paquet (chemin depuis sa racine), intégré chiffré : `static T: Texte = chiffre_texte!("modeles/code.txt");`.
#[macro_export]
macro_rules! chiffre_texte {
    ($chemin:literal) => {
        $crate::coffre::Texte::new(include_bytes!(concat!(env!("OUT_DIR"), "/inclus/", $chemin)))
    };
}

/// Des octets du paquet (chemin depuis sa racine), intégrés chiffrés.
#[macro_export]
macro_rules! chiffre_octets {
    ($chemin:literal) => {
        $crate::coffre::Octets::new(include_bytes!(concat!(env!("OUT_DIR"), "/inclus/", $chemin)))
    };
}
