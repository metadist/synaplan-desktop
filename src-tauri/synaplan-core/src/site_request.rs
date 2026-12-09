//! Does a message ask for a website to be built?
//!
//! Pure and offline, like [`crate::generation`]: the app decides before
//! anything is sent. A site turn writes a folder of files and opens a
//! browser, so the rule is strict. A message asks for a site when one of its
//! sentences holds a verb of making whose object is a website, in one of the
//! five languages of the app. These do not:
//!
//! - a website that is not the object: "a logo for my website", "a report
//!   about our website";
//! - a question: "how do I make a website?". A polite request is none: "can
//!   you build a website for my bakery?".
//!
//! `/site` always asks for one, whatever follows it.
//!
//! A request also says which site it is about ([`SiteAsk`]). "Create a
//! website for my bakery" asks for one that is not there yet. "Make the
//! website blue" speaks of one that is: in a chat that built a site, that is
//! the one meant, and it is changed instead of a second one being started.

/// Words between a verb and the website it makes: "create a calm, modern,
/// three-page website".
const WORDS_TO_THE_OBJECT: usize = 8;
/// Words between a website and the verb that follows it, where the verb
/// comes last: "eine Webseite für meine Bäckerei erstellen".
const WORDS_TO_THE_VERB: usize = 6;
/// How far before a website a preposition still governs it: "about our new
/// website".
const WORDS_GOVERNED: usize = 3;

/// A website, as one word or as words that follow each other.
const SITES: &[&[&str]] = &[
    &["website"],
    &["websites"],
    &["webpage"],
    &["webpages"],
    &["homepage"],
    &["microsite"],
    &["web", "site"],
    &["web", "page"],
    &["web", "pages"],
    &["landing", "page"],
    &["home", "page"],
    &["webseite"],
    &["webseiten"],
    &["internetseite"],
    &["internetseiten"],
    &["webauftritt"],
    &["internetauftritt"],
    &["webpräsenz"],
    &["landingpage"],
    &["sitio", "web"],
    &["página", "web"],
    &["pagina", "web"],
    &["una", "web"],
    &["site", "web"],
    &["site", "internet"],
    &["site", "vitrine"],
    &["page", "web"],
    &["un", "site"],
    &["web", "sitesi"],
    &["web", "sitesini"],
    &["web", "sitem"],
    &["web", "sitemi"],
    &["web", "sayfası"],
    &["web", "sayfasını"],
    &["internet", "sitesi"],
    &["internet", "sitesini"],
    &["bir", "site"],
];

/// Verbs of making that stand before what is made.
const MAKE_BEFORE: &[&str] = &[
    // English
    "create",
    "build",
    "make",
    "design",
    "generate",
    "write",
    "code",
    "develop",
    "draft",
    "craft",
    // German
    "erstelle",
    "erstell",
    "erstellen",
    "erzeuge",
    "erzeugen",
    "baue",
    "bau",
    "bauen",
    "mache",
    "mach",
    "machen",
    "entwirf",
    "entwerfe",
    "entwerfen",
    "gestalte",
    "gestalten",
    "generiere",
    "generieren",
    "schreibe",
    "schreib",
    "schreiben",
    "programmiere",
    "programmieren",
    "entwickle",
    "entwickeln",
    // Spanish
    "crea",
    "crear",
    "créame",
    "creame",
    "haz",
    "hazme",
    "hacer",
    "construye",
    "construir",
    "diseña",
    "diseñar",
    "genera",
    "generar",
    "escribe",
    "escribir",
    "desarrolla",
    "desarrollar",
    "monta",
    "montar",
    // French
    "crée",
    "cree",
    "créer",
    "creer",
    "créez",
    "creez",
    "fais",
    "faire",
    "faites",
    "construis",
    "construire",
    "conçois",
    "concevoir",
    "génère",
    "genere",
    "générer",
    "generer",
    "écris",
    "ecris",
    "écrire",
    "ecrire",
    "développe",
    "developpe",
    "développer",
];

/// Verbs of making that stand after what is made: the German verb at the end
/// of its clause, and every Turkish one.
const MAKE_AFTER: &[&str] = &[
    "erstellen",
    "erstellst",
    "erzeugen",
    "bauen",
    "baust",
    "machen",
    "machst",
    "entwerfen",
    "gestalten",
    "generieren",
    "schreiben",
    "programmieren",
    "entwickeln",
    "oluştur",
    "oluşturun",
    "oluşturur",
    "oluşturabilir",
    "yap",
    "yapın",
    "yapar",
    "yapabilir",
    "tasarla",
    "tasarlayın",
    "tasarlar",
    "tasarlayabilir",
    "hazırla",
    "hazırlayın",
    "hazırlar",
    "hazırlayabilir",
    "kur",
    "kurun",
    "geliştir",
    "geliştirin",
    "yaz",
];

