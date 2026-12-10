// © 2026 Tony dev web. Licence PolyForm Noncommercial 1.0.0 (voir LICENSE).
//! Second avis pour le classement : les mots-clés de chaque catégorie (écrits ici, de culture
//! générale, jamais tirés d'un banc), et deux lecteurs sûrs : la langue d'un texte (mots outils)
//! et le type d'une phrase (ponctuation, premier mot). Il ne tranche que si toutes les catégories
//! proposées lui sont connues et qu'une seule est vue dans le texte ; sinon il se tait.

/// Mots-clés par catégorie, sans accents, en minuscules. Un mot-clé d'un seul mot est un début
/// de mot (« factur » lit « facture », « factures ») ; avec une espace, c'est une suite exacte.
const MOTS: &[(&str, &[&str])] = &[
    // Courrier
    ("urgent", &["urgent", "urgence", "immediat", "tout de suite", "au plus vite", "des que possible", "asap", "critique", "alerte", "sans delai", "imperativ", "emergency", "right away"]),
    ("facture", &["factur", "montant", "preleve", "prelevement", "echeance", "a payer", "reglement", "ttc", "solde du", "invoice", "avis d'echeance"]),
    ("publicite", &["promo", "soldes", "reduction", "remise", "offre speciale", "profitez", "decouvrez", "gratuit", "exclusi", "-50", "-30", "-20", "-40", "-70", "code promo", "nouvelle collection", "black friday", "abonnez", "newsletter"]),
    ("personnel", &["coucou", "bisou", "bises", "je t'embrasse", "anniversaire", "maman", "papa", "mamie", "papi", "ta soeur", "ton frere", "les enfants", "tu viens", "on se voit", "des nouvelles", "salut toi"]),
    // Avis
    ("positive", &["excellent", "love it", "highly recommend", "amazing", "very happy", "great product", "great service", "works perfectly", "wonderful", "fantastic"]),
    ("negative", &["terrible", "awful", "disappoint", "do not buy", "don't buy", "waste of", "worst", "never again", "horrible", "poor quality", "stopped working", "broke after"]),
    ("positif", &["excellent", "parfait", "ravi", "genial", "super=", "je recommande", "adore", "magnifique", "impeccable", "tres bon", "tres bien", "top", "merveill", "satisfait", "bravo"]),
    ("negatif", &["nul", "decu", "deception", "horrible", "mauvais", "a fuir", "deconseille", "catastroph", "inadmissible", "honte", "plus jamais", "arnaque", "lamentable", "pire"]),
    ("mitige", &["mais", "cependant", "pourtant", "sans plus", "mitige", "moyen", "correct", "pas mal", "dommage", "en revanche", "par contre", "bof"]),
    // Service client (fr)
    ("question", &["est-ce que", "pourriez-vous", "pouvez-vous", "savoir si", "je me demande", "comment faire", "quels sont", "quelle est", "quel est", "combien", "ou se trouve", "renseignement", "information"]),
    ("reclamation", &["reclam", "mecontent", "inadmissible", "plainte", "je me plains", "toujours pas", "abime", "casse", "defectu", "en retard", "rembours", "pas recu", "inacceptable", "litige", "erreur"]),
    ("remerciement", &["merci", "remerci", "reconnaissan", "gratitude", "bravo"]),
    ("commande", &["commander", "je commande", "passer commande", "passer une commande", "exemplaires", "je souhaiterais recevoir", "envoyez-moi", "bon de commande", "ajouter a ma commande"]),
    ("resiliation", &["resili", "mettre fin", "annuler mon abonnement", "arreter mon abonnement", "fin de mon contrat", "desabonn", "clotur", "preavis"]),
    // Presse (fr)
    ("sport", &["match", "equipe", "victoire", "championnat", "joueur", "entraineur", "but", "buts", "tournoi", "coupe du monde", "medaille", "jeux olympiques", "football", "rugby", "tennis", "cyclis", "course", "marathon", "team", "player", "coach", "league", "tournament", "goal", "olympic", "champion"]),
    ("economie", &["bourse", "inflation", "croissance", "chomage", "entreprise", "benefice", "chiffre d'affaires", "banque centrale", "taux d'interet", "pib", "investiss", "exportation", "salaires"]),
    ("sante", &["medecin", "hopita", "malad", "vaccin", "patient", "soins", "traitement", "virus", "epidemi", "cancer", "sante", "infirmi", "medicament", "chirurg"]),
    ("culture", &["festival", "musee", "exposition", "cinema", "film", "roman", "concert", "theatre", "artiste", "album", "litterai", "peintre", "opera", "spectacle"]),
    ("science", &["chercheur", "scientifi", "decouvert", "etude", "laboratoire", "physique", "biolog", "astronom", "planete", "telescope", "molecule", "cellule", "experience", "genetique"]),
    ("politique", &["gouvernement", "ministre", "parlement", "assemblee", "senat", "election", "president", "depute", "loi", "projet de loi", "reforme", "vote", "parti=", "partis=", "opposition"]),
    // Support (en)
    ("billing", &["invoice", "charged", "charge", "billing", "bill=", "bills=", "refund", "subscription fee", "overcharg", "price", "receipt", "payment"]),
    ("bug", &["crash", "error", "bug", "broken", "freez", "does not work", "doesn't work", "not working", "glitch", "stuck", "fails", "blank screen"]),
    ("feature request", &["would be great", "would be nice", "please add", "could you add", "feature", "it would help", "suggestion", "wish", "option to", "ability to"]),
    ("account access", &["log in", "login", "sign in", "password", "locked out", "two-factor", "2fa", "verification code", "reset link", "username", "account is locked", "can't access my account", "cannot access my account"]),
    // Services d'entreprise (fr)
    ("comptabilite", &["comptab", "bilan", "ecriture", "tva", "note de frais", "rapprochement", "grand livre", "factur", "expert-comptable", "budget", "tresorerie", "cloture des comptes"]),
    ("ressources humaines", &["recrut", "conge", "fiche de paie", "bulletin de paie", "salarie", "embauche", "entretien annuel", "contrat de travail", "mutuelle", "formation", "candidat", "arret maladie", "teletravail"]),
    ("informatique", &["ordinateur", "logiciel", "mot de passe", "reseau", "serveur", "imprimante", "wifi", "messagerie", "ecran", "clavier", "vpn", "mise a jour", "bug", "sauvegarde", "virus"]),
    ("juridique", &["contrat", "clause", "avocat", "tribunal", "litige", "juridique", "conformite", "rgpd", "mise en demeure", "contentieux", "propriete intellectuelle", "statuts"]),
    ("logistique", &["livraison", "colis", "stock", "entrepot", "transporteur", "expedition", "palette", "camion", "inventaire", "reception des marchandises", "quai", "approvisionnement"]),
    // Types de textes (fr)
    ("recette", &["ingredient", "farine", "four=", "prechauff", "melang", "cuire", "cuisson", "sucre", "beurre", "oeufs", "pincee", "fouett", "casserole", "poele"]),
    ("notice", &["mode d'emploi", "appuyez", "branchez", "bouton", "appareil", "installation", "avant utilisation", "consignes de securite", "mettre sous tension", "notice", "deballez", "tournez"]),
    ("poeme", &["o", "mon ame", "mon coeur", "doucement", "reve=", "reves=", "etoile", "lune", "ciel", "soupir", "vers=", "printemps", "automne"]),
    ("petite annonce", &["a vendre", "vends", "cherche", "a louer", "bon etat", "contactez", "prix a debattre", "tel", "euros a debattre", "loue", "urgent vends", ]),
    ("article de loi", &["article", "alinea", "present code", "est puni", "dispositions", "decret", "en application", "sous peine", "legislat", "il est interdit", "conformement"]),
    // Émotions (fr)
    ("joie", &["heureu", "joie", "content=", "contente=", "ravi", "genial", "bonne nouvelle", "je saute", "trop bien", "rire", "rigol", "enchante"]),
    ("colere", &["furieu", "colere", "enerv", "j'en ai assez", "marre", "inadmissible", "rage", "scandaleu", "exaspere", "insupportable"]),
    ("peur", &["peur", "terrifi", "angoiss", "effray", "trembl", "panique", "frayeur", "inquiet", "crains", "cauchemar"]),
    ("tristesse", &["triste", "chagrin", "pleur", "larmes", "me manque", "deprim", "malheureu", "seul=", "seule=", "deuil"]),
    ("surprise", &["surpris", "je ne m'y attendais", "incroyable", "n'en reviens pas", "stupefait", "quelle surprise", "inattendu", "etonn", "pas possible"]),
    // Urgence d'une tâche (fr)
    ("immediat", &["tout de suite", "immediat", "maintenant", "sur-le-champ", "dans l'heure", "sans attendre", "fuite de gaz", "incendie", "au plus vite"]),
    ("aujourd'hui", &["aujourd'hui", "ce soir", "avant ce soir", "dans la journee", "cet apres-midi", "ce matin", "avant midi", "avant la fermeture"]),
    ("cette semaine", &["cette semaine", "d'ici vendredi", "avant vendredi", "avant la fin de la semaine", "dans les prochains jours", "d'ici jeudi", "d'ici mercredi", "avant le week-end"]),
    ("plus tard", &["rien ne presse", "pas urgent", "plus tard", "quand tu auras le temps", "quand vous aurez le temps", "le mois prochain", "un de ces jours", "a l'occasion", "l'annee prochaine"]),
    // Artisans (fr)
    ("plombier", &["fuite", "robinet", "evier", "tuyau", "canalisation", "chauffe-eau", "toilettes", "wc", "lavabo", "douche", "baignoire", "degat des eaux", "bouche=", "bouches=", "bouchee=", "bouchees="]),
    ("electricien", &["electri", "prise", "plus de courant", "disjoncteur", "plombs", "tableau electrique", "interrupteur", "ampoule", "court-circuit", "panne de courant", "fusible"]),
    ("serrurier", &["serrure", "cle", "cles", "enferme dehors", "porte claquee", "verrou", "cylindre", "blindee", "effraction", "badge"]),
    ("menuisier", &["bois=", "meuble", "placard", "etagere", "parquet", "planche", "porte en bois", "escalier", "charniere", "tiroir", "volet", "chene"]),
    ("vitrier", &["vitre", "carreau", "verre", "vitrage", "fenetre", "baie vitree", "fele", "brise", "vitrine", "miroir"]),
    // Presse (en)
    ("business", &["company", "profit", "revenue", "shares", "stock market", "investor", "merger", "acquisition", "quarter", "ceo", "earnings", "startup", "economy", "market"]),
    ("health", &["doctor", "hospital", "patient", "vaccine", "disease", "treatment", "health", "medic", "nurse", "symptom", "virus", "therapy", "diet", "sleep"]),
    ("technology", &["smartphone", "software", "app", "computer", "chip", "artificial intelligence", "ai", "robot", "internet", "laptop", "update", "device", "tech", "algorithm"]),
    ("weather", &["rain", "wind=", "winds=", "windy", "storm", "sunny", "snow", "temperature", "forecast", "degrees", "cloudy", "thunder", "heatwave", "frost", "showers", "fog"]),
    // Commandes en ligne (en)
    ("delivery", &["parcel", "package", "delivery", "deliver", "courier", "tracking", "shipped", "shipping", "arrived", "not arrived", "wrong address", "dispatch"]),
    ("refund", &["refund", "money back", "reimburs", "return the item", "returned", "send it back", "credit back"]),
    ("payment", &["card was declined", "declined", "payment", "pay with", "paypal", "checkout", "credit card", "debit card", "charged twice", "transaction", "installment"]),
    ("product question", &["is this", "does this", "does it", "what size", "made of", "compatible", "dimensions", "waterproof", "how long does the battery", "which colour", "which color", "material"]),
    // Animaux (en)
    ("mammal", &["fur", "milk", "mammal", "whale", "dolphin", "bat", "dog", "cat", "horse", "cow", "elephant", "lion", "tiger", "bear", "monkey", "rabbit", "mouse", "hair", "warm-blooded"]),
    ("bird", &["feather", "wing", "beak", "nest", "bird", "eagle", "sparrow", "owl", "penguin", "parrot", "pigeon", "ostrich", "hawk", "swan", "duck"]),
    ("reptile", &["scale", "reptile", "lizard", "snake", "crocodile", "alligator", "turtle", "tortoise", "iguana", "gecko", "cobra", "python", "chameleon", "cold-blooded"]),
    ("fish", &["gill", "fin", "fish", "salmon", "shark", "trout", "tuna", "cod", "carp", "goldfish", "swims", "eel"]),
    ("amphibian", &["amphibian", "frog", "toad", "salamander", "newt", "tadpole", "axolotl", "moist skin", "metamorphos"]),
    // Courriels (en)
    ("legitimate", &["confirmed", "receipt", "meeting", "agenda", "attached", "minutes", "appointment", "reminder", "schedule", "thanks for", "your order has"]),
    ("phishing", &["verify your", "click here", "click this link", "suspended", "unusual activity", "enter your password", "confirm your details", "bank details", "urgent action", "won a prize", "you have won", "gift card", "within 24 hours", "account will be closed", "card number"]),
    ("advertising", &["sale=", "sales=", "% off", "discount", "offer", "deal", "shop now", "buy one", "free shipping", "new collection", "limited time", "promo", "coupon", "subscribe"]),
];

