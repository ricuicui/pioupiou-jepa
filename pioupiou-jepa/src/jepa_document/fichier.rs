// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Télécharger le document : le PDF d'une réponse du JEPA document, et d'elle seule. Une réponse qui n'est
//! pas un document (la discussion, une explication, une lettre d'un autre outil) ne donne pas de fichier.

use super::{Sorte, pdf};
use std::path::{Path, PathBuf};

/// La sorte du document et sa langue, lues sur son texte exact.
fn reconnaitre(texte: &str) -> Option<(Sorte, bool)> {
    let l: Vec<&str> = texte.lines().collect();
    let premiere = *l.first()?;
    let titres = [
        ("COMPTE RENDU", Sorte::CompteRendu, false),
        ("MINUTES", Sorte::CompteRendu, true),
        ("ORDRE DU JOUR", Sorte::OrdreDuJour, false),
        ("AGENDA", Sorte::OrdreDuJour, true),
        ("ATTESTATION D'HÉBERGEMENT", Sorte::AttestationHebergement, false),
        ("ACCOMMODATION CERTIFICATE", Sorte::AttestationHebergement, true),
        ("ATTESTATION D'EMPLOYEUR", Sorte::AttestationEmployeur, false),
        ("EMPLOYMENT CERTIFICATE", Sorte::AttestationEmployeur, true),
        ("ATTESTATION SUR L'HONNEUR", Sorte::AttestationHonneur, false),
        ("SWORN STATEMENT", Sorte::AttestationHonneur, true),
        ("PROCURATION", Sorte::Procuration, false),
        ("LETTER OF AUTHORISATION", Sorte::Procuration, true),
        ("RECONNAISSANCE DE DETTE", Sorte::Dette, false),
        ("ACKNOWLEDGEMENT OF DEBT", Sorte::Dette, true),
        ("QUITTANCE DE LOYER", Sorte::Quittance, false),
        ("RENT RECEIPT", Sorte::Quittance, true),
        ("CONTRAT DE PRÊT D'OBJET", Sorte::Pret, false),
        ("ITEM LOAN AGREEMENT", Sorte::Pret, true),
    ];
    if let Some((_, s, en)) = titres.iter().find(|t| t.0 == premiere) {
        return Some((*s, *en));
    }
    // Une lettre : trois lignes d'en-tête, une ligne vide, puis son objet.
    if l.len() > 5 && l[3].is_empty() && l[..3].iter().all(|x| !x.is_empty()) {
        match l[4] {
            "Objet : Résiliation" => return Some((Sorte::Resiliation, false)),
            "Subject: Cancellation" => return Some((Sorte::Resiliation, true)),
            "Objet : Réclamation" => return Some((Sorte::Reclamation, false)),
            "Subject: Complaint" => return Some((Sorte::Reclamation, true)),
            "Objet : Démission" => return Some((Sorte::Demission, false)),
            "Subject: Resignation" => return Some((Sorte::Demission, true)),
            "Objet : Demande de congés" => return Some((Sorte::Conges, false)),
            "Subject: Leave request" => return Some((Sorte::Conges, true)),
            "Objet : Mise en demeure" => return Some((Sorte::MiseEnDemeure, false)),
            "Subject: Formal notice" => return Some((Sorte::MiseEnDemeure, true)),
            "Objet : Invitation" => return Some((Sorte::Invitation, false)),
            "Subject: Invitation" => return Some((Sorte::Invitation, true)),
            _ => {}
        }
    }
    // Un CV : le nom, le métier, une ligne vide, puis le téléphone et l'e-mail.
    if l.len() > 5 && l[2].is_empty() && !l[0].is_empty() && !l[1].is_empty() {
        if l[3].starts_with("Téléphone : ") && l[4].starts_with("E-mail : ") {
            return Some((Sorte::Cv, false));
        }
        if l[3].starts_with("Phone: ") && l[4].starts_with("Email: ") {
            return Some((Sorte::Cv, true));
        }
    }
    None
}

/// La réponse est-elle un document à télécharger ? (Sans fabriquer le PDF : appelé à chaque image.)
pub fn est_un_document(texte: &str) -> bool {
    reconnaitre(texte).is_some()
}

