// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Le format GGUF (version 3) pour les poids de Pioupiou JEPA : écriture et relecture.
//!
//! Le GGUF sert ici de conteneur : chaque fichier de poids de Pioupiou devient un tenseur d'octets
//! (type `I8`, une dimension = sa taille), nommé par son chemin (`poids/jepa.bin`…), en clair.
//! Les métadonnées donnent l'architecture (`pioupiou-jepa`), la version, la licence, la liste des
//! fichiers et l'empreinte SHA-256 de chacun, vérifiée à la relecture.
//!
//! Disposition (GGUF v3, petit-boutiste) : `GGUF`, version 3, nombre de tenseurs, nombre de
//! métadonnées ; les métadonnées (clé, type, valeur) ; la description de chaque tenseur (nom,
//! dimensions, type, décalage) ; du remplissage jusqu'à un multiple de 32 ; les données.
//!
//! N'utilise que la bibliothèque standard et `ring` (empreintes) : build.rs l'inclut aussi.

use std::collections::BTreeMap;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

pub const ARCHITECTURE: &str = "pioupiou-jepa";
const MAGIE: &[u8; 4] = b"GGUF";
const VERSION_GGUF: u32 = 3;
const ALIGNEMENT: u64 = 32;
/// Type ggml des tenseurs d'octets.
const GGML_I8: u32 = 24;

/// Une valeur de métadonnée (les seules sortes utilisées ici).
#[derive(Clone, Debug, PartialEq)]
pub enum Valeur {
    U32(u32),
    Texte(String),
    Textes(Vec<String>),
}

/// Un tenseur décrit dans l'en-tête : nom, taille en octets, place dans le fichier.
#[derive(Clone, Debug)]
pub struct Tenseur {
    pub nom: String,
    pub taille: u64,
    /// Position absolue des données dans le fichier.
    pub debut: u64,
}

/// Un GGUF ouvert : ses métadonnées et la liste de ses tenseurs (les données restent sur le disque).
pub struct Gguf {
    pub meta: BTreeMap<String, Valeur>,
    pub tenseurs: Vec<Tenseur>,
    fichier: std::fs::File,
}

fn ecrire_texte(w: &mut impl Write, s: &str) -> std::io::Result<()> {
    w.write_all(&(s.len() as u64).to_le_bytes())?;
    w.write_all(s.as_bytes())
}

fn ecrire_valeur(w: &mut impl Write, v: &Valeur) -> std::io::Result<()> {
    match v {
        Valeur::U32(x) => {
            w.write_all(&4u32.to_le_bytes())?;
            w.write_all(&x.to_le_bytes())
        }
        Valeur::Texte(s) => {
            w.write_all(&8u32.to_le_bytes())?;
            ecrire_texte(w, s)
        }
        Valeur::Textes(l) => {
            w.write_all(&9u32.to_le_bytes())?;
            w.write_all(&8u32.to_le_bytes())?;
            w.write_all(&(l.len() as u64).to_le_bytes())?;
            l.iter().try_for_each(|s| ecrire_texte(w, s))
        }
    }
}

fn aligner(x: u64) -> u64 {
    x.div_ceil(ALIGNEMENT) * ALIGNEMENT
}