/// Before a website these make it something else's: "a logo for my website".
/// The Spanish "a" and the German "an" are left out: in English they are the
/// articles of "create a website".
const PREPOSITIONS: &[&str] = &[
    "for",
    "of",
    "about",
    "on",
    "to",
    "from",
    "into",
    "in",
    "inside",
    "within",
    "onto",
    "für",
    "von",
    "über",
    "zu",
    "auf",
    "aus",
    "bei",
    "para",
    "de",
    "sobre",
    "en",
    "desde",
    "pour",
    "d",
    "sur",
    "à",
    "dans",
    "per",
    "regarding",
    "bezüglich",
];

/// A preposition and its article in one word: "zur neuen Webseite".
const JOINED: &[&str] = &[
    "del", "al", "des", "au", "aux", "zur", "zum", "im", "vom", "beim", "fürs", "ins", "aufs",
    "ans",
];

/// The French "du" counts only right before the website ("le logo du site
/// web"): in German it is "you", as in "kannst du mir eine Webseite bauen".
const JOINED_NEXT_TO_IT: &str = "du";

/// The word after a preposition when a noun follows: "for *my* website".
const DETERMINERS: &[&str] = &[
    "a", "an", "the", "my", "our", "your", "this", "that", "his", "her", "their", "its", "some",
    "any", "each", "every", "ein", "eine", "einen", "einem", "einer", "eines", "der", "die", "das",
    "den", "dem", "des", "ihr", "ihre", "ihrer", "ihrem", "ihren", "un", "una", "el", "la", "los",
    "las", "mi", "mis", "tu", "tus", "su", "sus", "nuestro", "nuestra", "este", "esta", "ese",
    "esa", "une", "le", "les", "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre",
    "nos", "votre", "vos", "ce", "cet", "cette", "l", "uno", "unos", "unas", "estos", "estas",
];

/// German words of the kind of "mein" take endings: "meine", "unserer".
const DETERMINER_STEMS: &[&str] = &["mein", "dein", "sein", "unser", "eure", "dies"];

/// Before a website these say it is another one than the one at hand.
const ANOTHER: &[&str] = &[
    "another",
    "new",
    "second",
    "different",
    "separate",
    "neue",
    "neuen",
    "neues",
    "neuer",
    "weitere",
    "weiteren",
    "weiteres",
    "andere",
    "anderen",
    "anderes",
    "zweite",
    "zweiten",
    "zweites",
    "otro",
    "otra",
    "nuevo",
    "nueva",
    "segundo",
    "segunda",
    "autre",
    "nouveau",
    "nouvelle",
    "nouvel",
    "second",
    "seconde",
    "deuxième",
    "yeni",
    "başka",
    "ikinci",
];

/// Before a website these point at one that is there: "the", "my", "this".
/// The German words of the kind of "mein" are in [`DETERMINER_STEMS`].
const THE_ONE: &[&str] = &[
    "the", "my", "our", "your", "this", "that", "his", "her", "their", "its", "der", "die", "das",
    "den", "dem", "ihr", "ihre", "ihrer", "ihrem", "ihren", "el", "la", "los", "las", "mi", "mis",
    "tu", "tus", "su", "sus", "nuestro", "nuestra", "este", "esta", "ese", "esa", "estos", "estas",
    "le", "les", "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre", "nos",
    "votre", "vos", "ce", "cet", "cette", "l", "bu", "şu",
];

/// Turkish says it on the word itself: "web sitesini", "web sitemi".
const THE_ONE_ENDINGS: &[&str] = &["sitesini", "sitem", "sitemi", "sayfasını"];

/// After a Turkish website these make it something else's: "web sitem için".
const POSTPOSITIONS: &[&str] = &["için", "hakkında", "hakkındaki", "üzerine", "ilgili"];

/// Before the verb these make the sentence a question about making.
const ASKING: &[&str] = &[
    "how", "what", "why", "explain", "warum", "wieso", "weshalb", "cómo", "qué", "comment",
    "pourquoi", "nasıl", "neden", "niçin", "niye", "nedir",
];

/// "Wie" asks only with what follows it: "wie besprochen" does not.
const WIE_ASKS: &[&str] = &[
    "kann", "könnte", "soll", "sollte", "man", "ich", "wir", "erstelle", "mache", "baue", "geht",
];