fn sans_accents(t: &str) -> String {
    t.to_lowercase()
        .replace('œ', "oe")
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'œ' => 'o',
            '’' => '\'',
            c => c,
        })
        .collect::<String>()
}

/// Le texte normalisé, entouré d'espaces, ponctuation remplacée par des espaces (sauf ' - %).
fn normal(t: &str) -> String {
    let s: String = sans_accents(t).chars().map(|c| if c.is_alphanumeric() || c == '\'' || c == '-' || c == '%' { c } else { ' ' }).collect();
    format!(" {} ", s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Combien de mots-clés distincts de la liste sont dans le texte normalisé.
fn touches(n: &str, cles: &[&str]) -> usize {
    cles.iter()
        .filter(|k| {
            // « mot= » ou un mot de trois lettres au plus : le mot entier ; sinon un début de mot.
            let entier = k.ends_with('=') || k.chars().count() <= 3;
            let k = normal(k.trim_end_matches('='));
            let k = k.trim();
            if k.is_empty() {
                return false;
            }
            // Début de mot : précédé d'une espace (ou d'une apostrophe : « l'hôpital »).
            n.match_indices(k).any(|(i, _)| {
                let fin = i + k.len();
                i > 0 && matches!(n.as_bytes()[i - 1], b' ' | b'\'') && (!entier || matches!(n.as_bytes().get(fin), Some(b' ' | b'\'' | b'-')))
            })
        })
        .count()
}

fn cle(nom: &str) -> String {
    sans_accents(nom.trim())
}

/// Noms d'animaux par classe (anglais et français), pour lire la classe d'un animal nommé.
const ANIMAUX: &[(&[&str], &[&str])] = &[
    (&["mammal", "mammifere"], &["dog=", "dogs=", "chien", "cat=", "cats=", "chat=", "chats=", "horse", "cheval=", "chevaux", "cow=", "cows=", "vache", "pig=", "pigs=", "cochon", "sheep", "mouton", "goat", "chevre", "whale", "baleine", "dolphin", "dauphin", "bat=", "bats=", "chauve-souris", "elephant", "lion", "tiger", "tigre", "bear=", "bears=", "wolf", "wolves", "loup=", "loups=", "fox=", "renard", "rabbit", "lapin", "mouse", "mice", "souris", "rat=", "rats=", "squirrel", "ecureuil", "deer", "cerf", "monkey", "singe", "gorilla", "gorille", "chimpanzee", "kangaroo", "kangourou", "koala", "giraffe", "girafe", "zebra", "zebre", "camel", "chameau", "hippopotam", "rhino", "seal=", "seals=", "phoque", "otter", "loutre", "beaver", "castor", "hedgehog", "herisson", "platypus", "ornithorynque", "bison", "leopard", "cheetah", "guepard", "panda", "hamster", "hare=", "hares=", "lievre", "moose", "walrus", "orca", "sloth", "paresseux", "mammal", "mammif"]),
    (&["bird", "oiseau"], &["bird", "oiseau", "eagle", "aigle", "sparrow", "moineau", "owl=", "owls=", "hibou", "chouette", "penguin", "manchot", "pingouin", "parrot", "perroquet", "pigeon", "ostrich", "autruche", "hawk", "faucon", "swan=", "swans=", "cygne", "duck=", "ducks=", "canard", "goose", "geese", "oie=", "oies=", "chicken", "poule", "hen=", "hens=", "rooster", "crow=", "crows=", "corbeau", "pelican", "flamingo", "flamant", "hummingbird", "colibri", "woodpecker", "stork", "cigogne", "seagull", "mouette", "heron", "peacock", "paon", "emu=", "falcon", "vulture", "vautour"]),
    (&["reptile"], &["lizard", "lezard", "snake", "serpent", "crocodile", "alligator", "turtle", "tortue", "tortoise", "iguana", "iguane", "gecko", "cobra", "viper", "vipere", "chameleon", "cameleon", "komodo", "boa=", "rattlesnake", "anaconda", "caiman", "reptil"]),
    (&["fish", "poisson"], &["fish=", "fishes=", "poisson", "salmon", "saumon", "shark", "requin", "trout", "truite", "tuna=", "thon=", "cod=", "morue", "carp=", "carpe", "goldfish", "eel=", "eels=", "anguille", "sardine", "herring", "hareng", "seahorse", "hippocampe", "raie", "clownfish", "piranha", "pike=", "brochet", "catfish", "swordfish", "espadon"]),
    (&["amphibian", "amphibien"], &["frog", "grenouille", "toad", "crapaud", "salamander", "salamandre", "newt", "triton", "axolotl", "tadpole", "tetard", "amphibi"]),
];

/// La classe d'un animal : seule une classe de la liste doit avoir des animaux nommés dans le texte.
fn par_les_animaux(cats: &[String], texte: &str) -> Option<String> {
    let listes: Vec<&[&str]> = cats.iter().map(|c| ANIMAUX.iter().find(|(n, _)| n.contains(&cle(c).as_str())).map(|(_, m)| *m)).collect::<Option<_>>()?;
    let n = normal(texte);
    let t: Vec<usize> = listes.iter().map(|l| touches(&n, l)).collect();
    let vues: Vec<usize> = (0..t.len()).filter(|&i| t[i] > 0).collect();
    (vues.len() == 1).then(|| cats[vues[0]].clone())
}

/// Les délais (« tout de suite », « ce soir », « d'ici vendredi », « rien ne presse ») se lisent
/// par leurs mots-clés seuls : une seule catégorie vue, les autres pas du tout.
const DELAIS: [&str; 4] = ["immediat", "aujourd'hui", "cette semaine", "plus tard"];

fn par_les_delais(cats: &[String], texte: &str) -> Option<String> {
    cats.iter().all(|c| DELAIS.contains(&cle(c).as_str())).then_some(())?;
    par_les_cles(cats, texte, 1)
}

/// Les mots outils propres à chaque langue (sans accents, mots entiers).
const LANGUES: &[(&str, &[&str])] = &[
    ("espagnol", &["el", "los", "las", "una", "un", "es", "esta", "estoy", "son", "muy", "pero", "gracias", "hola", "senor", "porque", "tambien", "donde", "cuando", "hoy", "manana", "nosotros", "usted", "hay", "mucho", "y", "del", "al", "por", "con", "para", "su", "sus", "como", "mas", "yo", "tu", "mi", "te", "se", "lo", "le", "la", "nos", "ya", "este", "eso", "todo", "bien", "bueno", "tiene", "tengo", "quiero", "puedo", "vamos", "ahora", "siempre", "nunca", "casa", "dia", "noche", "anos", "trabajo", "ciudad", "que", "no", "si", "ha"]),
    ("italien", &["il", "gli", "della", "delle", "dei", "sono", "non", "grazie", "ciao", "molto", "perche", "anche", "dove", "quando", "oggi", "domani", "noi", "lei", "ci", "questo", "questa", "di", "che", "un", "una", "per", "con", "del", "al", "alla", "nel", "sul", "ho", "hai", "ha", "siamo", "io", "tu", "mi", "ti", "si", "lo", "la", "le", "ne", "piu", "come", "bene", "buongiorno", "sera", "casa", "giorno", "anni", "lavoro", "citta", "sempre", "mai", "adesso", "ora", "voglio", "posso", "andiamo", "tutto", "e", "no", "te"]),
    ("portugais", &["nao", "voce", "obrigado", "obrigada", "muito", "uma", "um", "em", "os", "as", "com", "para", "mas", "tambem", "onde", "hoje", "amanha", "nos", "isso", "esta", "do", "dos", "das", "no", "na", "nas", "ao", "pelo", "pela", "eu", "meu", "minha", "seu", "sua", "ele", "ela", "eles", "elas", "mais", "como", "bem", "bom", "tenho", "tem", "quero", "posso", "vamos", "agora", "sempre", "nunca", "casa", "dia", "noite", "anos", "trabalho", "cidade", "aqui", "entao", "que", "e", "se", "ora"]),
    ("allemand", &["der", "die", "das", "und", "ist", "nicht", "ich", "mit", "sie", "wir", "ein", "eine", "auf", "auch", "heute", "morgen", "danke", "bitte", "sehr", "aber", "zu", "den", "dem", "des", "von", "fur", "im", "ins", "bin", "bist", "sind", "hat", "habe", "haben", "wird", "kann", "mochte", "mein", "meine", "dein", "es", "er", "was", "wie", "wo", "wann", "warum", "noch", "schon", "nur", "hier", "jetzt", "immer", "nie", "haus", "tag", "nacht", "jahre", "arbeit", "stadt", "gut"]),
    ("neerlandais", &["het", "een", "niet", "ik", "van", "zijn", "wij", "dank", "je", "wel", "met", "op", "ook", "vandaag", "maar", "heel", "dat", "is", "we", "naar", "wat", "hoe", "waar", "wanneer", "waarom", "nog", "al", "alleen", "hier", "nu", "altijd", "nooit", "huis", "dag", "nacht", "jaren", "werk", "stad", "goed", "mijn", "jouw", "hij", "zij", "ze", "heb", "heeft", "hebben", "wordt", "kan", "wil", "graag", "u", "bij", "voor", "uit", "over", "om", "dit", "deze", "die", "er", "morgen", "was"]),
];

/// Les mots propres à une seule langue de la liste comptent ; une langue doit en avoir au moins
/// 3 et deux fois plus que la suivante.
fn par_la_langue(cats: &[String], texte: &str) -> Option<String> {
    let noms: Vec<String> = cats.iter().map(|c| cle(c)).collect();
    let listes: Vec<&[&str]> = noms.iter().map(|n| LANGUES.iter().find(|(l, _)| l == n).map(|(_, m)| *m)).collect::<Option<_>>()?;
    let mots: Vec<String> = normal(texte).split_whitespace().map(String::from).collect();
    let propre = |i: usize, m: &str| listes[i].contains(&m) && !listes.iter().enumerate().any(|(j, l)| j != i && l.contains(&m));
    // Les lettres propres à une langue : ñ ¿ ¡ (espagnol), ã õ (portugais), ß ä ö ü (allemand),
    // « ij » (néerlandais), « zione » (italien). Chaque sorte compte une fois.
    let bas = texte.to_lowercase();
    let lettres = |n: &str| -> usize {
        let marques: &[&str] = match n {
            "espagnol" => &["ñ", "¿", "¡"],
            "portugais" => &["ã", "õ", "ç"],
            "allemand" => &["ß", "ä", "ö", "ü"],
            "neerlandais" => &["ij"],
            "italien" => &["zione", "gli "],
            _ => &[],
        };
        marques.iter().filter(|m| bas.contains(*m)).count()
    };
    let mut v: Vec<(usize, usize)> = (0..listes.len()).map(|i| (mots.iter().filter(|m| propre(i, m)).count() + lettres(&noms[i]), i)).collect();
    v.sort_by(|a, b| b.cmp(a));
    if std::env::var_os("TRACE_LANGUE").is_some() {
        eprintln!("langues {:?}", v);
    }
    ((v[0].0 >= 2 && v[1].0 == 0) || (v[0].0 >= 3 && v[0].0 >= 2 * v[1].0)).then(|| cats[v[0].1].clone())
}

const IMPERATIFS: &[&str] = &["close", "open", "send", "turn", "give", "take", "put", "call", "bring", "stop", "start", "please", "remember", "write", "read", "check", "wait", "sit", "come", "go", "let", "make", "set", "pass", "tell", "show", "don't", "do", "keep", "leave", "switch", "clean", "move", "pick", "buy", "add", "remove", "lock", "shut", "fetch", "finish", "print"];
const EXCLAMATIFS: &[&str] = &["what", "how", "wow", "oh", "ouch", "hooray", "yay", "great", "amazing", "such"];
const AFFIRMATIFS: &[&str] = &["i", "the", "we", "she", "he", "it", "my", "our", "they", "this", "that", "there", "a", "an", "his", "her", "their", "you", "today", "yesterday", "every", "most", "some"];
const INTERROGATIFS: &[&str] = &["who", "what", "where", "when", "why", "how", "which", "is", "are", "do", "does", "did", "can", "could", "will", "would", "should", "have", "has"];

/// Question, ordre, affirmation, exclamation : par la ponctuation finale et le premier mot.
fn par_la_phrase(cats: &[String], texte: &str) -> Option<String> {
    let noms: Vec<String> = cats.iter().map(|c| cle(c)).collect();
    let attendus = ["question", "command", "statement", "exclamation"];
    if noms.len() != 4 || !attendus.iter().all(|a| noms.iter().any(|n| n == a)) {
        return None;
    }
    let t = texte.trim().trim_matches(|c: char| c == '"' || c == '«' || c == '»' || c == '“' || c == '”').trim();
    // Une seule phrase : sinon le type n'est pas clair.
    let fins = t.chars().filter(|c| matches!(c, '.' | '!' | '?')).count();
    let fin = t.chars().last()?;
    if fins != 1 || !matches!(fin, '.' | '!' | '?') {
        return None;
    }
    let premier = normal(t).split_whitespace().next()?.to_string();
    let choisi = match fin {
        '?' if INTERROGATIFS.contains(&premier.as_str()) => "question",
        '!' if EXCLAMATIFS.contains(&premier.as_str()) => "exclamation",
        '.' if IMPERATIFS.contains(&premier.as_str()) => "command",
        '.' if AFFIRMATIFS.contains(&premier.as_str()) => "statement",
        _ => return None,
    };
    cats.iter().find(|c| cle(c) == choisi).cloned()
}

/// La catégorie lue par les mots-clés : toutes les catégories doivent être connues, la première
/// doit avoir au moins `min` mots-clés distincts et aucune autre n'en avoir un seul.
fn par_les_cles(cats: &[String], texte: &str, min: usize) -> Option<String> {
    let listes: Vec<&[&str]> = cats.iter().map(|c| MOTS.iter().find(|(n, _)| *n == cle(c)).map(|(_, m)| *m)).collect::<Option<_>>()?;
    let n = normal(texte);
    let mut v: Vec<(usize, usize)> = listes.iter().enumerate().map(|(i, l)| (touches(&n, l), i)).collect();
    v.sort_by(|a, b| b.cmp(a));
    (v[0].0 >= min && v[1].0 == 0).then(|| cats[v[0].1].clone())
}

/// Le nombre de mots-clés vus pour chaque catégorie (dans l'ordre de `cats`), si toutes sont connues.
pub fn touches_par_categorie(cats: &[String], texte: &str) -> Option<Vec<usize>> {
    let listes: Vec<&[&str]> = cats.iter().map(|c| MOTS.iter().find(|(n, _)| *n == cle(c)).map(|(_, m)| *m)).collect::<Option<_>>()?;
    let n = normal(texte);
    Some(listes.iter().map(|l| touches(&n, l)).collect())
}

/// Le bayésien naïf des sujets d'actualité en anglais (`modeles/sujets-en.tsv`, appris sur AG News).
static SUJETS_EN: crate::coffre::Texte = crate::chiffre_texte!("modeles/sujets-en.tsv");
/// Les classes de la table, dans l'ordre, et les noms de catégories qu'elles couvrent.
const CLASSES_SUJETS: [&[&str]; 4] = [&[], &["sport", "sports"], &["business"], &["technology", "tech"]];
/// Écart demandé entre la première classe et la suivante (sur AG News test : 96 % justes, 78 % des textes).
const MARGE_SUJETS: f32 = 10.0;

fn table_sujets() -> &'static std::collections::HashMap<&'static str, [f32; 4]> {
    static T: std::sync::OnceLock<std::collections::HashMap<&'static str, [f32; 4]>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        SUJETS_EN
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut c = l.split('\t');
                let w = c.next()?;
                let mut v = [0f32; 4];
                for x in v.iter_mut() {
                    *x = c.next()?.parse().ok()?;
                }
                Some((w, v))
            })
            .collect()
    })
}

