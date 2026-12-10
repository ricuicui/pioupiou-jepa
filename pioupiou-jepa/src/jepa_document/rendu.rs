// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Les phrases fixes des documents. Chaque valeur est recopiée ; ce qui manque reste entre [crochets].

use super::Sorte;

struct R<'a>(&'a [(String, String)]);

impl R<'_> {
    fn un(&self, r: &str) -> Option<&str> {
        self.0.iter().find(|x| x.0 == r).map(|x| x.1.as_str())
    }
    fn tous(&self, r: &str) -> Vec<&str> {
        self.0.iter().filter(|x| x.0 == r).map(|x| x.1.as_str()).collect()
    }
    fn ou(&self, r: &str, vide: &str) -> String {
        self.un(r).unwrap_or(vide).to_string()
    }
}

fn haut(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |x| x.to_uppercase().collect::<String>() + c.as_str())
}

fn point(s: &str) -> String {
    if s.ends_with(['.', '!', '?']) { s.to_string() } else { format!("{s}.") }
}

/// « l'assemblée », « la réunion » : sans article, la phrase n'en a pas besoin.
pub fn ecrire(sorte: Sorte, en: bool, roles: &[(String, String)]) -> Option<String> {
    let r = R(roles);
    let mut l: Vec<String> = Vec::new();
    let nl = |l: &mut Vec<String>| l.push(String::new());
    let liste = |l: &mut Vec<String>, titre: &str, v: Vec<&str>| {
        if !v.is_empty() {
            l.push(String::new());
            l.push(titre.to_string());
            l.extend(v.iter().map(|x| format!("- {}", haut(x))));
        }
    };
    match (sorte, en) {
        (Sorte::CompteRendu | Sorte::OrdreDuJour, _) => {
            let titre = match (sorte, en) {
                (Sorte::CompteRendu, false) => "COMPTE RENDU",
                (Sorte::CompteRendu, true) => "MINUTES",
                (_, false) => "ORDRE DU JOUR",
                (_, true) => "AGENDA",
            };
            l.push(titre.into());
            nl(&mut l);
            let x = |fr: &str, e: &str| if en { format!("{e}: ") } else { format!("{fr} : ") };
            l.push(x("Objet", "Subject") + &haut(&r.ou("objet", if en { "[subject of the meeting]" } else { "[objet de la réunion]" })));
            l.push(x("Date", "Date") + &r.ou("date", "[date]"));
            if let Some(h) = r.un("heure") {
                l.push(x("Heure", "Time") + h);
            }
            if let Some(h) = r.un("lieu") {
                l.push(x("Lieu", "Location") + h);
            }
            let personnes = |l: &mut Vec<String>, fr: &str, e: &str, role: &str| {
                let v = r.tous(role);
                if !v.is_empty() {
                    l.push(x(fr, e) + &v.join(", "));
                }
            };
            if sorte == Sorte::CompteRendu {
                personnes(&mut l, "Présents", "Present", "presents");
                personnes(&mut l, "Absents", "Absent", "absents");
                liste(&mut l, if en { "Points discussed" } else { "Points abordés" }, r.tous("points"));
                liste(&mut l, if en { "Decisions" } else { "Décisions" }, r.tous("decisions"));
                liste(&mut l, if en { "Action items" } else { "Actions à mener" }, r.tous("actions"));
                if r.tous("points").is_empty() && r.tous("decisions").is_empty() && r.tous("actions").is_empty() {
                    nl(&mut l);
                    l.push(if en { "[Points discussed and decisions]" } else { "[Points abordés et décisions]" }.into());
                }
                if let Some(d) = r.un("prochaine") {
                    nl(&mut l);
                    let h = r.un("prochaine_heure").map(|h| if en { format!(" at {h}") } else { format!(" à {h}") }).unwrap_or_default();
                    l.push(x("Prochaine réunion", "Next meeting") + d + &h);
                }
            } else {
                personnes(&mut l, "Participants", "Participants", "participants");
                nl(&mut l);
                l.push(if en { "Items" } else { "Points à aborder" }.into());
                for p in r.tous("points") {
                    l.push(format!("- {}", haut(p)));
                }
            }
        }
        (Sorte::AttestationHebergement, false) => {
            l.push("ATTESTATION D'HÉBERGEMENT".into());
            nl(&mut l);
            let naissance = naissance(&r, "naissance_date", "naissance_lieu", false, true);
            l.push(format!("Je soussigné(e) {}{naissance}, atteste sur l'honneur héberger à mon domicile{} {}{}.", r.ou("declarant", "[votre nom]"), if r.un("gratuit").is_some() { ", à titre gratuit," } else { "" }, r.un("heberge")?, self_naissance(&r, false)));
            l.push(format!("Adresse du domicile : {}", r.ou("adresse", "[votre adresse]")));
            l.push(format!("Hébergement depuis : {}", r.ou("depuis", "[date de début]")));
            fin_attestation(&mut l, false);
        }
        (Sorte::AttestationHebergement, true) => {
            l.push("ACCOMMODATION CERTIFICATE".into());
            nl(&mut l);
            let naissance = naissance(&r, "naissance_date", "naissance_lieu", true, true);
            l.push(format!("I, the undersigned {}{naissance}, declare on my honour that I accommodate{} {}{} at my home.", r.ou("declarant", "[your name]"), if r.un("gratuit").is_some() { ", free of charge," } else { "" }, r.un("heberge")?, self_naissance(&r, true)));
            l.push(format!("Home address: {}", r.ou("adresse", "[your address]")));
            l.push(format!("Accommodated since: {}", r.ou("depuis", "[start date]")));
            fin_attestation(&mut l, true);
        }
        (Sorte::AttestationEmployeur, false) => {
            l.push("ATTESTATION D'EMPLOYEUR".into());
            nl(&mut l);
            l.push("Je soussigné(e) [nom et fonction du signataire], atteste que la personne ci-dessous est employée dans l'entreprise.".into());
            nl(&mut l);
            l.push(format!("Salarié(e) : {}", r.un("salarie")?));
            l.push(format!("Employeur : {}", r.ou("employeur", "[nom de l'entreprise]")));
            l.push(format!("Poste : {}", haut(&r.ou("poste", "[poste occupé]"))));
            match r.un("depuis_le") {
                Some(d) => l.push(format!("Date d'entrée : {d}")),
                None => l.push(format!("Depuis : {}", r.ou("depuis", "[date d'entrée]"))),
            }
            fin_attestation(&mut l, false);
        }
        (Sorte::AttestationEmployeur, true) => {
            l.push("EMPLOYMENT CERTIFICATE".into());
            nl(&mut l);
            l.push("I, the undersigned [name and position of the signatory], certify that the person below is employed by the company.".into());
            nl(&mut l);
            l.push(format!("Employee: {}", r.un("salarie")?));
            l.push(format!("Employer: {}", r.ou("employeur", "[company name]")));
            l.push(format!("Position: {}", haut(&r.ou("poste", "[position held]"))));
            match r.un("depuis_le") {
                Some(d) => l.push(format!("Start date: {d}")),
                None => l.push(format!("Since: {}", r.ou("depuis", "[start date]"))),
            }
            fin_attestation(&mut l, true);
        }
        (Sorte::AttestationHonneur, false) => {
            l.push("ATTESTATION SUR L'HONNEUR".into());
            nl(&mut l);
            let naissance = naissance(&r, "naissance_date", "naissance_lieu", false, true);
            let adresse = r.un("adresse").map(|a| format!(", demeurant {a}")).unwrap_or_default();
            let fait = match (r.un("fait"), r.un("fait_inf")) {
                (Some(f), _) => {
                    let p = crate::assistant::lecteur_texte::plat(f);
                    let e = p.starts_with(['a', 'e', 'i', 'o', 'u', 'y']) && !f.starts_with(|c: char| c.is_uppercase()) && ["aucun", "au ", "on ", "un ", "une "].iter().any(|x| p.starts_with(x));
                    if e { format!("qu'{f}") } else { format!("que {f}") }
                }
                (None, Some(f)) => f.to_string(),
                _ => return None,
            };
            l.push(format!("Je soussigné(e) {}{naissance}{adresse}, atteste sur l'honneur {}", r.ou("declarant", "[votre nom]"), point(&fait)));
            fin_attestation(&mut l, false);
        }
        (Sorte::AttestationHonneur, true) => {
            l.push("SWORN STATEMENT".into());
            nl(&mut l);
            let naissance = naissance(&r, "naissance_date", "naissance_lieu", true, true);
            let adresse = r.un("adresse").map(|a| format!(", residing at {a}")).unwrap_or_default();
            l.push(format!("I, the undersigned {}{naissance}{adresse}, declare on my honour that {}", r.ou("declarant", "[your name]"), point(r.un("fait")?)));
            fin_attestation(&mut l, true);
        }
        (Sorte::Resiliation, _) => {
            let objet = r.un("objet").or(r.un("objet2"));
            let x = |fr: &str, e: &str| if en { format!("{e}: ") } else { format!("{fr} : ") };
            // 08/12 : « au nom de Sophie Martin » : le nom en tête et en signature.
            let signe = r.un("signataire");
            match signe {
                Some(s) => {
                    l.push(s.to_string());
                    l.push(if en { "[Your address]" } else { "[Votre adresse]" }.into());
                    l.push(r.un("organisme").map(String::from).unwrap_or(if en { "[Recipient]" } else { "[Destinataire]" }.into()));
                    l.push(if en { "[Place and date]" } else { "[Lieu et date]" }.into());
                    l.push(String::new());
                }
                None => entete(&mut l, r.un("organisme"), en),
            }
            l.push(if en { "Subject: Cancellation" } else { "Objet : Résiliation" }.into());
            nl(&mut l);
            l.push(if en { "Dear Sir or Madam," } else { "Madame, Monsieur," }.into());
            nl(&mut l);
            l.push(if en { "I hereby give you notice of the cancellation of the contract below." } else { "Je vous informe que je résilie le contrat ci-dessous." }.into());
            nl(&mut l);
            l.push(x("Contrat", "Contract") + &objet.map(haut).unwrap_or(if en { "[contract to cancel]" } else { "[contrat à résilier]" }.into()));
            if let Some(v) = r.un("reference") {
                l.push(x("Référence", "Reference") + v);
            }
            if let Some(v) = r.un("adresse") {
                l.push(x("Adresse", "Address") + v);
            }
            l.push(x("Date d'effet", "Effective date") + &r.ou("date_effet", if en { "[date]" } else { "[date]" }));
            if let Some(v) = r.un("preavis").or(r.un("preavis_de")) {
                l.push(x("Préavis", "Notice") + v);
            }
            if let Some(v) = r.un("depart") {
                l.push(x("Départ", "Departure") + v);
            }
            if let Some(v) = r.un("motif").or(r.un("motif_car")).or(r.un("motif_de")) {
                l.push(x("Motif", "Reason") + v);
            }
            nl(&mut l);
            l.push(if en { "Please confirm in writing that you have received this cancellation." } else { "Je vous remercie de me confirmer par écrit la réception de cette résiliation." }.into());
            fin_lettre(&mut l, en);
            if let Some(s) = signe {
                l.push(s.to_string());
            }
        }
        (Sorte::Demission | Sorte::Conges | Sorte::MiseEnDemeure | Sorte::Invitation, _) => {
            let x = |fr: &str, e: &str| if en { format!("{e}: ") } else { format!("{fr} : ") };
            let qui = r.un("destinataire").or(r.un("organisme"));
            entete(&mut l, qui, en);
            let (objet, phrase, fin) = match (sorte, en) {
                (Sorte::Demission, false) => ("Démission", "Je vous informe de ma décision de démissionner de mon poste.", "Je vous remercie de me remettre à mon départ les documents de fin de contrat."),
                (Sorte::Demission, true) => ("Resignation", "Please accept this letter as notice of my resignation from my position.", "Please let me have my final documents when I leave."),
                (Sorte::Conges, false) => ("Demande de congés", "Je vous demande de bien vouloir m'accorder les congés ci-dessous.", "Dans l'attente de votre accord, je vous remercie."),
                (Sorte::Conges, true) => ("Leave request", "I would like to request the leave below.", "I look forward to your approval."),
                (Sorte::MiseEnDemeure, false) => ("Mise en demeure", "Malgré mes demandes, la somme ci-dessous reste impayée. Je vous mets en demeure de la régler.", "À défaut de paiement, je me réserve le droit d'engager toute procédure utile."),
                (Sorte::MiseEnDemeure, true) => ("Formal notice", "The sum below is still unpaid. I formally ask you to pay it.", "Failing payment, I reserve the right to take any appropriate action."),
                (_, false) => ("Invitation", "J'ai le plaisir de vous inviter à l'événement ci-dessous.", "Dans l'attente de vous y retrouver."),
                (_, true) => ("Invitation", "I am pleased to invite you to the event below.", "I look forward to seeing you there."),
            };
            l.push(x("Objet", "Subject") + objet);
            nl(&mut l);
            l.push(if en { "Dear Sir or Madam," } else { "Madame, Monsieur," }.into());
            nl(&mut l);
            l.push(phrase.into());
            nl(&mut l);
            let lignes: &[(&str, &str, &str, Option<(&str, &str)>)] = match sorte {
                Sorte::Demission => &[("poste", "Poste", "Position", Some(("[votre poste]", "[your position]"))), ("depart", "Dernier jour de travail", "Last day of work", Some(("[date]", "[date]"))), ("preavis_de", "Préavis", "Notice period", None)],
                Sorte::Conges => &[("poste", "Poste", "Position", None), ("debut", "Premier jour", "First day", None), ("fin", "Dernier jour", "Last day", Some(("[date]", "[date]"))), ("reprise", "Reprise le", "Back at work on", None)],
                Sorte::MiseEnDemeure => &[
                    ("reference", "Facture", "Invoice", Some(("[référence]", "[reference]"))),
                    ("date_facture", "Date de la facture", "Invoice date", None),
                    ("montant", "Somme due", "Amount due", Some(("[montant]", "[amount]"))),
                    ("impayee", "Impayée depuis", "Unpaid since", None),
                    ("delai", "Délai de paiement", "Time to pay", None),
                    ("limite", "À payer au plus tard", "To be paid by", None),
                ],
                _ => &[("evenement", "Événement", "Event", None), ("date", "Date", "Date", None), ("heure", "Heure", "Time", Some(("[heure]", "[time]"))), ("lieu", "Lieu", "Place", Some(("[lieu]", "[place]"))), ("reponse", "Réponse avant le", "Please reply by", None)],
            };
            for (role, fr, e, vide) in lignes {
                let t = x(fr, e);
                match (r.un(role), vide) {
                    (Some(v), _) => l.push(t + &if *role == "evenement" || *role == "poste" { haut(v) } else { v.to_string() }),
                    (None, Some((vf, ve))) => l.push(t + if en { ve } else { vf }),
                    _ => {}
                }
            }
            if sorte == Sorte::MiseEnDemeure && r.un("delai").is_none() && r.un("limite").is_none() {
                l.push(x("Délai de paiement", "Time to pay") + if en { "[number of days]" } else { "[nombre de jours]" });
            }
            if r.un("gratuite").is_some() {
                l.push(if en { "Free entry" } else { "Entrée gratuite" }.into());
            }
            nl(&mut l);
            l.push(fin.into());
            fin_lettre(&mut l, en);
        }
        (Sorte::Dette | Sorte::Quittance | Sorte::Pret, _) => {
            let x = |fr: &str, e: &str| if en { format!("{e}: ") } else { format!("{fr} : ") };
            let b = |fr: &str, e: &str| if en { e.to_string() } else { fr.to_string() };
            match sorte {
                Sorte::Dette => {
                    l.push(b("RECONNAISSANCE DE DETTE", "ACKNOWLEDGEMENT OF DEBT"));
                    nl(&mut l);
                    l.push(b("Je soussigné(e) reconnais devoir la somme ci-dessous.", "I, the undersigned, acknowledge that I owe the sum below."));
                    nl(&mut l);
                    l.push(x("Débiteur", "Debtor") + &r.ou("debiteur", if en { "[your name]" } else { "[votre nom]" }));
                    l.push(x("Créancier", "Creditor") + r.un("creancier")?);
                    l.push(x("Somme due", "Amount owed") + r.un("montant")?);
                    l.push(x("En toutes lettres", "In words") + if en { "[amount in words]" } else { "[montant en toutes lettres]" });
                    if let Some(d) = r.un("date_pret") {
                        l.push(x("Somme reçue le", "Received on") + d);
                    }
                    l.push(x("À rembourser au plus tard le", "To be repaid by") + &r.ou("echeance", "[date]"));
                }
                Sorte::Quittance => {
                    l.push(b("QUITTANCE DE LOYER", "RENT RECEIPT"));
                    nl(&mut l);
                    l.push(b("Le bailleur ci-dessous reconnaît avoir reçu du locataire la somme indiquée et lui en donne quittance.", "The landlord below confirms having received the sum shown from the tenant."));
                    nl(&mut l);
                    l.push(x("Bailleur", "Landlord") + &r.ou("bailleur", if en { "[landlord's name]" } else { "[nom du bailleur]" }));
                    l.push(x("Locataire", "Tenant") + r.un("locataire")?);
                    l.push(x("Adresse du logement", "Address of the property") + &r.ou("adresse", if en { "[address]" } else { "[adresse]" }));
                    l.push(x("Période", "Period") + &r.ou("periode", if en { "[month and year]" } else { "[mois et année]" }));
                    l.push(x("Loyer", "Rent") + r.un("montant")?);
                    if let Some(c) = r.un("charges") {
                        l.push(x("Charges", "Service charge") + c);
                    }
                    if let Some(c) = r.un("paye_le") {
                        l.push(x("Payé le", "Paid on") + c);
                    }
                }
                _ => {
                    l.push(b("CONTRAT DE PRÊT D'OBJET", "ITEM LOAN AGREEMENT"));
                    nl(&mut l);
                    l.push(b("Le prêteur remet l'objet ci-dessous à l'emprunteur, qui s'engage à le rendre en bon état.", "The lender hands the item below to the borrower, who undertakes to return it in good condition."));
                    nl(&mut l);
                    l.push(x("Prêteur", "Lender") + r.un("preteur")?);
                    l.push(x("Emprunteur", "Borrower") + r.un("emprunteur")?);
                    l.push(x("Objet prêté", "Item") + &haut(r.un("objet")?));
                    l.push(x("Début du prêt", "Start of the loan") + &r.ou("debut", "[date]"));
                    l.push(x("À rendre le", "To be returned on") + &r.ou("fin", "[date]"));
                    if let Some(c) = r.un("caution") {
                        l.push(x("Caution", "Deposit") + c);
                    }
                }
            }
            fin_attestation(&mut l, en);
        }
        (Sorte::Cv, _) => {
            let x = |fr: &str, e: &str| if en { format!("{e}: ") } else { format!("{fr} : ") };
            l.push(r.un("nom")?.to_string());
            l.push(haut(&r.ou("metier", if en { "[target position]" } else { "[poste recherché]" })));
            nl(&mut l);
            l.push(x("Téléphone", "Phone") + &r.ou("tel", if en { "[phone]" } else { "[téléphone]" }));
            l.push(x("E-mail", "Email") + &r.ou("courriel", if en { "[email]" } else { "[e-mail]" }));
            l.push(x("Adresse", "Address") + &r.un("adresse").or(r.un("ville")).map(String::from).unwrap_or(if en { "[address]" } else { "[adresse]" }.into()));
            if let Some(d) = r.un("naissance") {
                l.push(x("Date de naissance", "Date of birth") + d);
            }
            if let Some(p) = r.un("permis") {
                l.push(x("Permis de conduire", "Driving licence") + &haut(p));
            }
            liste(&mut l, if en { "Work experience" } else { "Expérience professionnelle" }, r.tous("experiences"));
            liste(&mut l, if en { "Education" } else { "Formation" }, r.tous("formations"));
            liste(&mut l, if en { "Skills" } else { "Compétences" }, r.tous("competences"));
            liste(&mut l, if en { "Languages" } else { "Langues" }, r.tous("langues"));
            liste(&mut l, if en { "Interests" } else { "Centres d'intérêt" }, r.tous("loisirs"));
        }
        (Sorte::Procuration, _) => {
            l.push(if en { "LETTER OF AUTHORISATION" } else { "PROCURATION" }.into());
            nl(&mut l);
            let naissance = naissance(&r, "naissance_date", "naissance_lieu", en, true);
            let adresse = r.un("adresse").map(|a| if en { format!(", residing at {a}") } else { format!(", demeurant {a}") }).unwrap_or_default();
            let (d, m, a) = (r.ou("declarant", if en { "[your name]" } else { "[votre nom]" }), r.un("mandataire")?, r.un("acte")?);
            l.push(if en { format!("I, the undersigned {d}{naissance}{adresse}, authorise {m} to {}", point(a)) } else { format!("Je soussigné(e) {d}{naissance}{adresse}, donne procuration à {m} pour {}", point(a)) });
            fin_attestation(&mut l, en);
        }
        (Sorte::Reclamation, _) => {
            let x = |fr: &str, e: &str| if en { format!("{e}: ") } else { format!("{fr} : ") };
            entete(&mut l, r.un("destinataire"), en);
            l.push(if en { "Subject: Complaint" } else { "Objet : Réclamation" }.into());
            nl(&mut l);
            l.push(if en { "Dear Sir or Madam," } else { "Madame, Monsieur," }.into());
            nl(&mut l);
            l.push(if en { "I am writing to make a complaint about the following." } else { "Je vous adresse une réclamation au sujet de ce qui suit." }.into());
            nl(&mut l);
            l.push(x("Objet concerné", "Item") + &haut(r.un("objet")?));
            for (role, fr, e) in [("reference", "Référence", "Reference"), ("vendeur", "Acheté chez", "Bought from"), ("date_achat", "Date d'achat", "Date of purchase"), ("date_commande", "Date de commande", "Order date"), ("date_livraison", "Date de livraison", "Delivery date"), ("montant", "Montant", "Amount"), ("probleme", "Problème", "Problem"), ("demande", "Ma demande", "My request")] {
                match r.un(role) {
                    Some(v) => l.push(x(fr, e) + v),
                    None if role == "probleme" => l.push(x(fr, e) + if en { "[describe the problem]" } else { "[décrivez le problème]" }),
                    None if role == "demande" => l.push(x(fr, e) + if en { "[refund, repair, replacement]" } else { "[remboursement, réparation, échange]" }),
                    None => {}
                }
            }
            nl(&mut l);
            l.push(if en { "I look forward to your reply." } else { "Dans l'attente de votre réponse, je vous remercie de l'attention portée à ma demande." }.into());
            fin_lettre(&mut l, en);
        }
    }
    Some(l.join("\n"))
}

