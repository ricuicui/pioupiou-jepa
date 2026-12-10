// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Ce qui cause quoi, d'après un grand corpus anglais : à chaque « X because Y », « X, so Y »,
//! « X led to Y »…, les mots de la cause et ceux de l'effet sont comptés par paires (racines de
//! 5 lettres, mots vides ôtés). Une option de COPA est une bonne cause (ou un bon effet) si ses
//! mots et ceux de la prémisse forment souvent de telles paires, plus que le hasard ne le dirait
//! (information mutuelle). Aucune tâche de test n'est lue : seulement le corpus.
//!
//! Mesuré le 24/11 sur l'entraînement de COPA avec ~1 Go d'anglais (Wikipédia, Wikisource,
//! Wikinews…, `bin/apprendre_causes`) : liens « because / so » 52 % (6 M paires, trop rares),
//! mots voisins 53 % (55 % sur les questions d'origine) ; même les 20 écarts les plus nets ne
//! sont justes qu'à 65 %. Trop peu sûr pour répondre : ce n'est pas branché. Il faudrait un
//! corpus de récits bien plus grand (Gordon et al. 2011 : des millions d'histoires de blogs).

const BITS_PAIRES: u32 = 25;
const BITS_MOTS: u32 = 20;
/// Mots gardés de chaque côté du lien, les plus proches de lui.
const COTE_MAX: usize = 8;

pub struct TableCauses {
    paires: Vec<u32>,
    causes: Vec<u32>,
    effets: Vec<u32>,
    /// Nombre total de paires comptées.
    pub total: u64,
}

const VIDES: &[&str] = &[
    "the", "a", "an", "of", "to", "and", "in", "on", "at", "is", "was", "are", "were", "be", "been", "being", "it", "its", "his", "her", "him", "their", "them", "he", "she", "they",
    "i", "me", "my", "we", "us", "our", "you", "your", "with", "for", "from", "as", "by", "that", "this", "these", "those", "then", "into", "up", "out", "s", "t", "someone", "had",
    "has", "have", "would", "could", "will", "did", "do", "does", "so", "because", "which", "who", "whom", "there", "when", "what", "all", "also", "very", "too", "but", "or", "if",
    "than", "some", "any", "one", "can", "may", "might", "must", "should", "just", "about", "after", "before", "over", "more", "most", "such", "other", "being", "itself", "himself",
    "herself", "themselves", "myself", "result", "therefore", "thus", "consequently", "caused", "causes", "cause", "led", "leads", "lead", "due", "since", "resulted", "results",
];

/// Les racines utiles d'un bout de phrase (5 premières lettres des mots pleins).
pub fn racines(t: &str) -> Vec<String> {
    let mut v: Vec<String> = t
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|m| m.len() > 1 && !VIDES.contains(m) && !m.chars().all(|c| c.is_ascii_digit()))
        .map(|m| m.chars().take(5).collect())
        .collect();
    v.dedup();
    v
}

fn hacher(s: &str, bits: u32) -> usize {
    (s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)) as usize) & ((1 << bits) - 1)
}

/// Comme `hacher("{cause}>{effet}")`, sans fabriquer la chaîne (appelé des milliards de fois).
fn cle(cause: &str, effet: &str) -> usize {
    let f = |h: u64, b: u8| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3);
    let h = cause.bytes().fold(0xcbf2_9ce4_8422_2325u64, f);
    let h = effet.bytes().fold(f(h, b'>'), f);
    (h as usize) & ((1 << BITS_PAIRES) - 1)
}

/// Les liens cherchés : (motif, la cause est-elle avant le motif ?).
const LIENS: &[(&str, bool)] = &[
    (" because of ", false),
    (" because ", false),
    (" due to ", false),
    (" as a result of ", false),
    (" was caused by ", false),
    (" were caused by ", false),
    (", so ", true),
    (", and so ", true),
    (" and therefore ", true),
    (", therefore ", true),
    (", thus ", true),
    (", consequently ", true),
    (" as a result, ", true),
    (" led to ", true),
    (" leads to ", true),
    (" resulted in ", true),
    (" results in ", true),
    (" caused ", true),
    (" causes ", true),
];