/// Les mots et les paires de mots du texte, comme à l'apprentissage (minuscules, sans accents).
fn jetons(t: &str) -> Vec<String> {
    let s: String = sans_accents(t).replace('æ', "ae").chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { ' ' }).collect();
    let m: Vec<&str> = s.split_whitespace().collect();
    let mut v: Vec<String> = m.iter().map(|x| x.to_string()).collect();
    v.extend(m.windows(2).map(|w| format!("{}_{}", w[0], w[1])));
    v.sort();
    v.dedup();
    v
}

/// Sport, économie ou technologie d'un texte anglais : la table apprise doit être nette et les
/// mots-clés doivent désigner la même catégorie, devant toutes les autres ; sinon rien.
fn par_les_sujets(cats: &[String], texte: &str) -> Option<String> {
    let t = table_sujets();
    let mut s = [0f32; 4];
    for j in jetons(texte) {
        if let Some(v) = t.get(j.as_str()) {
            for i in 0..4 {
                s[i] += v[i];
            }
        }
    }
    let mut o = [0usize, 1, 2, 3];
    o.sort_by(|a, b| s[*b].total_cmp(&s[*a]));
    if s[o[0]] - s[o[1]] < MARGE_SUJETS {
        return None;
    }
    let choisie = cats.iter().find(|c| CLASSES_SUJETS[o[0]].contains(&cle(c).as_str()))?;
    let cles = touches_par_categorie(cats, texte)?;
    let i = cats.iter().position(|c| c == choisie)?;
    (cles[i] > 0 && cles.iter().enumerate().all(|(j, &n)| j == i || n < cles[i])).then(|| choisie.clone())
}