/// The first word of a request that is put as a question.
const POLITE_FIRST: &[&str] = &[
    "can",
    "could",
    "would",
    "will",
    "please",
    "kannst",
    "könntest",
    "würdest",
    "können",
    "könnten",
    "würden",
    "bitte",
    "puedes",
    "podrías",
    "podrias",
    "puede",
    "podría",
    "podria",
    "peux",
    "pourrais",
    "pouvez",
    "pourriez",
];

/// The Turkish particle of such a request: "oluşturur musun?".
const POLITE_ANYWHERE: &[&str] = &[
    "mısın",
    "misin",
    "musun",
    "müsün",
    "mısınız",
    "misiniz",
    "musunuz",
    "müsünüz",
];

/// One sentence: its words, and whether it ends on a question mark.
struct Sentence<'a> {
    words: Vec<&'a str>,
    question: bool,
}

/// The sentences of a text. A mark ends one only before a space or the end,
/// so the dot in "tiffany.com" does not.
fn sentences(lower: &str) -> Vec<Sentence<'_>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut chars = lower.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let ends = match c {
            '\n' => true,
            '.' | '!' | '?' | ';' | ':' => match chars.peek() {
                Some((_, next)) => next.is_whitespace(),
                None => true,
            },
            _ => false,
        };
        if ends {
            push_sentence(&mut out, &lower[start..at], c == '?');
            start = at + c.len_utf8();
        }
    }
    push_sentence(&mut out, &lower[start..], false);
    out
}

fn push_sentence<'a>(out: &mut Vec<Sentence<'a>>, text: &'a str, question: bool) {
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if !words.is_empty() {
        out.push(Sentence { words, question });
    }
}

fn is_determiner(word: &str) -> bool {
    DETERMINERS.contains(&word) || DETERMINER_STEMS.iter().any(|stem| word.starts_with(stem))
}

/// The website at `start` belongs to something else: a preposition before it
/// ("for my website"), or a Turkish postposition after it ("web sitem için").
fn is_governed(words: &[&str], start: usize, end: usize) -> bool {
    if words
        .get(end)
        .is_some_and(|after| POSTPOSITIONS.contains(after))
    {
        return true;
    }
    (1..=WORDS_GOVERNED.min(start)).any(|back| {
        let at = start - back;
        let word = words[at];
        if (JOINED.contains(&word) && back <= 2) || (word == JOINED_NEXT_TO_IT && back == 1) {
            return true;
        }
        // Right before the website, or before the article that leads to it.
        // "In HTML a website" is neither.
        PREPOSITIONS.contains(&word) && (back == 1 || is_determiner(words[at + 1]))
    })
}

/// Where a website is named as what the sentence is about: the first word,
/// and the one after the last.
fn sites(words: &[&str]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for start in 0..words.len() {
        for site in SITES {
            let end = start + site.len();
            if words.get(start..end) == Some(*site) && !is_governed(words, start, end) {
                found.push((start, end));
            }
        }
    }
    found
}

/// The sentence asks about making instead of asking for it.
fn asks(sentence: &Sentence<'_>, first_verb: usize) -> bool {
    let words = &sentence.words;
    let before = &words[..first_verb.min(words.len())];
    let asked = before.iter().enumerate().any(|(at, word)| {
        ASKING.contains(word)
            || (*word == "wie"
                && words
                    .get(at + 1)
                    .is_some_and(|next| WIE_ASKS.contains(next)))
    });
    if asked {
        return true;
    }
    // "Can you …", "me puedes …", "tu peux …", and the Turkish particle.
    let opens_politely = |at: usize| words.get(at).is_some_and(|w| POLITE_FIRST.contains(w));
    let after_pronoun = words
        .first()
        .is_some_and(|first| ["me", "tu", "vous"].contains(first));
    let polite = opens_politely(0)
        || (after_pronoun && opens_politely(1))
        || words.iter().any(|word| POLITE_ANYWHERE.contains(word));
    sentence.question && !polite
}

/// Which site the words before it speak of. They are read from the website
/// backwards, and the first one that says it decides: "the new website" is
/// another one, "for the bakery a website" is one that is not there yet.
/// Where the words leave it open, it is a new one: a second folder loses
/// nothing, and a site changed by mistake does. `floor` is the first word
/// that can belong to the website: the one after the verb, where the verb
/// comes first.
fn which_site(words: &[&str], start: usize, end: usize, floor: usize) -> SiteAsk {
    let from = start.saturating_sub(WORDS_GOVERNED).max(floor.min(start));
    for word in words[from..start].iter().rev() {
        if ANOTHER.contains(word) {
            return SiteAsk::New;
        }
        if THE_ONE.contains(word) || DETERMINER_STEMS.iter().any(|stem| word.starts_with(stem)) {
            return SiteAsk::AtHand;
        }
        if is_determiner(word) {
            return SiteAsk::New;
        }
    }
    if words[start..end]
        .iter()
        .any(|word| THE_ONE_ENDINGS.contains(word))
    {
        SiteAsk::AtHand
    } else {
        SiteAsk::New
    }
}