/// Les paires (cause, effet) d'une phrase.
pub fn paires_de(phrase: &str) -> Vec<(String, String)> {
    let p = format!(" {} ", phrase.to_lowercase());
    let mut r = Vec::new();
    for &(motif, cause_avant) in LIENS {
        let Some(i) = p.find(motif) else { continue };
        // « so that » (le but), « so much », « so far » : pas une conséquence.
        let apres_brut = &p[i + motif.len()..];
        if motif.contains("so ") && ["that", "much", "far", "many", "long"].iter().any(|m| apres_brut.starts_with(m)) {
            continue;
        }
        let avant = p[..i].rsplit([';', ':', '(']).next().unwrap_or("");
        let apres = apres_brut.split([',', ';', ':', ')']).next().unwrap_or("");
        let (ra, rb) = (racines(avant), racines(apres));
        let ra: Vec<&String> = ra.iter().rev().take(COTE_MAX).collect();
        let rb: Vec<&String> = rb.iter().take(COTE_MAX).collect();
        let (cs, es) = if cause_avant { (&ra, &rb) } else { (&rb, &ra) };
        for c in cs {
            for e in es {
                if c != e {
                    r.push(((*c).clone(), (*e).clone()));
                }
            }
        }
        break;
    }
    // « Because Y, X. » : la cause d'abord.
    if r.is_empty()
        && let Some(reste) = p.trim_start().strip_prefix("because ")
        && let Some((c, e)) = reste.split_once(',')
    {
        for a in racines(c).iter().take(COTE_MAX) {
            for b in racines(e).iter().take(COTE_MAX) {
                if a != b {
                    r.push((a.clone(), b.clone()));
                }
            }
        }
    }
    r
}

impl TableCauses {
    pub fn vide() -> Self {
        TableCauses { paires: vec![0; 1 << BITS_PAIRES], causes: vec![0; 1 << BITS_MOTS], effets: vec![0; 1 << BITS_MOTS], total: 0 }
    }

    /// Compte les liens de cause d'un texte (une phrase par point).
    pub fn lire(&mut self, texte: &str) {
        for phrase in texte.split(['.', '!', '?', '\n']) {
            if phrase.len() < 12 || phrase.len() > 400 {
                continue;
            }
            for (c, e) in paires_de(phrase) {
                let k = cle(&c, &e);
                self.paires[k] = self.paires[k].saturating_add(1);
                let (kc, ke) = (hacher(&c, BITS_MOTS), hacher(&e, BITS_MOTS));
                self.causes[kc] = self.causes[kc].saturating_add(1);
                self.effets[ke] = self.effets[ke].saturating_add(1);
                self.total += 1;
            }
        }
    }

    /// Variante plus dense (Gordon et al. 2011) : dans chaque phrase, chaque mot plein et ceux
    /// qui le suivent à moins de `fenetre` mots pleins, comptés « avant → après ».
    pub fn lire_voisins(&mut self, texte: &str, fenetre: usize) {
        for phrase in texte.split(['.', '!', '?', '\n']) {
            if phrase.len() < 12 || phrase.len() > 400 {
                continue;
            }
            let r = racines(phrase);
            for i in 0..r.len() {
                for j in i + 1..(i + 1 + fenetre).min(r.len()) {
                    if r[i] == r[j] {
                        continue;
                    }
                    let k = cle(&r[i], &r[j]);
                    self.paires[k] = self.paires[k].saturating_add(1);
                    let (kc, ke) = (hacher(&r[i], BITS_MOTS), hacher(&r[j], BITS_MOTS));
                    self.causes[kc] = self.causes[kc].saturating_add(1);
                    self.effets[ke] = self.effets[ke].saturating_add(1);
                    self.total += 1;
                }
            }
        }
    }

    pub fn ajouter(&mut self, autre: &TableCauses) {
        for (a, b) in self.paires.iter_mut().zip(&autre.paires) {
            *a = a.saturating_add(*b);
        }
        for (a, b) in self.causes.iter_mut().zip(&autre.causes) {
            *a = a.saturating_add(*b);
        }
        for (a, b) in self.effets.iter_mut().zip(&autre.effets) {
            *a = a.saturating_add(*b);
        }
        self.total += autre.total;
    }