/// L'empreinte SHA-256 en hexadécimal.
pub fn sha256(octets: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, octets).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Écrit un GGUF. `fichiers` : (nom du tenseur, taille en octets) dans l'ordre d'écriture ;
/// `donnees(i)` rend les octets du fichier `i` (appelé une fois par fichier, dans l'ordre).
/// Les métadonnées `<architecture>.fichiers` et `<architecture>.sha256` sont ajoutées ici.
pub fn ecrire(
    sortie: &Path,
    mut meta: BTreeMap<String, Valeur>,
    fichiers: &[(String, u64)],
    empreintes: &[String],
    mut donnees: impl FnMut(usize) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    meta.insert("general.architecture".into(), Valeur::Texte(ARCHITECTURE.into()));
    meta.insert("general.alignment".into(), Valeur::U32(ALIGNEMENT as u32));
    meta.insert(format!("{ARCHITECTURE}.fichiers"), Valeur::Textes(fichiers.iter().map(|f| f.0.clone()).collect()));
    meta.insert(format!("{ARCHITECTURE}.sha256"), Valeur::Textes(empreintes.to_vec()));
    let tmp = sortie.with_extension("gguf.partiel");
    let f = std::fs::File::create(&tmp).map_err(|e| format!("{} : {e}", tmp.display()))?;
    let mut w = BufWriter::with_capacity(1 << 22, f);
    let io = |e: std::io::Error| e.to_string();
    w.write_all(MAGIE).map_err(io)?;
    w.write_all(&VERSION_GGUF.to_le_bytes()).map_err(io)?;
    w.write_all(&(fichiers.len() as u64).to_le_bytes()).map_err(io)?;
    w.write_all(&(meta.len() as u64).to_le_bytes()).map_err(io)?;
    // general.architecture en premier (attendu par les lecteurs GGUF), le reste dans l'ordre des clés.
    let mut cles: Vec<&String> = meta.keys().collect();
    cles.sort_by_key(|k| (k.as_str() != "general.architecture", k.as_str()));
    for k in cles {
        ecrire_texte(&mut w, k).map_err(io)?;
        ecrire_valeur(&mut w, &meta[k]).map_err(io)?;
    }
    let mut decalage = 0u64;
    for (nom, taille) in fichiers {
        ecrire_texte(&mut w, nom).map_err(io)?;
        w.write_all(&1u32.to_le_bytes()).map_err(io)?;
        w.write_all(&taille.to_le_bytes()).map_err(io)?;
        w.write_all(&GGML_I8.to_le_bytes()).map_err(io)?;
        w.write_all(&decalage.to_le_bytes()).map_err(io)?;
        decalage = aligner(decalage + taille);
    }
    let mut position = w.stream_position().map_err(io)?;
    let zeros = [0u8; ALIGNEMENT as usize];
    w.write_all(&zeros[..(aligner(position) - position) as usize]).map_err(io)?;
    position = aligner(position);
    for (i, (nom, taille)) in fichiers.iter().enumerate() {
        let o = donnees(i)?;
        if o.len() as u64 != *taille || sha256(&o) != empreintes[i] {
            return Err(format!("{nom} : contenu différent du premier passage, rien écrit"));
        }
        w.write_all(&o).map_err(io)?;
        let fin = position + taille;
        w.write_all(&zeros[..(aligner(fin) - fin) as usize]).map_err(io)?;
        position = aligner(fin);
    }
    w.into_inner().map_err(|e| e.to_string())?.sync_all().map_err(io)?;
    std::fs::rename(&tmp, sortie).map_err(io)
}

fn lire_n<const N: usize>(r: &mut impl Read) -> Result<[u8; N], String> {
    let mut o = [0u8; N];
    r.read_exact(&mut o).map_err(|e| format!("GGUF tronqué : {e}"))?;
    Ok(o)
}
fn lire_u32(r: &mut impl Read) -> Result<u32, String> {
    Ok(u32::from_le_bytes(lire_n(r)?))
}
fn lire_u64(r: &mut impl Read) -> Result<u64, String> {
    Ok(u64::from_le_bytes(lire_n(r)?))
}
fn lire_texte(r: &mut impl Read) -> Result<String, String> {
    let n = lire_u64(r)?;
    if n > 1 << 20 {
        return Err("GGUF abîmé (texte trop long)".into());
    }
    let mut o = vec![0u8; n as usize];
    r.read_exact(&mut o).map_err(|e| format!("GGUF tronqué : {e}"))?;
    String::from_utf8(o).map_err(|_| "GGUF abîmé (texte non UTF-8)".into())
}