fn sentence_asks_for_a_site(sentence: &Sentence<'_>) -> Option<SiteAsk> {
    let words = &sentence.words;
    let named = sites(words);
    if named.is_empty() {
        return None;
    }
    let made = |verbs: &[&str]| -> Vec<usize> {
        words
            .iter()
            .enumerate()
            .filter(|(_, word)| verbs.contains(word))
            .map(|(at, _)| at)
            .collect()
    };
    let before = made(MAKE_BEFORE);
    let after = made(MAKE_AFTER);
    let first_verb = before.iter().chain(&after).min().copied()?;
    if asks(sentence, first_verb) {
        return None;
    }
    let asked: Vec<SiteAsk> = named
        .iter()
        .filter_map(|&(start, end)| {
            let made_before = before
                .iter()
                .rev()
                .find(|&&verb| verb < start && start - verb - 1 <= WORDS_TO_THE_OBJECT);
            let made_after = after
                .iter()
                .any(|&verb| verb >= end && verb - end <= WORDS_TO_THE_VERB);
            match made_before {
                Some(&verb) => Some(which_site(words, start, end, verb + 1)),
                None if made_after => Some(which_site(words, start, end, 0)),
                None => None,
            }
        })
        .collect();
    newest(asked)
}

/// One answer for several: a site that is not there yet wins over one that is.
fn newest(asked: Vec<SiteAsk>) -> Option<SiteAsk> {
    if asked.contains(&SiteAsk::New) {
        Some(SiteAsk::New)
    } else {
        asked.first().copied()
    }
}

/// Which site a message that asks for a website is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteAsk {
    /// One that is not there yet: "create a website for my bakery".
    New,
    /// One the person takes to be there: "make the website blue". In a chat
    /// that built a site this is that site; in any other chat there is none,
    /// and one is built.
    AtHand,
}

/// What a message asks for, when it asks for a website. `None` when it does
/// not.
pub fn site_request(text: &str) -> Option<SiteAsk> {
    // The Turkish capital İ lowers to an i and a dot of its own.
    let lower = text.trim().to_lowercase().replace('\u{307}', "");
    if lower == "/site" || lower.starts_with("/site ") || lower.starts_with("/site\n") {
        return Some(SiteAsk::New);
    }
    newest(
        sentences(&lower)
            .iter()
            .filter_map(sentence_asks_for_a_site)
            .collect(),
    )
}