/// Le second avis : la langue, le type de phrase, puis les mots-clés.
pub fn avis(cats: &[String], texte: &str, min: usize) -> Option<String> {
    par_la_langue(cats, texte)
        .or_else(|| par_la_phrase(cats, texte))
        .or_else(|| par_les_animaux(cats, texte))
        .or_else(|| par_les_delais(cats, texte))
        .or_else(|| par_les_cles(cats, texte, min))
}

/// L'avis appris (sujets d'actualité en anglais), qui se suffit à lui-même : voir `par_les_sujets`.
pub fn avis_appris(cats: &[String], texte: &str) -> Option<String> {
    par_les_sujets(cats, texte)
}

/// Le lecteur sûr a-t-il reconnu ce jeu de catégories (langues ou types de phrase) ?
pub fn lecteur_sur(cats: &[String]) -> bool {
    let noms: Vec<String> = cats.iter().map(|c| cle(c)).collect();
    noms.iter().all(|n| LANGUES.iter().any(|(l, _)| l == n))
        || ["question", "command", "statement", "exclamation"].iter().all(|a| noms.iter().any(|n| n == a))
        || noms.iter().all(|n| ANIMAUX.iter().any(|(a, _)| a.contains(&n.as_str())))
        || noms.iter().all(|n| DELAIS.contains(&n.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn langue_lue_par_les_mots_outils() {
        let l = c(&["espagnol", "italien", "portugais", "allemand", "néerlandais"]);
        assert_eq!(avis(&l, "Ich habe heute keine Zeit, aber morgen komme ich mit dem Zug.", 2).as_deref(), Some("allemand"));
        assert_eq!(avis(&l, "Hola", 2), None);
    }

    #[test]
    fn type_de_phrase() {
        let l = c(&["question", "command", "statement", "exclamation"]);
        assert_eq!(avis(&l, "Where did you park the car?", 2).as_deref(), Some("question"));
        assert_eq!(avis(&l, "Shut the window.", 2).as_deref(), Some("command"));
        assert_eq!(avis(&l, "Hmm?", 2), None);
    }

    #[test]
    fn sujets_appris_nets_et_d_accord() {
        let l = c(&["sport", "business", "health", "technology", "weather"]);
        let t = "The striker scored twice as the team won the league final, and the coach praised the players after the match.";
        assert_eq!(avis_appris(&l, t).as_deref(), Some("sport"));
        assert_eq!(avis_appris(&l, "Rain tomorrow."), None);
    }

    #[test]
    fn animaux_et_delais() {
        let l = c(&["mammal", "bird", "reptile", "fish", "amphibian"]);
        assert_eq!(avis(&l, "The penguin cannot fly but swims very well.", 2).as_deref(), Some("bird"));
        assert_eq!(avis(&l, "The bear catches a salmon in the river.", 2), None);
        let d = c(&["immédiat", "aujourd'hui", "cette semaine", "plus tard"]);
        assert_eq!(avis(&d, "Rappelle le client avant ce soir.", 2).as_deref(), Some("aujourd'hui"));
    }

    #[test]
    fn mots_cles_seulement_si_seuls() {
        let l = c(&["plombier", "électricien", "serrurier", "menuisier", "vitrier"]);
        assert_eq!(avis(&l, "Le robinet de la cuisine fuit et le tuyau goutte.", 2).as_deref(), Some("plombier"));
        // Une catégorie inconnue : rien.
        assert_eq!(avis(&c(&["plombier", "jardinier"]), "Le robinet fuit, le tuyau aussi.", 2), None);
    }
}