/// Lit une valeur ; les sortes inconnues de Pioupiou sont lues puis ignorées (`None`).
fn lire_valeur(r: &mut impl Read, sorte: u32) -> Result<Option<Valeur>, String> {
    let taille_simple = |s: u32| match s {
        0 | 1 | 7 => Some(1usize),
        2 | 3 => Some(2),
        4..=6 => Some(4),
        10..=12 => Some(8),
        _ => None,
    };
    Ok(match sorte {
        4 => Some(Valeur::U32(lire_u32(r)?)),
        8 => Some(Valeur::Texte(lire_texte(r)?)),
        9 => {
            let s = lire_u32(r)?;
            let n = lire_u64(r)?;
            if s == 8 {
                Some(Valeur::Textes((0..n).map(|_| lire_texte(r)).collect::<Result<_, _>>()?))
            } else {
                let t = taille_simple(s).ok_or("GGUF : tableau d'une sorte inconnue")?;
                std::io::copy(&mut r.take(n * t as u64), &mut std::io::sink()).map_err(|e| e.to_string())?;
                None
            }
        }
        s => {
            let t = taille_simple(s).ok_or("GGUF : métadonnée d'une sorte inconnue")?;
            std::io::copy(&mut r.take(t as u64), &mut std::io::sink()).map_err(|e| e.to_string())?;
            None
        }
    })
}

impl Gguf {
    /// Ouvre un GGUF de Pioupiou : lit l'en-tête, vérifie l'architecture.
    pub fn ouvrir(chemin: &Path) -> Result<Gguf, String> {
        let f = std::fs::File::open(chemin).map_err(|e| format!("{} : {e}", chemin.display()))?;
        let total = f.metadata().map_err(|e| e.to_string())?.len();
        let mut r = std::io::BufReader::new(f);
        if &lire_n::<4>(&mut r)? != MAGIE {
            return Err(format!("{} n'est pas un GGUF", chemin.display()));
        }
        let v = lire_u32(&mut r)?;
        if v != VERSION_GGUF {
            return Err(format!("GGUF version {v} : seule la version 3 est lue"));
        }
        let (nt, nm) = (lire_u64(&mut r)?, lire_u64(&mut r)?);
        let mut meta = BTreeMap::new();
        for _ in 0..nm {
            let k = lire_texte(&mut r)?;
            let s = lire_u32(&mut r)?;
            if let Some(v) = lire_valeur(&mut r, s)? {
                meta.insert(k, v);
            }
        }
        match meta.get("general.architecture") {
            Some(Valeur::Texte(a)) if a == ARCHITECTURE => {}
            a => return Err(format!("GGUF d'une autre architecture ({a:?}) : ce n'est pas Pioupiou JEPA")),
        }
        let alignement = match meta.get("general.alignment") {
            Some(Valeur::U32(a)) if *a > 0 => *a as u64,
            _ => ALIGNEMENT,
        };
        let mut brut = Vec::new();
        for _ in 0..nt {
            let nom = lire_texte(&mut r)?;
            let nd = lire_u32(&mut r)?;
            if nd != 1 {
                return Err(format!("{nom} : {nd} dimensions, 1 attendue"));
            }
            let taille = lire_u64(&mut r)?;
            let sorte = lire_u32(&mut r)?;
            if sorte != GGML_I8 {
                return Err(format!("{nom} : type ggml {sorte}, I8 attendu"));
            }
            brut.push((nom, taille, lire_u64(&mut r)?));
        }
        let entete = r.stream_position().map_err(|e| e.to_string())?;
        let donnees = entete.div_ceil(alignement) * alignement;
        let mut tenseurs = Vec::new();
        for (nom, taille, d) in brut {
            let debut = donnees + d;
            if debut.checked_add(taille).is_none_or(|f| f > total) {
                return Err(format!("{nom} dépasse la fin du fichier : GGUF tronqué"));
            }
            tenseurs.push(Tenseur { nom, taille, debut });
        }
        Ok(Gguf { meta, tenseurs, fichier: r.into_inner() })
    }