/// Whether a message asks for a website to be built or changed.
pub fn is_site_request(text: &str) -> bool {
    site_request(text).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_asked_for_in_the_five_languages() {
        for text in [
            "Create a website, that looks like Tiffany.com but sells furniture",
            "Create a website for my bakery",
            "Build me a landing page for our new espresso machine",
            "Please design a calm, modern, three-page website with a hero image and a logo",
            "make a web page that lists my talks",
            "Can you build a website for my law firm?",
            "Thanks! Could you create a homepage for the choir?",
            "I want you to create a website about how to bake bread",
            "Write a web site in plain HTML and CSS",
            "/site a portfolio for a photographer",
            "/site",
            "Erstelle eine Webseite für meine Bäckerei",
            "Bau mir eine Landingpage für mein Café",
            "Erstelle in HTML eine Webseite mit drei Unterseiten",
            "Kannst du mir eine Webseite für meine Kanzlei erstellen?",
            "Ich möchte eine Internetseite für unseren Verein bauen",
            "Wie besprochen, erstelle bitte eine Website für den Kunden",
            "Unsere Homepage ist alt, entwirf eine neue Webseite",
            "Crea un sitio web para mi panadería",
            "Diseña una página web elegante que venda muebles",
            "¿Puedes crear una web para mi despacho?",
            "Hazme una página web con tres secciones",
            "Crée un site web pour ma boulangerie",
            "Crée-moi un site vitrine qui vend des meubles",
            "Pourriez-vous créer un site internet pour notre cabinet ?",
            "Fais une page web avec trois sections",
            "Mobilya satan bir web sitesi oluştur",
            "Fırınım için bir web sitesi tasarla",
            "Bana üç sayfalı bir internet sitesi hazırla",
            "Hukuk büromuz için bir web sitesi oluşturur musun?",
            "İnternet sitesi oluştur: mobilya mağazası",
        ] {
            assert!(is_site_request(text), "a site is asked for: {text}");
        }
    }

    #[test]
    fn a_website_that_is_not_what_is_made_is_no_site_request() {
        for text in [
            "Create a logo for my website",
            "Create a picture of a website",
            "Write a report about our new website",
            "Write a blog post for my website",
            "Build a scraper for this website",
            "Create an image for the landing page",
            "Create a summary of the website example.com",
            "Make a presentation about websites",
            "Summarize this website: https://example.com",
            "This website is great. Create a logo.",
            "Erstelle ein Bild für meine Webseite",
            "Schreib einen Text für unsere Homepage",
            "Erstelle einen Bericht über die Webseite der Konkurrenz",
            "Crea una imagen para mi página web",
            "Escribe un texto para el sitio web",
            "Crée un logo pour mon site web",
            "Écris un article sur notre site internet",
            "Crée la maquette d'un site web",
            "Web sitem için bir logo oluştur",
            "Web sitesi hakkında bir rapor yaz",
            "Create a document about gardening",
            "Generate an image of a cat",
            "",
            "   ",
        ] {
            assert!(!is_site_request(text), "no site is asked for: {text}");
        }
    }

    #[test]
    fn a_question_about_making_a_site_is_answered_not_built() {
        for text in [
            "How do I create a website?",
            "how do i create a website",
            "What is a website?",
            "Why should I build a landing page",
            "Can you explain how to create a website?",
            "Should I build a website or a shop?",
            "Which tool do people use to build a website?",
            "I have a question. How would you design a homepage?",
            "Wie erstelle ich eine Webseite?",
            "Wie kann ich eine Webseite erstellen",
            "Warum sollte ich eine Website bauen?",
            "Was kostet es, eine Webseite zu erstellen?",
            "¿Cómo puedo crear un sitio web?",
            "¿Qué necesito para crear una página web?",
            "Comment créer un site web ?",
            "Pourquoi créer un site internet ?",
            "Web sitesi nasıl oluşturulur?",
            "Bir web sitesi nasıl yapılır",
        ] {
            assert!(!is_site_request(text), "a question, not a request: {text}");
        }
    }

    #[test]
    fn a_request_says_whether_the_site_is_a_new_one_or_the_one_at_hand() {
        for text in [
            "Create a website, that looks like Tiffany.com but sells furniture",
            "Build me a calm, modern website for my bakery",
            "Create website for a law firm",
            "Now build another website, for the bakery",
            "Leave the website as it is and create a new website for my bakery",
            "Make my second website",
            "Erstelle eine Webseite für meine Bäckerei",
            "Erstelle eine weitere Webseite",
            "Erstelle für die Bäckerei eine Webseite",
            "Make the new website for the bakery",
            "Bau mir bitte eine neue Internetseite",
            "Crea un sitio web para mi panadería",
            "Crea otro sitio web",
            "Crée un site web pour ma boulangerie",
            "Crée un autre site web",
            "Fırınım için bir web sitesi oluştur",
            "Yeni bir web sitesi oluştur",
            "/site a shop for chairs",
            "/site",
        ] {
            assert_eq!(site_request(text), Some(SiteAsk::New), "{text}");
        }
        for text in [
            "Make the website blue",
            "Build the website again with a darker look",
            "Design my website again",
            "Design this website again, with a new look",
            "Write the texts of my bakery's website again and make my bakery's website warmer",
            "Mach die Webseite blau",
            "Bau unsere Webseite noch einmal, mit dunklerem Hintergrund",
            "Gestalte diese Webseite neu",
            "Haz el sitio web azul",
            "Diseña mi sitio web otra vez",
            "Fais le site web en bleu",
            "Conçois mon site web à nouveau",
            "Kannst du die Webseite bitte blau machen",
            "Web sitemi mavi yap",
            "Web sitesini mavi yap",
            "Bu web sitesini yeniden oluştur",
        ] {
            assert_eq!(site_request(text), Some(SiteAsk::AtHand), "{text}");
        }
        assert_eq!(site_request("Make the logo blue"), None);
    }

    #[test]
    fn a_dot_inside_a_name_does_not_end_the_sentence() {
        let parts = sentences("looks like tiffany.com but sells chairs. then stop");
        assert_eq!(parts.len(), 2);
        assert_eq!(
            parts[0].words,
            ["looks", "like", "tiffany", "com", "but", "sells", "chairs"]
        );
        assert!(!parts[0].question);
        assert!(sentences("is it?")[0].question);
    }
}