fn naissance(r: &R, d: &str, v: &str, en: bool, _declarant: bool) -> String {
    match (r.un(d), r.un(v), en) {
        (Some(d), Some(v), false) => format!(", né(e) le {d} à {v}"),
        (Some(d), None, false) => format!(", né(e) le {d}"),
        (Some(d), Some(v), true) => format!(", born on {d} in {v}"),
        (Some(d), None, true) => format!(", born on {d}"),
        _ => String::new(),
    }
}

fn self_naissance(r: &R, en: bool) -> String {
    naissance(r, "heberge_naissance_date", "heberge_naissance_lieu", en, false)
}

fn entete(l: &mut Vec<String>, qui: Option<&str>, en: bool) {
    l.push(if en { "[Your name and address]" } else { "[Votre nom et votre adresse]" }.into());
    l.push(qui.map(String::from).unwrap_or(if en { "[Recipient]" } else { "[Destinataire]" }.into()));
    l.push(if en { "[Place and date]" } else { "[Lieu et date]" }.into());
    l.push(String::new());
}

fn fin_lettre(l: &mut Vec<String>, en: bool) {
    l.push(String::new());
    l.push(if en { "Yours faithfully," } else { "Veuillez agréer, Madame, Monsieur, mes salutations distinguées." }.into());
    l.push(if en { "[Your signature]" } else { "[Votre signature]" }.into());
}

fn fin_attestation(l: &mut Vec<String>, en: bool) {
    l.push(String::new());
    l.push(if en { "Issued at [place], on [date]." } else { "Fait à [lieu], le [date]." }.into());
    l.push(if en { "[Signature]" } else { "[Signature]" }.into());
}