    pub fn texte(&self, cle: &str) -> Option<&str> {
        match self.meta.get(cle) {
            Some(Valeur::Texte(s)) => Some(s),
            _ => None,
        }
    }

    pub fn textes(&self, cle: &str) -> &[String] {
        match self.meta.get(cle) {
            Some(Valeur::Textes(l)) => l,
            _ => &[],
        }
    }

    /// Les octets d'un tenseur, vérifiés contre leur empreinte SHA-256 si le GGUF la donne.
    pub fn lire(&self, nom: &str) -> Result<Vec<u8>, String> {
        let t = self.tenseurs.iter().find(|t| t.nom == nom).ok_or_else(|| format!("{nom} absent du GGUF"))?;
        let mut f = &self.fichier;
        f.seek(SeekFrom::Start(t.debut)).map_err(|e| e.to_string())?;
        let mut o = vec![0u8; t.taille as usize];
        f.read_exact(&mut o).map_err(|e| format!("{nom} : {e}"))?;
        let noms = self.textes(&format!("{ARCHITECTURE}.fichiers"));
        if let Some(i) = noms.iter().position(|n| n == nom) {
            let attendue = self.textes(&format!("{ARCHITECTURE}.sha256")).get(i).ok_or("GGUF : empreinte manquante")?;
            if &sha256(&o) != attendue {
                return Err(format!("{nom} : empreinte SHA-256 différente, GGUF abîmé"));
            }
        }
        Ok(o)
    }

    /// Écrit chaque tenseur dans `dossier`, à son chemin (`dossier/poids/jepa.bin`…), vérifié.
    /// `garder(nom)` choisit les tenseurs à écrire.
    pub fn deballer(&self, dossier: &Path, garder: impl Fn(&str) -> bool) -> Result<usize, String> {
        let mut n = 0;
        for t in &self.tenseurs {
            if !garder(&t.nom) {
                continue;
            }
            if t.nom.split('/').any(|p| p.is_empty() || p == ".." || p == ".") || t.nom.starts_with('/') || t.nom.contains('\\') {
                return Err(format!("nom de tenseur refusé : {}", t.nom));
            }
            let o = self.lire(&t.nom)?;
            let c = dossier.join(&t.nom);
            std::fs::create_dir_all(c.parent().unwrap()).map_err(|e| e.to_string())?;
            let tmp = c.with_extension("deballage");
            std::fs::write(&tmp, &o).map_err(|e| format!("{} : {e}", c.display()))?;
            std::fs::rename(&tmp, &c).map_err(|e| e.to_string())?;
            n += 1;
        }
        Ok(n)
    }
}

/// Les morceaux du GGUF de Pioupiou, dans l'ordre. `depart` : un fichier `.gguf` (s'il s'appelle
/// `…-00001-of-00002.gguf`, ses frères sont pris aussi) ou un dossier (tous ses `pioupiou-jepa-1.8*.gguf`).
pub fn trouver(depart: &Path) -> Vec<std::path::PathBuf> {
    let (dossier, prefixe) = if depart.is_dir() {
        (depart.to_path_buf(), "pioupiou-jepa-1.8".to_string())
    } else {
        let nom = depart.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        match nom.find("-of-").and_then(|i| nom[..i].rfind('-')) {
            Some(i) => (depart.parent().unwrap_or(Path::new(".")).to_path_buf(), nom[..i].to_string()),
            None => return if depart.is_file() { vec![depart.to_path_buf()] } else { Vec::new() },
        }
    };
    let mut l: Vec<_> = std::fs::read_dir(&dossier)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "gguf") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefixe)))
        .collect();
    l.sort();
    l
}

/// Le nom du morceau `n` sur `total` : `pioupiou-jepa-1.8-00001-of-00002.gguf`.
pub fn nom_morceau(base: &str, n: usize, total: usize) -> String {
    format!("{base}-{n:05}-of-{total:05}.gguf")
}
