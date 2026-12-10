// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Pages web d'essai pour le résumeur : de vraies informations (horaires, prix, dates,
//! conditions) noyées dans ce qui encombre une page — menus, bandeaux de cookies, pieds de
//! page, réseaux sociaux — et des phrases creuses (« Bienvenue sur notre site ! »).
//! Chaque ligne est étiquetée : `cle`, `bruit` ou `creux`. Les derniers gabarits de chaque
//! liste sont réservés au test (jamais vus à l'entraînement).

use crate::jeu::{Alea, Langue, valeur};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sorte {
    /// La phrase qui dit ce qu'est le site ou l'entreprise.
    Presentation,
    Cle,
    Bruit,
    Creux,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ligne {
    pub texte: String,
    pub sorte: Sorte,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub langue: Langue,
    pub titre: String,
    pub lignes: Vec<Ligne>,
}

impl Page {
    /// Les informations utiles : la présentation et les phrases clés.
    pub fn cles(&self) -> Vec<&str> {
        self.lignes.iter().filter(|l| matches!(l.sorte, Sorte::Cle | Sorte::Presentation)).map(|l| l.texte.as_str()).collect()
    }

    pub fn presentation(&self) -> Option<&str> {
        self.lignes.iter().find(|l| l.sorte == Sorte::Presentation).map(|l| l.texte.as_str())
    }
}

/// Nombre de gabarits réservés au test, en fin de chaque liste.
const RESERVES: usize = 3;

const CLES_FR: &[&str] = &[
    "{client} est ouvert du lundi au vendredi, de {heure} à 19 h.",
    "La livraison est offerte à partir de {montant} d'achat, partout à {ville}.",
    "Nos {produit} sont vendus {montant} l'unité et fabriqués à {ville}.",
    "Le magasin sera fermé le {date} pour travaux.",
    "Les commandes passées avant {heure} sont expédiées le jour même.",
    "Le nouveau tarif de {montant} s'applique à partir du {date}.",
    "Un retour est possible sous {quantite} jours, sans frais.",
    "La réunion publique aura lieu le {date} à {heure}, salle des fêtes de {ville}.",
    "L'abonnement annuel coûte {montant}, résiliable à tout moment.",
    "Le dossier doit être déposé avant le {date}, en ligne ou en mairie.",
    "{client} propose {quantite} modèles de {produit} en stock.",
    "Les horaires changent le {date} : ouverture à {heure} le samedi.",
    "Le stage dure {quantite} jours et coûte {montant} par personne.",
    "Le parking est gratuit pendant {quantite} heures pour les clients.",
    "Les inscriptions à l'atelier du {date} sont ouvertes jusqu'à la veille.",
    "Le remboursement est versé sous {quantite} jours ouvrés après réception.",
    "Une remise de {montant} est accordée aux clients inscrits avant le {date}.",
];

const CLES_EN: &[&str] = &[
    "{client} is open Monday to Friday, from {heure} to 7 pm.",
    "Delivery is free on orders over {montant} anywhere in {ville}.",
    "Our {produit} cost {montant} each and are made in {ville}.",
    "The shop will be closed on {date} for refurbishment.",
    "Orders placed before {heure} are shipped the same day.",
    "The new price of {montant} applies from {date}.",
    "Returns are accepted within {quantite} days, free of charge.",
    "The annual subscription costs {montant} and can be cancelled at any time.",
    "Applications must be submitted before {date}, online or at the town hall.",
    "The course lasts {quantite} days and costs {montant} per person.",
    "Refunds are paid within {quantite} working days of receipt.",
    "A discount of {montant} is given to customers who sign up before {date}.",
];

// Ce qu'est le site, sans chiffres : souvent la première vraie phrase, parfois un titre sans point.
const PRESENTATIONS_FR: &[&str] = &[
    "{client} répare et entretient les véhicules de toutes marques à {ville}.",
    "{client} est une boulangerie artisanale installée au cœur de {ville}.",
    "{client} accompagne les particuliers et les entreprises dans toutes leurs démarches.",
    "Le site officiel de {client} présente ses services, ses tarifs et ses horaires.",
    "{client}, votre spécialiste des {produit} à {ville}",
    "{client} conçoit et fabrique des {produit} sur mesure pour les professionnels.",
    "Cette page présente l'offre de {client} pour les associations et les collectivités.",
    "{client} est un service public qui aide les habitants de {ville} au quotidien.",
    "Le logiciel de {client} permet de gérer ses factures et ses devis en ligne.",
    "{client} vend en ligne des {produit} d'occasion, contrôlés et garantis.",
    "{client}, l'agence qui organise vos événements d'entreprise à {ville}",
    "{client} forme les adultes aux métiers du numérique, à distance ou sur place.",
    "La mairie de {ville} met en ligne ses démarches, ses actualités et son agenda.",
];

const PRESENTATIONS_EN: &[&str] = &[
    "{client} repairs and services vehicles of all makes in {ville}.",
    "{client} is an independent bakery in the heart of {ville}.",
    "The official website of {client} presents its services, prices and opening hours.",
    "{client}, your {produit} specialist in {ville}",
    "{client} designs and makes custom {produit} for businesses.",
    "{client} sells refurbished {produit} online, checked and guaranteed.",
    "{client} trains adults for digital jobs, online or on site.",
    "{client}, the agency that organises your company events in {ville}",
    "This page describes what {client} offers to charities and local councils.",
];

const BRUIT_FR: &[&str] = &[
    "Accueil", "Contact", "Mentions légales", "Nous utilisons des cookies pour améliorer votre expérience.", "Accepter tous les cookies",
    "Refuser", "© 2026 Tous droits réservés.", "Inscrivez-vous à notre newsletter !", "Suivez-nous sur Facebook et Instagram.", "Lire aussi :",
    "Partager cet article", "Panier (0)", "Se connecter", "Plan du site", "Retour en haut de page", "Menu", "Rechercher…",
    "Paramétrer les cookies", "Politique de confidentialité", "Ce site utilise des traceurs publicitaires.", "Mon compte",
];

const BRUIT_EN: &[&str] = &[
    "Home", "Contact us", "Legal notice", "We use cookies to improve your experience.", "Accept all cookies", "Reject",
    "© 2026 All rights reserved.", "Sign up to our newsletter!", "Follow us on Facebook and Instagram.", "Read more:", "Share this article",
    "Basket (0)", "Log in", "Sitemap", "Back to top", "Cookie settings", "Privacy policy", "My account",
];

const CREUX_FR: &[&str] = &[
    "Bienvenue sur notre site internet !", "Nous sommes ravis de vous accueillir.", "N'hésitez pas à nous contacter pour plus d'informations.",
    "Votre satisfaction est notre priorité.", "Découvrez dès maintenant notre univers.", "Merci de votre visite et à bientôt !",
    "Nous mettons tout notre cœur dans ce que nous faisons.", "Une équipe passionnée à votre écoute.", "La qualité avant tout, depuis toujours.",
    "Venez nous rendre visite, vous ne serez pas déçus.", "Nous avons hâte de vous rencontrer.",
];

const CREUX_EN: &[&str] = &[
    "Welcome to our website!", "We are delighted to see you here.", "Do not hesitate to contact us for more information.",
    "Your satisfaction is our priority.", "Discover our world today.", "Thank you for visiting, see you soon!", "A passionate team at your service.",
    "Quality first, always.", "We look forward to meeting you.",
];

fn gabarits<'a>(liste: &'a [&'a str], test: bool) -> &'a [&'a str] {
    let coupe = liste.len() - RESERVES;
    if test { &liste[coupe..] } else { &liste[..coupe] }
}

fn remplir(g: &str, l: Langue, test: bool, a: &mut Alea) -> String {
    let mut s = g.to_string();
    for champ in ["client", "heure", "montant", "ville", "produit", "date", "quantite"] {
        let cle = format!("{{{champ}}}");
        while s.contains(&cle) {
            let v = valeur(champ, l, test, a);
            s = s.replacen(&cle, &v, 1);
        }
    }
    // Une phrase qui commence par un champ prend une majuscule (« la boulangerie… » → « La… »).
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

fn tirer_distincts<'a>(liste: &[&'a str], n: usize, a: &mut Alea) -> Vec<&'a str> {
    let mut v: Vec<&str> = liste.to_vec();
    for i in (1..v.len()).rev() {
        v.swap(i, (a.suivant() % (i as u64 + 1)) as usize);
    }
    v.truncate(n.min(v.len()));
    v
}