/// Le nom du fichier et le PDF du document. `None` : pas un document, ou un caractère hors de la police.
pub fn pdf_du_document(texte: &str) -> Option<(String, Vec<u8>)> {
    let (s, en) = reconnaitre(texte)?;
    let nom = match (s, en) {
        (Sorte::CompteRendu, false) => "Compte rendu",
        (Sorte::CompteRendu, true) => "Minutes",
        (Sorte::OrdreDuJour, false) => "Ordre du jour",
        (Sorte::OrdreDuJour, true) => "Agenda",
        (Sorte::AttestationHebergement, false) => "Attestation d'hébergement",
        (Sorte::AttestationHebergement, true) => "Accommodation certificate",
        (Sorte::AttestationEmployeur, false) => "Attestation d'employeur",
        (Sorte::AttestationEmployeur, true) => "Employment certificate",
        (Sorte::AttestationHonneur, false) => "Attestation sur l'honneur",
        (Sorte::AttestationHonneur, true) => "Sworn statement",
        (Sorte::Resiliation, false) => "Lettre de résiliation",
        (Sorte::Resiliation, true) => "Cancellation letter",
        (Sorte::Reclamation, false) => "Lettre de réclamation",
        (Sorte::Reclamation, true) => "Complaint letter",
        (Sorte::Cv, _) => "CV",
        (Sorte::Demission, false) => "Lettre de démission",
        (Sorte::Demission, true) => "Resignation letter",
        (Sorte::Conges, false) => "Demande de congés",
        (Sorte::Conges, true) => "Leave request",
        (Sorte::Dette, false) => "Reconnaissance de dette",
        (Sorte::Dette, true) => "Acknowledgement of debt",
        (Sorte::Quittance, false) => "Quittance de loyer",
        (Sorte::Quittance, true) => "Rent receipt",
        (Sorte::Pret, false) => "Contrat de prêt",
        (Sorte::Pret, true) => "Loan agreement",
        (Sorte::Invitation, _) => "Invitation",
        (Sorte::MiseEnDemeure, false) => "Mise en demeure",
        (Sorte::MiseEnDemeure, true) => "Formal notice",
        (Sorte::Procuration, false) => "Procuration",
        (Sorte::Procuration, true) => "Letter of authorisation",
    };
    Some((nom.to_string(), pdf::ecrire(nom, texte, s.allure(), en)?))
}

/// Enregistre le PDF dans ce dossier, sans jamais écraser un fichier (« CV (2).pdf »).
pub fn enregistrer(texte: &str, dossier: &Path) -> Result<PathBuf, String> {
    use std::io::Write;
    let (nom, octets) = pdf_du_document(texte).ok_or("pas un document, ou un caractère impossible à écrire en PDF")?;
    for k in 1..1000 {
        let chemin = dossier.join(if k == 1 { format!("{nom}.pdf") } else { format!("{nom} ({k}).pdf") });
        // `create_new` : même si un autre programme crée le fichier au même instant, rien n'est écrasé.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&chemin) {
            Ok(mut f) => return f.write_all(&octets).map(|()| chemin).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("trop de fichiers du même nom".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_document_se_telecharge_et_lui_seul() {
        let mut vus = std::collections::HashSet::new();
        for lot in [include_str!("../../outils/jepa-document/reglage.tsv"), include_str!("../../outils/jepa-document/controle9-demandes.tsv")] {
            for q in lot.lines().filter_map(|l| l.split('\t').nth(1)) {
                if let Some(d) = super::super::comprendre(q) {
                    assert_eq!(reconnaitre(&d.texte), Some((d.sorte, d.anglais)), "{}", d.texte);
                    assert!(pdf_du_document(&d.texte).is_some());
                    // Le document dans une discussion : pas de fichier.
                    assert!(!est_un_document(&format!("Voici votre document :\n\n{}", d.texte)));
                    vus.insert(d.sorte);
                }
            }
        }
        assert!(vus.len() >= 8, "{vus:?}");
        for t in ["", "Bonjour", "MINUTES de silence", "Objet : Résiliation", "Voici la liste :\n- pain"] {
            assert!(!est_un_document(t), "{t}");
        }
    }

    #[test]
    fn rien_n_est_ecrase() {
        let d = std::env::temp_dir().join(format!("pioupiou-document-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let t = "PROCURATION\n\nJe soussigné(e) Aline Rocher, donne procuration à Bastien Dufour pour retirer son colis.\n\nFait à [lieu], le [date].\n[Signature]";
        let (a, b) = (enregistrer(t, &d).unwrap(), enregistrer(t, &d).unwrap());
        assert!(a.ends_with("Procuration.pdf") && b.ends_with("Procuration (2).pdf"));
        assert!(enregistrer("Bonjour", &d).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
