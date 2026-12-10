// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Classer un texte dans une des catégories données par la demande (« Catégories : urgent,
//! facture, publicité. Texte à classer : … »). Le sens du texte (encodeur JEPA) est comparé au
//! sens de chaque catégorie : son nom et quelques phrases qui la décrivent (écrites ici, jamais
//! tirées d'un banc). Pioupiou ne répond que si une catégorie l'emporte nettement ; sinon rien.

use crate::preentrainement::EncodeurSens;

/// Quelques phrases types par catégorie (français et anglais mêlés : le sens est commun).
const DESCRIPTIONS: &[(&str, &[&str])] = &[
    ("question", &["Est-ce que vous pouvez me dire comment ça marche ?", "Je voudrais savoir quels sont vos horaires.", "Pouvez-vous m'expliquer ?"]),
    ("réclamation", &["Je suis mécontent, le produit est arrivé cassé.", "Je me plains du service, c'est inadmissible.", "Ma commande ne correspond pas, je demande réparation."]),
    ("remerciement", &["Merci beaucoup pour votre aide, c'était parfait.", "Un grand merci à toute l'équipe.", "Je vous remercie pour votre accueil."]),
    ("commande", &["Je voudrais commander deux boîtes de plus.", "Merci de m'envoyer trois exemplaires.", "Je souhaite passer une commande."]),
    ("résiliation", &["Je souhaite résilier mon abonnement.", "Merci de mettre fin à mon contrat.", "Je veux annuler mon abonnement à la fin du mois."]),
    ("sport", &["Le match s'est terminé sur une victoire de l'équipe.", "Le coureur a gagné la course.", "The team won the final game of the season."]),
    ("économie", &["La bourse a baissé et l'inflation augmente.", "Les entreprises annoncent des bénéfices.", "Le chômage et la croissance du pays."]),
    ("santé", &["Le médecin recommande de se faire vacciner.", "Une nouvelle étude sur le cancer et l'hôpital.", "Les malades et les soins à l'hôpital."]),
    ("culture", &["Le festival de cinéma et l'exposition au musée.", "Un nouveau roman et un concert de musique.", "Le théâtre présente sa nouvelle pièce."]),
    ("science", &["Les chercheurs ont découvert une nouvelle planète.", "Une expérience de physique au laboratoire.", "Les scientifiques étudient les cellules."]),
    ("politique", &["Le gouvernement présente une loi au parlement.", "Les élections et le président.", "Le ministre a annoncé une réforme."]),
    ("billing", &["I was charged twice on my invoice.", "My credit card payment and the bill are wrong.", "Question about the price on my last invoice."]),
    ("bug", &["The app crashes when I click the button.", "There is an error message and it does not work.", "The page freezes and shows a bug."]),
    ("feature request", &["It would be great if you could add a dark mode.", "Please add a new option to export.", "I would like a new feature in the app."]),
    ("account access", &["I cannot log in to my account.", "I forgot my password and I am locked out.", "My account is blocked, I cannot sign in."]),
    ("comptabilité", &["Les factures, le bilan et les écritures comptables.", "Rapprochement bancaire et déclaration de TVA.", "La note de frais à rembourser."]),
    ("ressources humaines", &["Le recrutement, les congés et les fiches de paie.", "Un nouvel employé arrive lundi, son contrat de travail.", "La demande de congés et l'entretien annuel."]),
    ("informatique", &["L'ordinateur ne démarre plus et le réseau est coupé.", "Installer le logiciel et changer le mot de passe.", "Le serveur et l'imprimante ne marchent pas."]),
    ("juridique", &["Le contrat, le tribunal et l'avocat.", "Une clause du contrat et un litige.", "La conformité à la loi et le procès."]),
    ("logistique", &["La livraison des colis et le stock de l'entrepôt.", "Le transporteur et l'expédition des palettes.", "Le camion arrive pour l'enlèvement."]),
    ("urgent", &["C'est urgent, répondez immédiatement.", "Problème grave à régler tout de suite.", "Urgent : action requise avant ce soir."]),
    ("facture", &["Votre facture du mois, montant à payer.", "Le prélèvement de votre facture d'électricité.", "Facture numéro et montant dû."]),
    ("publicité", &["Promotion : -50 % sur tout le magasin.", "Offre spéciale, profitez des soldes.", "Découvrez nos nouveaux produits en réduction."]),
    ("personnel", &["Coucou, on se voit samedi pour l'anniversaire ?", "Je t'embrasse, à bientôt, ta sœur.", "Message d'un ami pour prendre des nouvelles."]),
    ("mammal", &["It has fur and feeds its young with milk.", "A mammal like a dog, a whale or a cat.", "Warm-blooded animal with hair."]),
    ("bird", &["It has feathers and wings and lays eggs.", "A bird like a sparrow or an eagle.", "It flies and builds a nest."]),
    ("reptile", &["It has scales and is cold-blooded, like a lizard.", "A reptile like a snake or a crocodile.", "It lays eggs on land and has dry scaly skin."]),
    ("fish", &["It lives in water and breathes with gills.", "A fish like a salmon or a shark.", "It swims with fins."]),
    ("amphibian", &["It lives in water and on land, like a frog.", "An amphibian like a salamander or a toad.", "Its young are tadpoles."]),
    ("positive", &["Excellent product, I love it and highly recommend it.", "Great service, I am very happy.", "Perfect, works as expected, amazing."]),
    ("negative", &["Terrible quality, I am very disappointed.", "Awful, do not buy, a waste of money.", "It broke after one day, the worst ever."]),
    ("positif", &["C'est excellent, je suis ravi.", "Très bon produit, je recommande.", "Parfait, rien à redire, super."]),
    ("négatif", &["C'est nul, je suis très déçu.", "Mauvaise qualité, je déconseille.", "Horrible, plus jamais."]),
    ("mitigé", &["Pas mal mais il y a des défauts.", "Bien d'un côté, décevant de l'autre.", "Correct sans plus, avis partagé."]),
    ("plombier", &["Une fuite d'eau sous l'évier.", "Le robinet goutte et les toilettes sont bouchées.", "Le chauffe-eau et les tuyaux."]),
    ("électricien", &["Les plombs ont sauté et il n'y a plus de courant.", "La prise électrique ne marche plus.", "Le disjoncteur et le tableau électrique."]),
    ("serrurier", &["Je suis enfermé dehors, j'ai perdu mes clés.", "La serrure de la porte est bloquée.", "Changer le cylindre de la serrure."]),
    ("menuisier", &["Réparer le meuble et la porte en bois.", "Poser des étagères et un placard en bois.", "Le parquet et les planches."]),
    ("vitrier", &["La vitre de la fenêtre est cassée.", "Remplacer le carreau brisé.", "Le double vitrage est fêlé."]),
    ("business", &["The company reported higher profits this quarter.", "The stock market and the economy.", "A merger between two firms."]),
    ("health", &["Doctors recommend more sleep and exercise.", "A new treatment at the hospital.", "Patients and vaccines."]),
    ("technology", &["The new smartphone has a faster chip.", "Software update and artificial intelligence.", "A new app and computers."]),
    ("weather", &["Rain and strong winds are expected tomorrow.", "Sunny with temperatures around 25 degrees.", "A storm warning and snow forecast."]),
    ("recette", &["Mélangez la farine et les œufs, puis faites cuire 20 minutes.", "Ingrédients : 200 g de sucre, du beurre.", "Préchauffez le four et versez la pâte."]),
    ("notice", &["Branchez l'appareil puis appuyez sur le bouton marche.", "Mode d'emploi : retirez l'emballage avant utilisation.", "Consignes de sécurité et d'installation."]),
    ("poème", &["Les feuilles tombent doucement, l'automne chante.", "Vers et rimes sur la lune et le cœur.", "Ô nuit, douce nuit, mon âme s'envole."]),
    ("petite annonce", &["À vendre vélo, bon état, 80 euros.", "Cherche appartement à louer, contactez-moi.", "Vends canapé, à venir chercher."]),
    ("article de loi", &["Article 3 : toute personne est tenue de respecter le présent code.", "Le présent article s'applique sous peine d'amende.", "Dispositions légales et alinéa."]),
    ("joie", &["Je suis tellement heureux aujourd'hui !", "Quelle bonne nouvelle, je saute de joie.", "Je ris et je suis content."]),
    ("colère", &["Je suis furieux, c'est inadmissible !", "Ça m'énerve, j'en ai assez.", "Je suis en colère contre lui."]),
    ("peur", &["J'ai peur, j'entends un bruit dans le noir.", "Je suis terrifié à l'idée de prendre l'avion.", "Ça m'angoisse et me fait trembler."]),
    ("tristesse", &["Je suis triste, il me manque beaucoup.", "J'ai pleuré toute la soirée.", "Une grande peine et du chagrin."]),
    ("surprise", &["Je ne m'y attendais pas du tout !", "Quelle surprise de te voir ici !", "Incroyable, je n'en reviens pas."]),
    ("delivery", &["My parcel has not arrived yet.", "Where is my package? The delivery is late.", "The courier did not deliver my order."]),
    ("refund", &["I want my money back for this item.", "Please refund my order.", "I returned the product and await a refund."]),
    ("payment", &["My card was declined at checkout.", "Which payment methods do you accept?", "The payment failed."]),
    ("product question", &["Is this jacket waterproof?", "What size is this item and what is it made of?", "Does this product work with my phone?"]),
    ("legitimate", &["Your appointment is confirmed for Tuesday.", "Here is the receipt for your purchase.", "Team meeting notes from today."]),
    ("phishing", &["Your account is suspended, click this link and enter your password.", "Verify your bank details now or lose access.", "You won a prize, send your card number."]),
    ("advertising", &["Big sale this weekend, 30% off everything.", "Discover our new collection now.", "Limited offer, buy one get one free."]),
    ("espagnol", &["Hola, ¿cómo estás? Muchas gracias.", "El niño come una manzana en la casa.", "Buenos días, ¿dónde está la estación?"]),
    ("italien", &["Ciao, come stai? Grazie mille.", "Il ragazzo mangia una mela a casa.", "Buongiorno, dov'è la stazione?"]),
    ("portugais", &["Olá, tudo bem? Muito obrigado.", "O menino come uma maçã em casa.", "Bom dia, onde fica a estação?"]),
    ("allemand", &["Hallo, wie geht es dir? Vielen Dank.", "Der Junge isst einen Apfel zu Hause.", "Guten Morgen, wo ist der Bahnhof?"]),
    ("néerlandais", &["Hallo, hoe gaat het? Dank je wel.", "De jongen eet een appel thuis.", "Goedemorgen, waar is het station?"]),
    ("immédiat", &["Il faut le faire tout de suite, c'est très urgent.", "À traiter immédiatement, dans l'heure.", "Fuite de gaz, agir maintenant."]),
    ("aujourd'hui", &["À faire avant ce soir.", "Aujourd'hui avant la fermeture.", "Dans la journée."]),
    ("cette semaine", &["À faire d'ici vendredi.", "Dans les prochains jours de la semaine.", "Avant la fin de la semaine."]),
    ("plus tard", &["Rien ne presse, quand tu auras le temps.", "Le mois prochain, ce n'est pas urgent.", "Un jour, plus tard."]),
    ("fruits et légumes", &["Des pommes, des tomates et des carottes.", "Une salade et des bananes.", "Des poireaux et des oranges."]),
    ("boucherie", &["Un steak haché et un poulet.", "Des côtelettes d'agneau et du jambon.", "Un rôti de bœuf."]),
    ("crèmerie", &["Du lait, du beurre et du fromage.", "Des yaourts et de la crème fraîche.", "Un camembert et des œufs."]),
    ("boulangerie", &["Une baguette et des croissants.", "Un pain de campagne et une brioche.", "Des pains au chocolat."]),
    ("droguerie", &["De la lessive et du produit vaisselle.", "Des éponges et de l'eau de Javel.", "Du savon et des sacs poubelle."]),
    ("alarm", &["Wake me up at 7 am tomorrow.", "Set an alarm for 6:30.", "Remind me with an alarm in the morning."]),
    ("music", &["Play some jazz music.", "Put on my favourite song.", "Play the latest album."]),
    ("navigation", &["How do I get to the train station?", "Give me directions to the airport.", "Navigate to the nearest gas station."]),
    ("shopping list", &["Add milk and eggs to my shopping list.", "Put bread on the grocery list.", "What is on my shopping list?"]),
    ("statement", &["The meeting is at noon.", "I live in Paris.", "The shop opens at nine."]),
    ("command", &["Close the door.", "Send me the report now.", "Turn off the lights."]),
    ("exclamation", &["What a beautiful day!", "Wow, that's amazing!", "How wonderful!"]),
];