    /// Information mutuelle (lissée) de « `cause` entraîne `effet` » ; 0 si jamais vu ensemble.
    pub fn lien(&self, cause: &str, effet: &str) -> f32 {
        let n = self.paires[cle(cause, effet)] as f64;
        if n < 2.0 {
            return 0.0;
        }
        let (c, e) = (self.causes[hacher(cause, BITS_MOTS)] as f64, self.effets[hacher(effet, BITS_MOTS)] as f64);
        // Lissage : un mot très rare ne gagne pas tout (Luo et al. 2016, α = 0,66 sur l'effet).
        let pmi = ((n * (self.total as f64).powf(0.66)) / (c * e.powf(0.66) + 1.0)).ln();
        pmi.max(0.0) as f32
    }

    /// Note d'une cause pour un effet (deux bouts de phrase) : moyenne et maximum des liens.
    pub fn note(&self, cause: &str, effet: &str) -> (f32, f32) {
        let (m, x, _) = self.notes(cause, effet);
        (m, x)
    }

    /// Moyenne, maximum et somme des liens entre les mots de la cause et ceux de l'effet.
    pub fn notes(&self, cause: &str, effet: &str) -> (f32, f32, f32) {
        let (rc, re) = (racines(cause), racines(effet));
        if rc.is_empty() || re.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut somme = 0.0;
        let mut max: f32 = 0.0;
        for c in &rc {
            for e in &re {
                let l = self.lien(c, e);
                somme += l;
                max = max.max(l);
            }
        }
        (somme / (rc.len() * re.len()) as f32, max, somme)
    }

    pub fn en_octets(&self) -> Vec<u8> {
        // Comptes ramenés à 16 bits (au-delà de 65 535, la saturation ne change presque rien).
        let mut o = b"PCAU1".to_vec();
        o.extend(self.total.to_le_bytes());
        for v in [&self.paires, &self.causes, &self.effets] {
            for &x in v.iter() {
                o.extend((x.min(u16::MAX as u32) as u16).to_le_bytes());
            }
        }
        o
    }

    pub fn depuis_octets(o: &[u8]) -> Result<Self, String> {
        // Poids chiffrés (coffre) : déchiffrés en mémoire, jamais écrits en clair ; anciens en clair acceptés.
        let clair = crate::coffre::ouvrir(o)?;
        let o: &[u8] = &clair;
        if o.get(..5) != Some(b"PCAU1".as_slice()) {
            return Err("fichier de causes inconnu".into());
        }
        let total = u64::from_le_bytes(o.get(5..13).ok_or("tronqué")?.try_into().unwrap());
        let mots: Vec<u32> = o[13..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]) as u32).collect();
        let (np, nm) = (1usize << BITS_PAIRES, 1usize << BITS_MOTS);
        if mots.len() != np + 2 * nm {
            return Err("tronqué".into());
        }
        Ok(TableCauses { paires: mots[..np].to_vec(), causes: mots[np..np + nm].to_vec(), effets: mots[np + nm..].to_vec(), total })
    }
}

/// La table apprise (`poids-preentraines/causes.bin`), si elle existe.
pub fn table() -> Option<&'static TableCauses> {
    static T: std::sync::OnceLock<Option<TableCauses>> = std::sync::OnceLock::new();
    T.get_or_init(|| std::fs::read(crate::dossier_poids().join("poids-preentraines/causes.bin")).ok().and_then(|o| TableCauses::depuis_octets(&o).ok())).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_liens_de_cause() {
        let p = paires_de("The street was wet because it rained all night");
        assert!(p.contains(&("raine".into(), "stree".into())), "{p:?}");
        let p = paires_de("It rained all night, so the street was wet");
        assert!(p.contains(&("raine".into(), "stree".into())), "{p:?}");
        assert!(paires_de("He spoke slowly so that everyone understood").is_empty());
        let p = paires_de("Because it rained, the match was cancelled");
        assert!(p.contains(&("raine".into(), "cance".into())), "{p:?}");
    }

    #[test]
    fn la_vraie_cause_l_emporte() {
        let mut t = TableCauses::vide();
        for _ in 0..30 {
            t.lire("The street was wet because it rained. The plant died because nobody watered it. The man was tired, so he slept.");
        }
        let (bonne, _) = t.note("It rained", "The street was wet");
        let (mauvaise, _) = t.note("Nobody watered it", "The street was wet");
        assert!(bonne > mauvaise, "{bonne} {mauvaise}");
        let relue = TableCauses::depuis_octets(&t.en_octets()).unwrap();
        assert_eq!(relue.note("It rained", "The street was wet"), t.note("It rained", "The street was wet"));
    }
}