/// Une page d'essai.
pub fn generer_page(l: Langue, test: bool, a: &mut Alea) -> Page {
    let (cles, bruit, creux, presentations) = match l {
        Langue::Fr => (CLES_FR, BRUIT_FR, CREUX_FR, PRESENTATIONS_FR),
        Langue::En => (CLES_EN, BRUIT_EN, CREUX_EN, PRESENTATIONS_EN),
    };
    let titre = remplir(if l == Langue::Fr { "{client} — {ville}" } else { "{client} — {ville}" }, l, test, a);
    let n_cles = a.entre(3, 4) as usize;
    let mut milieu: Vec<Ligne> = tirer_distincts(gabarits(cles, test), n_cles, a)
        .into_iter()
        .map(|g| Ligne { texte: remplir(g, l, test, a), sorte: Sorte::Cle })
        .collect();
    let n_creux = a.entre(2, 3) as usize;
    milieu.extend(tirer_distincts(gabarits(creux, test), n_creux, a).into_iter().map(|g| Ligne { texte: g.to_string(), sorte: Sorte::Creux }));
    for i in (1..milieu.len()).rev() {
        milieu.swap(i, (a.suivant() % (i as u64 + 1)) as usize);
    }
    // La présentation ouvre le contenu, parfois après une phrase creuse (« Bienvenue ! »).
    let g = tirer_distincts(gabarits(presentations, test), 1, a)[0];
    let presentation = Ligne { texte: remplir(g, l, test, a), sorte: Sorte::Presentation };
    let place = if milieu.first().is_some_and(|x| x.sorte == Sorte::Creux) && a.reel() < 0.5 { 1 } else { 0 };
    milieu.insert(place, presentation);
    // Le bruit en haut (menus, cookies) et en bas (pied de page), parfois au milieu.
    let mut b = tirer_distincts(gabarits(bruit, test), a.entre(4, 8) as usize, a)
        .into_iter()
        .map(|g| Ligne { texte: g.to_string(), sorte: Sorte::Bruit })
        .collect::<Vec<_>>();
    let haut = b.len() / 2;
    let bas = b.split_off(haut);
    let mut lignes = b;
    for (i, ligne) in milieu.into_iter().enumerate() {
        lignes.push(ligne);
        if i == 1 && a.reel() < 0.3 {
            lignes.push(Ligne { texte: if l == Langue::Fr { "Lire aussi :".into() } else { "Read more:".into() }, sorte: Sorte::Bruit });
        }
    }
    lignes.extend(bas);
    Page { langue: l, titre, lignes }
}

/// `n` pages ; `part_anglais` d'entre elles en anglais.
pub fn generer_pages(n: usize, test: bool, graine: u64) -> Vec<Page> {
    let mut a = Alea::new(graine);
    (0..n).map(|_| {
        let l = if a.reel() < 0.3 { Langue::En } else { Langue::Fr };
        generer_page(l, test, &mut a)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_bien_formees() {
        let pages = generer_pages(50, false, 1);
        for p in &pages {
            let cles = p.cles();
            assert!((4..=5).contains(&cles.len()), "{p:?}");
            assert!(p.presentation().is_some());
            assert!(p.lignes.iter().any(|l| l.sorte == Sorte::Bruit));
            assert!(p.lignes.iter().any(|l| l.sorte == Sorte::Creux));
            assert!(!cles.iter().any(|c| c.contains('{')), "{cles:?}");
        }
        // Le test n'utilise que des gabarits réservés.
        let tests = generer_pages(50, true, 2);
        let cles_test: Vec<&str> = tests.iter().flat_map(|p| p.cles()).collect();
        assert!(cles_test.iter().all(|c| !c.starts_with("Le magasin sera fermé") && !c.starts_with("The shop will be closed")));
    }
}