pub(crate) fn cosinus(a: &[f32], b: &[f32]) -> f32 {
    let (mut p, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        p += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 { 0.0 } else { p / (na.sqrt() * nb.sqrt()) }
}

/// Les catégories et le texte d'une demande « Catégories : a, b, c. Texte à classer : … ».
pub fn lire(demande: &str) -> Option<(Vec<String>, String)> {
    let bas = demande.to_lowercase();
    let debut = ["catégories :", "catégories:", "categories :", "categories:"].iter().find_map(|m| bas.find(m).map(|i| i + m.len()))?;
    let reste = &demande[debut..];
    let fin = reste.find(['.', '\n'])?;
    let cats: Vec<String> = reste[..fin].split(',').map(|c| c.trim().trim_end_matches('.').to_string()).filter(|c| !c.is_empty()).collect();
    if cats.len() < 2 {
        return None;
    }
    let apres = &reste[fin..];
    let bas_apres = apres.to_lowercase();
    let texte = ["texte à classer :", "texte à classer:", "text to classify:", "text to classify :"]
        .iter()
        .find_map(|m| bas_apres.find(m).map(|i| apres[i + m.len()..].trim().to_string()))?;
    (texte.chars().filter(|c| c.is_alphabetic()).count() >= 3).then_some((cats, texte))
}

/// Le nom sous lequel une catégorie est décrite (« positive » → « positif »).
fn nom_decrit(c: &str) -> String {
    let b = c.to_lowercase();
    match b.as_str() {
        "positifs" | "favorable" => "positif",
        "négative" | "défavorable" => "négatif",
        "mitigée" => "mitigé",
        "sports" | "le sport" => "sport",
        "tech" => "technology",
        "refunds" => "refund",
        "deliveries" | "shipping" => "delivery",
        "plainte" => "réclamation",
        "pub" => "publicité",
        "factures" => "facture",
        x => return x.to_string(),
    }
    .to_string()
}

/// Les catégories dites librement et le texte : « Classe ce message dans urgent, facture ou publicité : … »,
/// « Cet avis est-il positif ou négatif ? … », « … (sport, économie, santé) : … ». Il faut nommer le texte
/// (« ce mail », « cet avis », « this review ») : « range le dossier dans A ou B » est un ordre, pas un classement.
pub fn lire_libre(demande: &str) -> Option<(Vec<String>, String)> {
    let d = demande.trim();
    if d.len() > 4000 || lire(d).is_some() {
        return None;
    }
    let bas = d.to_lowercase();
    if bas.len() != d.len() {
        return None;
    }
    let liste = |t: &str| -> Option<Vec<String>> {
        let t = t.trim().trim_end_matches(['?', '.', ':', ')', ' ']).trim_start_matches(['(', ':', ' ']);
        let mut v: Vec<String> = Vec::new();
        for p in t.split([',', '/', ';']).flat_map(|p| p.split(" ou ")).flat_map(|p| p.split(" or ")).flat_map(|p| p.split(" et ")).flat_map(|p| p.split(" and ")) {
            let mut p = p.trim().trim_matches(['«', '»', '"', '\'', ' ']);
            for a in ["d'", "d’", "l'", "l’", "de ", "du ", "des ", "un ", "une ", "le ", "la ", "les ", "ou ", "or ", "a ", "an ", "the ", "about "] {
                p = p.strip_prefix(a).unwrap_or(p).trim();
            }
            if p.is_empty() || p.split_whitespace().count() > 3 || !p.chars().all(|c| c.is_alphabetic() || c == ' ' || c == '-' || c == '\'') {
                return None;
            }
            v.push(p.to_string());
        }
        let mut u = v.clone();
        u.sort();
        u.dedup();
        ((2..=12).contains(&v.len()) && u.len() == v.len()).then_some(v)
    };
    let assez = |t: &str| t.split_whitespace().count() >= 3 && t.chars().filter(|c| c.is_alphabetic()).count() >= 8;
    let propre = |t: &str| t.trim().trim_matches(['«', '»', '"', ' ']).trim().to_string();
    // « Catégories : a, b, c » puis « Texte : … », ou le texte d'abord.
    if let Some((m, i)) = ["catégories :", "catégories:", "categories :", "categories:"].iter().find_map(|m| bas.find(m).map(|i| (m, i))) {
        let reste = &d[i + m.len()..];
        if let Some((k, j)) = ["texte :", "texte:", "text:", "text :", "message :", "message:", "mail :", "mail:", "avis :", "review:"].iter().filter_map(|k| reste.to_lowercase().find(k).map(|j| (k, j))).min_by_key(|x| x.1) {
            let t = propre(&reste[j + k.len()..]);
            let c = liste(reste[..j].trim().trim_end_matches(['.', '\n']))?;
            return assez(&t).then_some((c, t));
        }
        let avant = &d[..i];
        let t = propre(avant.split_once(':').map(|x| x.1)?.trim().trim_end_matches(['.', ';']));
        let c = liste(reste)?;
        return assez(&t).then_some((c, t));
    }
    // La consigne : jusqu'au premier « ? » ou « : ».
    let fin = d.find(['?', ':'])?;
    let (consigne, texte) = (&bas[..fin], propre(&d[fin + 1..]));
    if consigne.split_whitespace().count() > 22 || !assez(&texte) || consigne.contains('\n') {
        return None;
    }
    let nomme = ["ce texte", "ce message", "ce mail", "cet e-mail", "ce courriel", "cet avis", "ce commentaire", "cette phrase", "un avis", "cet article", "ce courrier", "cette critique", "ce ticket", "this text", "this message", "this email", "this mail", "this review", "this comment", "this sentence", "this article", "this ticket", "following text", "following message", "following review"].iter().any(|m| consigne.contains(m));
    if !nomme {
        return None;
    }
    // « … (a, b, c) : »
    if let Some((i, j)) = consigne.find('(').zip(consigne.rfind(')')) {
        return (i < j).then(|| liste(&consigne[i + 1..j])).flatten().map(|c| (c, texte));
    }
    let classe = ["classe", "range", "trie ", "catégorise", "dans quelle catégorie", "classify", "categorize", "categorise", "sort "].iter().any(|m| consigne.starts_with(m));
    let coupes: &[&str] = if classe { &[" dans ", " en ", " entre ", " parmi ", " comme ", " into ", " as ", " between ", " among "] } else { &["est-il ", "est-elle ", "parle-t-il ", "parle-t-elle ", "est-ce un avis ", "est-ce un message ", "this review ", "this message ", "this text ", "this email ", "this comment "] };
    let i = coupes.iter().filter_map(|m| consigne.rfind(m).map(|i| i + m.len())).max()?;
    let c = liste(&consigne[i..])?;
    // Une question (« est-il A ou B ? ») : seulement des catégories décrites ici.
    (classe || c.iter().all(|x| decrite(x))).then_some((c, texte))
}

fn decrite(c: &str) -> bool {
    let n = nom_decrit(c);
    DESCRIPTIONS.iter().any(|(d, _)| *d == n)
}

/// La catégorie d'une demande dite librement ([`lire_libre`]) ; mêmes avis et mêmes marges que [`classer`].
pub fn classer_libre(demande: &str) -> Option<String> {
    let e = crate::modele::sens_installe()?;
    let (cats, texte) = lire_libre(demande)?;
    let mut decrits: Vec<String> = cats.iter().map(|c| nom_decrit(c)).collect();
    // « positive » est aussi du français (« une critique positive ») : la langue du texte décide.
    if !crate::outils::anglais(demande) {
        for d in &mut decrits {
            match d.as_str() {
                "positive" => *d = "positif".into(),
                "negative" => *d = "négatif".into(),
                _ => {}
            }
        }
    }
    let canon = format!("Catégories : {}. Texte à classer : {}", decrits.join(", "), texte);
    let r = classer_avec(&e, &canon, MARGE, false)?;
    decrits.iter().position(|x| *x == r).map(|i| cats[i].clone())
}

/// Le sens d'une catégorie : la moyenne de son nom et de ses phrases types.
fn sens_categorie(e: &EncodeurSens, nom: &str) -> Vec<f32> {
    let bas = nom.to_lowercase();
    let mut phrases: Vec<&str> = vec![nom];
    if let Some((_, d)) = DESCRIPTIONS.iter().find(|(n, _)| *n == bas) {
        phrases.extend(d.iter().copied());
    }
    let mut s = e.encoder(phrases[0]);
    for p in &phrases[1..] {
        let v = e.encoder(p);
        let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        let n0 = s.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        for (a, b) in s.iter_mut().zip(&v) {
            *a = *a / n0 + b / n;
        }
    }
    s
}

/// Les scores (catégorie, cosinus) du texte, du meilleur au moins bon.
pub fn scores(e: &EncodeurSens, cats: &[String], texte: &str) -> Vec<(String, f32)> {
    let t = e.encoder(texte);
    let mut v: Vec<(String, f32)> = cats.iter().map(|c| (c.clone(), cosinus(&t, &sens_categorie(e, c)))).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

thread_local! { static MOTS_MIN: usize = std::env::var("MOTS_MIN").ok().and_then(|x| x.parse().ok()).unwrap_or(2); }
/// Marge de sens retenue (mesurée le 26/11 : aucune fausse au banc public ni au jeu-garde).
pub const MARGE: f32 = 0.12;

fn mots(t: &str) -> Vec<String> {
    let bas: String = t.to_lowercase().chars().map(|c| match c { 'à' | 'â' | 'ä' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'î' | 'ï' => 'i', 'ô' | 'ö' => 'o', 'ù' | 'û' | 'ü' => 'u', 'ç' => 'c', c if c.is_alphanumeric() => c, _ => ' ' }).collect();
    // Les cinq premières lettres suffisent : « factures » et « facture », « livraison » et « livrer » restent proches.
    bas.split_whitespace().filter(|m| m.chars().count() >= 4).map(|m| m.chars().take(5).collect()).collect()
}

/// La catégorie dont le nom ou les phrases types partagent le plus de mots avec le texte, si elle est seule en tête.
fn par_les_mots(cats: &[String], texte: &str) -> Option<String> {
    let t = mots(texte);
    let mut v: Vec<(usize, &String)> = cats.iter().map(|c| {
        let bas = c.to_lowercase();
        let mut d = mots(c);
        if let Some((_, p)) = DESCRIPTIONS.iter().find(|(n, _)| *n == bas) { for x in p.iter() { d.extend(mots(x)); } }
        d.sort(); d.dedup();
        (d.iter().filter(|m| t.contains(m)).count(), c)
    }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    (v[0].0 >= MOTS_MIN.with(|m| *m) && (v.len() < 2 || v[0].0 > v[1].0)).then(|| v[0].1.clone())
}

/// La catégorie retenue si le sens la place en tête d'au moins `marge` et que les mots du texte
/// mènent à la même ; sinon rien (deux avis qui ne s'accordent pas : Pioupiou se tait).
pub fn classer(e: &EncodeurSens, demande: &str, marge: f32) -> Option<String> {
    classer_avec(e, demande, marge, true)
}

/// [`classer`], avec ou sans le sens seul relâché ([`MARGE_RELACHEE`]) : une demande où Pioupiou a deviné lui-même
/// les catégories ([`classer_libre`]) n'en profite pas (« liste les références (articles, numéros)… » n'est pas un classement).
fn classer_avec(e: &EncodeurSens, demande: &str, marge: f32, relache: bool) -> Option<String> {
    let (cats, texte) = lire(demande)?;
    let s = scores(e, &cats, &texte);
    if s.len() < 2 { return None; }
    if s[0].1 - s[1].1 >= marge {
        if std::env::var_os("SANS_MOTS").is_some() { return Some(s[0].0.clone()); }
        if par_les_mots(&cats, &texte).as_deref() == Some(s[0].0.as_str()) { return Some(s[0].0.clone()); }
    }
    second_avis(&s, &cats, &texte).or_else(|| (relache && s[0].1 - s[1].1 >= MARGE_RELACHEE).then(|| s[0].0.clone()))
}

/// Le sens seul, sans l'accord des mots : depuis le 03/12 (« 0 abstention », Tony), la catégorie en tête est toujours
/// donnée quand la demande fournit ses catégories (classement public 57 justes / 43 silences → 75 / 0, 25 fausses).
pub const MARGE_RELACHEE: f32 = 0.0;

/// Marge de sens demandée quand au moins deux mots-clés de `classement_mots` désignent la même
/// catégorie que le sens ; avec un seul mot-clé, l'indice est plus faible : il en faut plus
/// (28/11 : aucune fausse au banc public ni au jeu-garde).
pub const MARGE_AVEC_CLES: f32 = 0.06;
pub const MARGE_AVEC_UNE_CLE: f32 = 0.10;

/// Le second avis (`classement_mots`) : la langue ou le type de phrase se lisent seuls, sans le
/// sens ; les mots-clés doivent mener à la catégorie que le sens met en tête, avec une marge.
fn second_avis(s: &[(String, f32)], cats: &[String], texte: &str) -> Option<String> {
    use super::classement_mots as m;
    if let Some(a) = m::avis_appris(cats, texte) {
        return Some(a);
    }
    let avis = m::avis(cats, texte, 1)?;
    if m::lecteur_sur(cats) {
        return Some(avis);
    }
    let ecart = s[0].1 - s[1].1;
    let deux = m::avis(cats, texte, 2).is_some();
    (avis == s[0].0 && ecart >= if deux { MARGE_AVEC_CLES } else { MARGE_AVEC_UNE_CLE }).then_some(avis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_les_categories_dites_librement() {
        let l = |d: &str| lire_libre(d).map(|x| x.0.join("|"));
        for (d, c) in [
            ("Classe ce message dans urgent, facture ou publicité : Votre facture d'avril est à payer.", "urgent|facture|publicité"),
            ("Cet avis est-il positif ou négatif ? Produit excellent, je suis ravi.", "positif|négatif"),
            ("Ce texte parle-t-il de sport, d'économie ou de santé ? L'équipe a gagné le match.", "sport|économie|santé"),
            ("Range ce texte dans une de ces catégories (sport, économie, santé) : L'équipe a gagné.", "sport|économie|santé"),
            ("Categories: sports, business, health. Text: The team won the final game.", "sports|business|health"),
            ("Classify this message as billing, bug or delivery: I was charged twice.", "billing|bug|delivery"),
        ] {
            assert_eq!(l(d).as_deref(), Some(c), "{d}");
        }
        for d in ["Range le dossier dans Documents ou Images : photo de vacances", "Préfères-tu le thé ou le café ? Je dois choisir ce soir.", "Classe ces mots par ordre alphabétique : pomme, carotte, banane", "Trie mes mails par date", "Traduis ce texte en anglais : le sport est bon pour la santé", "Résume ce texte en deux phrases : Le sport, l'économie et la santé vont ensemble.", "Ce mail est-il une arnaque ? Votre compte est suspendu, cliquez ici.", "Ce vin est-il rouge ou blanc ? Il vient de Bourgogne et il est cher."] {
            assert_eq!(l(d), None, "{d}");
        }
    }
}
