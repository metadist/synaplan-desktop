//! A website a turn wrote into the project: where it goes, what the model is
//! told, the check of its files and the app's policy line.
//!
//! A site is offline: a page loads nothing from outside its folder. Two
//! things hold that, and the second does not rely on the first being
//! complete. The scan ([`check_site`]) lists everything that would load from
//! outside the folder. The seal ([`seal_site`]) writes the app's own policy
//! line into every page, so the browser refuses what a scan missed.
//!
//! One rule decides whether a site may open: [`SiteReport::may_open`].
//!
//! A browser may have a site open while a later turn writes it. So a file is
//! fit to be loaded from the moment it is on disk, not only once the turn has
//! ended and the folder was read: [`for_disk`].

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// The folder inside a project's `out/` that holds its websites.
pub const SITES_FOLDER: &str = "sites";
/// The page a site opens with.
pub const INDEX: &str = "index.html";
/// How often the model is sent back to fix what the check found.
pub const MAX_FIX_ROUNDS: usize = 2;

/// The policy a page without script carries. Opened from `file://` in
/// Chromium, Firefox and WebKit it lets the site's own style sheet and
/// pictures load, runs no script, and refuses a request to any other address.
pub const POLICY: &str = "default-src 'none'; style-src 'self' 'unsafe-inline'; \
script-src 'none'; img-src 'self' data:; font-src 'self' data:; \
media-src 'self' data:; connect-src 'none'; form-action 'none'; base-uri 'none'; \
object-src 'none'; frame-src 'none'";

/// The policy a page that holds script carries. It is the same line with one
/// difference: the page's own script runs, written in the page or in a file
/// of the site. Script from an address and `eval` stay refused, and so do the
/// ordinary ways of script to a server: a request, a socket, a picture, a
/// style sheet, a frame or a form it sets up.
///
/// It is no wall around script. No line a page carries keeps script from
/// sending the browser to another address, and each browser leaves a way of
/// its own open (see "A site may run its own script" in `02_contracts.md`).
/// So a page gets this line only when it holds script, and the card of the
/// site says that it does.
pub const POLICY_WITH_SCRIPT: &str = "default-src 'none'; style-src 'self' 'unsafe-inline'; \
script-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; \
media-src 'self' data:; connect-src 'none'; form-action 'none'; base-uri 'none'; \
object-src 'none'; frame-src 'none'";

const SLUG_WORDS: usize = 6;
const SLUG_CHARS: usize = 48;
/// Folder names Windows keeps for devices.
const RESERVED_NAMES: [&str; 8] = ["con", "prn", "aux", "nul", "com1", "com2", "lpt1", "lpt2"];
const MAX_FILES: usize = 400;
const MAX_DEPTH: usize = 6;
const MAX_FILE_BYTES: u64 = 2_000_000;
/// The most entries one list of a report holds.
const MAX_FINDINGS: usize = 50;
/// The preview is the first page with its style sheets written into it. More
/// than this and there is no preview.
const MAX_PREVIEW_BYTES: usize = 1_500_000;
const OUTPUT_BUDGET_CAP: u32 = 16_384;
const OUTPUT_BUDGET_UNKNOWN: u32 = 8_192;
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SitePage {
    /// The file, relative to the site's folder, with `/` between its parts.
    pub file: String,
    pub title: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrokenLink {
    /// The file that holds the link.
    pub page: String,
    /// The address as it is written there.
    pub target: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteUse {
    pub file: String,
    /// What was found: anything that would load from outside the folder.
    pub found: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteReport {
    /// The path of `index.html`, when the site has one.
    pub index: Option<String>,
    /// The `<title>` of `index.html`.
    pub title: String,
    /// Every page, the index first.
    pub pages: Vec<SitePage>,
    pub broken: Vec<BrokenLink>,
    pub remote: Vec<RemoteUse>,
    /// The files that hold script: a `<script>` element, an `on…` attribute
    /// or a `javascript:` address. What the script does is not read. Once the
    /// site is sealed, a page on this list carries the line that runs its
    /// script; the card names it.
    pub script: Vec<String>,
    /// The files that ask for script as a module. A browser loads no module
    /// from a folder, so that script would do nothing. The model is asked to
    /// write it as plain script; it does not keep a site shut.
    pub modules: Vec<String>,
    /// Every page carries the app's policy line before anything else.
    pub sealed: bool,
}

impl SiteReport {
    /// The one rule for opening a site. Nothing else decides it.
    pub fn may_open(&self) -> bool {
        self.index.is_some() && self.broken.is_empty() && self.remote.is_empty() && self.sealed
    }

    /// What the model is asked to fix, or `None` when nothing is the model's
    /// to fix. The seal is the app's own and is never asked of the model.
    pub fn fix_request(&self, folder: &Path) -> Option<String> {
        let nothing_to_fix = self.index.is_some()
            && self.broken.is_empty()
            && self.remote.is_empty()
            && self.modules.is_empty();
        if nothing_to_fix {
            return None;
        }
        let mut text = String::from(
            "The website is not finished. Fix every point below with write_file, then end \
with two sentences. Do not explain the fixes.\n",
        );
        if self.index.is_none() {
            text.push_str(&format!(
                "- {INDEX} is missing in {}. Write it there.\n",
                folder.display()
            ));
        }
        for link in &self.broken {
            text.push_str(&format!(
                "- {} points to \"{}\". That is no file the site can link to: it is missing, \
hidden, or of a kind that cannot be checked. A page is an .html file, and a drawing is drawn \
in its page as inline <svg>, not linked. Write that file, or change the address to one that \
exists.\n",
                link.page, link.target
            ));
        }
        for remote in &self.remote {
            text.push_str(&format!(
                "- {} would load from outside the folder ({}). Remove it: no remote font, \
style sheet, script, picture or frame. Draw pictures as inline SVG.\n",
                remote.file, remote.found
            ));
        }
        for file in &self.modules {
            text.push_str(&format!(
                "- {file} asks for script as a module (<script type=\"module\">). The site is \
opened from its folder, and a browser loads no module from a folder, so that script does \
nothing. Write it as plain script: <script src=\"…\"></script> without a type, and no \
import or export in the file.\n"
            ));
        }
        Some(text)
    }
}

// ---- The folder ---------------------------------------------------------------

/// A folder name from the first words of the request: lower case, ASCII
/// letters and digits, hyphens between the words. `site` when no such word is
/// in it.
pub fn slug(request: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for ch in request.nfkd() {
        if ch.is_ascii_alphanumeric() {
            word.push(ch.to_ascii_lowercase());
        } else if is_combining_mark(ch) {
            // The accent of the letter before it: "café" stays one word.
        } else if !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }

    let mut slug = String::new();
    for word in words.iter().take(SLUG_WORDS) {
        if slug.is_empty() {
            slug.extend(word.chars().take(SLUG_CHARS));
        } else if slug.len() + 1 + word.len() <= SLUG_CHARS {
            slug.push('-');
            slug.push_str(word);
        } else {
            break;
        }
    }
    if slug.is_empty() {
        return "site".to_string();
    }
    if RESERVED_NAMES.contains(&slug.as_str()) {
        return format!("site-{slug}");
    }
    slug
}

/// The folder that holds a project's sites, `<out>/sites`, when it is the
/// project's own: not there yet, or a folder that lies in `out` once every
/// link is resolved. A link or a junction that leads elsewhere is none. The
/// app would otherwise read, seal and open pages in a folder that belongs to
/// something else.
pub fn sites_root(out_dir: &Path) -> Option<PathBuf> {
    let sites = out_dir.join(SITES_FOLDER);
    match std::fs::symlink_metadata(&sites) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(sites),
        Err(_) => None,
        Ok(_) => {
            let canon_out = std::fs::canonicalize(out_dir).ok()?;
            let canon = std::fs::canonicalize(&sites).ok()?;
            let own = canon.is_dir()
                && canon.parent() == Some(canon_out.as_path())
                && canon
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(SITES_FOLDER));
            own.then_some(sites)
        }
    }
}

/// What a write that was refused is told in a site turn: the turn writes its
/// site and nothing else.
pub fn only_this_folder(folder: &Path) -> String {
    format!(
        " In this turn files are written into {} only. Write the page there.",
        folder.display()
    )
}

/// The highest number a site of one name can carry: the name itself, then
/// `-2` up to this.
const SAME_NAME_MAX: u32 = 999;

/// The folder a new site is written to: `<out>/sites/<slug>`, with `-2`, `-3`
/// and so on when something of that name is already there. `None` when every
/// one of those names is taken: a new site is never written into the folder
/// of another. Nothing is created.
pub fn new_folder(out_dir: &Path, request: &str) -> Option<PathBuf> {
    let sites = out_dir.join(SITES_FOLDER);
    let name = slug(request);
    std::iter::once(sites.join(&name))
        .chain((2..=SAME_NAME_MAX).map(|n| sites.join(format!("{name}-{n}"))))
        .find(|folder| !is_taken(folder))
}

/// Something of this name is there. A link counts, also one that leads
/// nowhere: the name is not free for a new folder.
fn is_taken(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// The site a path belongs to: the folder itself, its index or any file in
/// it. `None` when the path is in no project's own sites folder
/// ([`sites_root`]); `out_dirs` holds the `out` folder of each project. Links
/// are resolved first, so a path cannot point out of them, and a sites folder
/// that is itself a link to another place holds no site.
pub fn site_folder(out_dirs: &[PathBuf], path: &Path) -> Option<PathBuf> {
    let canon = std::fs::canonicalize(path).ok()?;
    out_dirs.iter().find_map(|out_dir| {
        let root = sites_root(out_dir)?;
        let canon_root = std::fs::canonicalize(&root).ok()?;
        let rest = canon.strip_prefix(&canon_root).ok()?;
        match rest.components().next()? {
            Component::Normal(name) => Some(root.join(name)),
            _ => None,
        }
    })
}

/// The output budget of one round of a site turn: what the workspace says
/// the model can write, at most 16,384. A page is longer than a chat answer.
pub fn output_budget(max_output: Option<u32>) -> u32 {
    match max_output {
        Some(limit) if limit > 0 => limit.min(OUTPUT_BUDGET_CAP),
        _ => OUTPUT_BUDGET_UNKNOWN,
    }
}

/// The rules every page of a site keeps, as the model is told them.
const RULES: &str = "\
- Every page has the same navigation, with a link to every other page. A link between \
pages is the file name alone (about.html): no absolute path, no folder, no address.\n\
- The site is offline. Nothing loads from an address: no remote font, style sheet, \
script, picture, video, frame or map. Draw every picture as inline SVG and use system \
fonts.\n\
- Script is allowed where the site needs it: a menu that opens, a gallery, a filter, a \
cart, a calculator, a form that answers. Write it as plain script, in the page or in a .js \
file of this folder that the page names with <script src>. No module (no type=\"module\", \
no import or export), no eval, and no library from an address: the site is opened from its \
folder, where a browser loads none of these. Script reaches no server either (fetch and the \
like are refused), so the data it needs is written into it. What HTML and CSS do alone \
(details and summary, :hover, :target) needs no script.\n\
- Every page reads without script: its content and its links are in the HTML, and script \
adds what the page does. No form that sends data, and no page that sends the browser on \
by itself.\n\
- Where the content relies on a source, add a part called \"References\" or \"Sources\" \
with full https:// addresses as ordinary links (<a href>).\n\
- Write real content, in the language of the request. No placeholder text.\n\
- One write_file call for each file, with its full path. Do not paste page source into \
the chat.\n";

/// What the model is told about the site it is asked for.
pub fn instruction(folder: &Path) -> String {
    format!(
        "\nWEBSITE\n\
The person asked for a website. Build it as static files in this folder, and only there:\n\
  {folder}\n\
Write {INDEX} and at least three further pages (for example about.html, products.html, \
contact.html), and one styles.css that every page uses.\n\
{RULES}\
End with two sentences: what the site holds and where it is.\n\
When you stop, the app checks the folder. A missing {INDEX}, a link to a file that does not \
exist, script written as a module, and anything that would load from outside the folder \
come back to you to fix.\n",
        folder = folder.display()
    )
}

/// What the model is told in a later turn of a chat that built a site: the
/// site is there, and the message may ask for a change to it.
pub fn change_instruction(folder: &Path, pages: &[SitePage]) -> String {
    let files = pages
        .iter()
        .map(|page| page.file.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "\nWEBSITE\n\
This chat built a website. It is in this folder:\n\
  {folder}\n\
Its pages: {files}.\n\
The message may ask for a change to it. Then read each file you change (read_file) and \
write it again as a whole (write_file), in that folder and only there. A new page gets a \
link in the navigation of every page.\n\
{RULES}\
If the message is not about the website, answer it and change no file.\n\
End with one or two sentences on what you changed.\n\
When you stop, the app checks the folder. A missing {INDEX}, a link to a file that does not \
exist, script written as a module, and anything that would load from outside the folder \
come back to you to fix.\n",
        folder = folder.display(),
        files = if files.is_empty() { "none yet" } else { &files },
    )
}

// ---- Reading markup -------------------------------------------------------------

struct Tag {
    /// Lower case.
    name: String,
    /// Names in lower case, values with their character references resolved.
    attrs: Vec<(String, String)>,
    /// Where the tag stands in the text, from `<` to after `>`.
    start: usize,
    end: usize,
    /// The text of a `style` element, on the tag that opens it.
    raw: Option<String>,
    /// Whether the tag ends with its `>`. One that the text ran out on does not.
    closed: bool,
}

impl Tag {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// `needle` (lower case) in `haystack`, whatever the case there.
fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    let hay = haystack.as_bytes();
    let pin = needle.as_bytes();
    if pin.is_empty() || hay.len() < pin.len() {
        return None;
    }
    (0..=hay.len() - pin.len()).find(|&at| hay[at..at + pin.len()].eq_ignore_ascii_case(pin))
}

fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len()
        && text.as_bytes()[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// Resolve the character references a browser resolves in an attribute, so
/// `https&#58;//…` is read as the address it is.
fn decode_entities(value: &str) -> String {
    const NAMED: [(&str, char); 16] = [
        ("amp", '&'),
        ("lt", '<'),
        ("gt", '>'),
        ("quot", '"'),
        ("apos", '\''),
        ("colon", ':'),
        ("sol", '/'),
        ("bsol", '\\'),
        ("period", '.'),
        ("quest", '?'),
        ("num", '#'),
        ("equals", '='),
        ("percnt", '%'),
        ("Tab", '\t'),
        ("NewLine", '\n'),
        ("nbsp", ' '),
    ];
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let resolved = if let Some(number) = after.strip_prefix('#') {
            let (digits, radix) = match number.strip_prefix(['x', 'X']) {
                Some(hex) => (hex, 16),
                None => (number, 10),
            };
            let len = digits
                .bytes()
                .take_while(|b| (*b as char).is_digit(radix))
                .count();
            let skipped = 1 + (number.len() - digits.len()) + len;
            u32::from_str_radix(&digits[..len], radix)
                .ok()
                .and_then(char::from_u32)
                .map(|ch| (ch, skipped))
        } else {
            NAMED.iter().find_map(|(name, ch)| {
                after
                    .strip_prefix(name)
                    .filter(|tail| tail.starts_with(';'))
                    .map(|_| (*ch, name.len()))
            })
        };
        match resolved {
            Some((ch, used)) => {
                out.push(ch);
                let tail = &after[used..];
                rest = tail.strip_prefix(';').unwrap_or(tail);
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Read the tag that opens at `start`. `None` when no tag opens there: a
/// tag opens with a letter.
///
/// The name is all that stands before a space, a `/` or a `>`, as a browser
/// reads it: `<a"title="x>` is one tag that ends at that `>`, under a name no
/// element has, and it opens no quote.
fn open_tag(doc: &str, start: usize) -> Option<Tag> {
    let bytes = doc.as_bytes();
    let mut at = start + 1;
    let name_start = at;
    if !bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    while at < bytes.len() && !bytes[at].is_ascii_whitespace() && !matches!(bytes[at], b'/' | b'>')
    {
        at += 1;
    }
    let name = doc[name_start..at].to_ascii_lowercase();
    let mut attrs = Vec::new();
    let mut closed = false;
    loop {
        while at < bytes.len() && (bytes[at].is_ascii_whitespace() || bytes[at] == b'/') {
            at += 1;
        }
        if at >= bytes.len() {
            break;
        }
        if bytes[at] == b'>' {
            at += 1;
            closed = true;
            break;
        }
        let key_start = at;
        while at < bytes.len()
            && !bytes[at].is_ascii_whitespace()
            && !matches!(bytes[at], b'=' | b'>' | b'/')
        {
            at += 1;
        }
        if at == key_start {
            at += 1;
            continue;
        }
        let key = doc[key_start..at].to_ascii_lowercase();
        while at < bytes.len() && bytes[at].is_ascii_whitespace() {
            at += 1;
        }
        let mut value = "";
        if at < bytes.len() && bytes[at] == b'=' {
            at += 1;
            while at < bytes.len() && bytes[at].is_ascii_whitespace() {
                at += 1;
            }
            if at < bytes.len() && matches!(bytes[at], b'"' | b'\'') {
                let quote = bytes[at];
                let from = at + 1;
                at = from;
                while at < bytes.len() && bytes[at] != quote {
                    at += 1;
                }
                value = &doc[from..at];
                at = (at + 1).min(bytes.len());
            } else {
                let from = at;
                while at < bytes.len() && !bytes[at].is_ascii_whitespace() && bytes[at] != b'>' {
                    at += 1;
                }
                value = &doc[from..at];
            }
        }
        attrs.push((key, decode_entities(value)));
    }
    Some(Tag {
        name,
        attrs,
        start,
        end: at,
        raw: None,
        closed,
    })
}

/// Where the comment ends whose text starts at `body`, the way a browser ends
/// it: `<!-->` and `<!--->` are whole comments, and `--!>` ends one as `-->`
/// does. A reader that waited for `-->` would take what follows for comment
/// while the browser draws it. `None` where the comment does not end.
fn comment_end(doc: &str, body: usize) -> Option<usize> {
    let rest = &doc[body..];
    if rest.starts_with('>') {
        return Some(body + 1);
    }
    if rest.starts_with("->") {
        return Some(body + 2);
    }
    let plain = rest.find("-->").map(|at| at + 3);
    // `--!>` counts where it stands before that end, and is looked for there.
    let before = &rest[..plain.unwrap_or(rest.len())];
    let end = before.find("--!>").map(|at| at + 4).or(plain);
    end.map(|end| body + end)
}

/// Elements whose content a browser reads as text in a plain page: a `<!--`
/// or a `<style>` written into one opens nothing there, and a quote that
/// opens in one is no quote. In a drawing the same names are ordinary
/// elements, and what they hold is markup.
const TEXT_HOLDERS: &[&str] = &[
    "script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "noscript",
];

/// What opens a stretch of text in a drawing, and what closes it. In a plain
/// page the same letters are a declaration, see `DECLARATION`.
const CDATA: &str = "<![CDATA[";
const CDATA_END: &str = "]]>";

/// The kind of stretch that `<!…`, `<?…` and `</` before anything but a
/// letter open: a doctype, or what a browser takes for a comment. It ends
/// with the first `>`, inside a quote too.
const DECLARATION: &str = ">";

/// The kind of stretch an end tag is, from its name to its `>`. It is read
/// like a tag, quotes and all, and a browser takes nothing in it for markup.
const END_TAG: &str = "</";

/// Whether a declaration opens at the `<` that `rest` starts with.
fn opens_declaration(rest: &str) -> bool {
    let bytes = rest.as_bytes();
    match bytes.get(1) {
        Some(b'!' | b'?') => true,
        Some(b'/') => !bytes.get(2).is_some_and(u8::is_ascii_alphabetic),
        _ => false,
    }
}

/// Where the end tag of `name` (lower case) starts at or behind `from`, the
/// way a browser reads one: `</name`, and then a space, a `/` or a `>`.
/// `</names>` ends nothing. The end of the document when there is none.
fn end_tag(doc: &str, from: usize, name: &str) -> usize {
    let close = format!("</{name}");
    let mut at = from;
    while let Some(off) = find_ci(&doc[at..], &close) {
        let found = at + off;
        match doc.as_bytes().get(found + close.len()) {
            Some(next) if !(next.is_ascii_whitespace() || matches!(next, b'/' | b'>')) => {
                at = found + close.len();
            }
            _ => return found,
        }
    }
    doc.len()
}

/// Where the stretches of text end that are open while a document is read:
/// one place for each kind, kept until the reader is past it, so no stretch
/// of the document is searched twice for the same end.
#[derive(Default)]
struct Ends(Vec<(&'static str, usize)>);

impl Ends {
    /// The end of the stretch of this `kind` that starts at `from`, found by
    /// `find` where it is not known yet. Where one of that kind is open
    /// already, this is part of it and ends with it.
    fn of(&mut self, kind: &'static str, from: usize, find: impl FnOnce(usize) -> usize) -> usize {
        if let Some(entry) = self.0.iter_mut().find(|(known, _)| *known == kind) {
            if entry.1 < from {
                entry.1 = find(from);
            }
            return entry.1;
        }
        let end = find(from);
        self.0.push((kind, end));
        end
    }

    /// The first end behind `start`, or `len`, the end of the document.
    fn next(&self, start: usize, len: usize) -> usize {
        self.0
            .iter()
            .map(|(_, end)| *end)
            .filter(|end| *end > start)
            .min()
            .unwrap_or(len)
    }
}

/// What a document holds, as far as one reading of it goes.
struct Markup {
    /// Every opening tag, in order.
    tags: Vec<Tag>,
    /// The document reads two ways, and this reading followed one of them:
    /// see [`read_markup`]. Its page is taken to hold script.
    ambiguous: bool,
}

/// Every opening tag of a document, in order: see [`read_markup`].
fn tags(doc: &str) -> Vec<Tag> {
    read_markup(doc).tags
}

/// Read the tags of a document. Comments are skipped, and so is the text of a
/// `script` element. A `style` tag carries the text of its element as `raw`.
///
/// What an element holds is text to a browser in one place and markup in
/// another: a `<!--` inside a `<textarea>` opens no comment, and a `<style>`
/// inside a drawing holds elements, script among them. This reader does not
/// know which place it is in, so it reads both ways. All of the document is
/// read as markup, so a tag written into a text area is named, though a
/// browser takes it for text. And what opens inside an element that may hold
/// text (`TEXT_HOLDERS`), inside a `CDATA` stretch, a declaration or an end
/// tag, is followed no further than the end of that stretch: a comment, a
/// tag with its quotes, and the text of a script all stop there, and the
/// reader goes on behind it. So nothing written into text hides what follows
/// it.
///
/// Where nothing is cut this way, every reading of the document gives the
/// same tags, and this one names more than a browser follows and never less.
/// Where something is cut, there are two readings from there on: the text
/// was text and the thing ended with it, or the text was none and the thing
/// went on. This reader follows the first. Of the second it keeps what it
/// can, the attributes of a tag that was cut, and it says that the document
/// is `ambiguous`. The same holds for the text of a script that holds a
/// `<`, which is not read: a browser may take it for markup. No reading can
/// follow both to the end of a page in one pass, so the page is taken to
/// hold script: whichever way a browser reads it, script that is there
/// runs.
fn read_markup(doc: &str) -> Markup {
    let mut tags = Vec::new();
    let mut ambiguous = false;
    let mut ends = Ends::default();
    // How far, in all, tags are read on past an end that cut them: once the
    // length of the document. That keeps the reading one pass.
    let mut spare = doc.len();
    // Where the style sheet ends that was taken last. A `<style>` inside it is
    // part of it, and one behind it holds a sheet of its own, so every stretch
    // of the document is taken once at most.
    let mut sheet_end = 0;
    let mut at = 0;
    while let Some(off) = doc[at..].find('<') {
        let start = at + off;
        // Nothing that opens here is followed past the end of this part.
        let part = &doc[..ends.next(start, doc.len())];
        let cut = part.len() < doc.len();
        let rest = &part[start..];
        if rest.starts_with("<!--") {
            at = match comment_end(part, start + 4) {
                Some(end) => end,
                None => {
                    ambiguous |= cut;
                    part.len()
                }
            };
            continue;
        }
        // What these open is read as markup too, to where each of them ends.
        if rest.starts_with(CDATA) {
            ends.of(CDATA_END, start + CDATA.len(), |from| {
                doc[from..]
                    .find(CDATA_END)
                    .map_or(doc.len(), |off| from + off + CDATA_END.len())
            });
        }
        if opens_declaration(rest) {
            ends.of(DECLARATION, start + 2, |from| {
                doc[from..]
                    .find('>')
                    .map_or(doc.len(), |off| from + off + 1)
            });
        } else if rest.starts_with("</") {
            // Read from its `/` as a tag is from its `<`: the same letters end it.
            ends.of(END_TAG, start + 2, |from| match open_tag(part, start + 1) {
                Some(tag) => {
                    ambiguous |= cut && !tag.closed;
                    tag.end
                }
                None => from,
            });
        }
        let Some(mut tag) = open_tag(part, start) else {
            at = start + 1;
            continue;
        };
        at = tag.end;
        if cut && !tag.closed {
            // The text it may stand in ended before the tag did. Where that
            // was no text, the tag goes on: `<button title="</style>"
            // onclick="…">` behind a `<style>` that a text area holds. Its
            // name and attributes are read to its own end. The reader goes on
            // from the cut all the same.
            ambiguous = true;
            let mut reach = doc.len().min(part.len() + spare);
            while !doc.is_char_boundary(reach) {
                reach -= 1;
            }
            if let Some(whole) = open_tag(&doc[..reach], start) {
                spare -= whole.end - part.len();
                tag.name = whole.name;
                tag.attrs = whole.attrs;
            }
        }
        let holder = TEXT_HOLDERS.iter().copied().find(|name| *name == tag.name);
        if let Some(name) = holder {
            let stop = ends.of(name, at, |from| end_tag(doc, from, name));
            // `<style/>` and `<script/>` are empty elements in a drawing: no
            // text is taken from behind them, and what follows them is read.
            let closes_itself = doc[tag.start..tag.end].ends_with("/>");
            if name == "style" && !closes_itself && at > sheet_end {
                // A sheet inside other text is no longer than that text: what
                // follows a text area is no part of a sheet written into it,
                // and the `<style>` behind the text area holds its own.
                sheet_end = stop.min(part.len());
                tag.raw = Some(doc[at..sheet_end].to_string());
            }
            // What script says is not read. Where it holds a `<`, it reads
            // two ways as well: in a drawing that text is markup, and after
            // `<!--<script>` a browser ends it at a later `</script>`.
            if name == "script" && !closes_itself {
                let text = &doc[at..stop.min(part.len())];
                ambiguous |= stop > part.len() || text.contains('<');
                at += text.len();
            }
        }
        tags.push(tag);
    }
    Markup { tags, ambiguous }
}

/// The addresses of the style sheets an XML file asks for before its first
/// element (`<?xml-stylesheet href="…"?>`). A drawing can carry one.
fn style_sheet_instructions(doc: &str) -> Vec<String> {
    const OPEN: &str = "<?xml-stylesheet";
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(off) = find_ci(&doc[at..], OPEN) {
        let from = at + off + OPEN.len();
        let end = doc[from..]
            .find("?>")
            .map(|end| from + end)
            .unwrap_or(doc.len());
        let body = &doc[from..end];
        if let Some(href) = find_ci(body, "href") {
            let rest = body[href + "href".len()..].trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                let rest = rest.trim_start();
                let address = match rest.chars().next() {
                    Some(quote @ ('"' | '\'')) => rest[1..].split(quote).next().unwrap_or(""),
                    _ => rest.split_whitespace().next().unwrap_or(""),
                };
                out.push(decode_entities(address));
            }
        }
        at = end;
    }
    out
}

/// The `<title>` of a page, on one line.
fn page_title(doc: &str) -> String {
    let Some(open) = find_ci(doc, "<title") else {
        return String::new();
    };
    let Some(start) = doc[open..].find('>').map(|end| open + end + 1) else {
        return String::new();
    };
    let end = find_ci(&doc[start..], "</title")
        .map(|end| start + end)
        .unwrap_or(doc.len());
    let title = decode_entities(&doc[start..end]);
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    title.chars().take(120).collect()
}

// ---- Addresses ----------------------------------------------------------------

enum Target {
    /// Nothing, or the page itself.
    Nothing,
    /// A place on the same page.
    Fragment,
    /// Bytes written into the address itself.
    Data,
    /// `javascript:`: script written as an address.
    Script,
    /// Any other scheme, in lower case.
    Scheme(String),
    /// `//host/…`.
    Network,
    /// An absolute path.
    Outside,
    /// A relative address, with `/` between its parts.
    Local(String),
}

fn target(raw: &str) -> Target {
    // A browser drops tabs and line breaks from an address before it reads it.
    let cleaned: String = raw
        .chars()
        .filter(|ch| !matches!(ch, '\t' | '\n' | '\r'))
        .collect();
    let cleaned = cleaned.trim_matches(|ch: char| ch <= ' ');
    if cleaned.is_empty() {
        return Target::Nothing;
    }
    if cleaned.starts_with('#') {
        return Target::Fragment;
    }
    let slashed = cleaned.replace('\\', "/");
    if slashed.starts_with("//") {
        return Target::Network;
    }
    if let Some(colon) = cleaned.find(':') {
        let scheme = &cleaned[..colon];
        let is_scheme = scheme.starts_with(|ch: char| ch.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '-' | '.'));
        if is_scheme {
            let scheme = scheme.to_ascii_lowercase();
            return match scheme.as_str() {
                "data" => Target::Data,
                "javascript" => Target::Script,
                // One letter is a drive, not a scheme.
                _ if scheme.len() == 1 => Target::Outside,
                _ => Target::Scheme(scheme),
            };
        }
    }
    if slashed.starts_with('/') {
        return Target::Outside;
    }
    Target::Local(slashed)
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|pair| u8::from_str_radix(pair, 16).ok());
        match hex {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where a relative address in `from_file` points, as a path inside the
/// site. `None` when it leaves the folder.
fn inside(from_file: &str, address: &str) -> Option<String> {
    let path = address.split('#').next().unwrap_or("");
    let path = path.split('?').next().unwrap_or("");
    if path.is_empty() {
        return Some(from_file.to_string());
    }
    let decoded = percent_decode(path).replace('\\', "/");
    if decoded.contains('\0') {
        return None;
    }
    let mut parts: Vec<&str> = from_file.split('/').collect();
    parts.pop();
    for part in decoded.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    Some(parts.join("/"))
}

fn short(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > 100 {
        format!("{}…", flat.chars().take(100).collect::<String>())
    } else {
        flat
    }
}

// ---- The scan -----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Page,
    /// A drawing. A page shows one with `<img>`, where the browser runs no
    /// script in it and loads nothing for it. Opened as a document of its own
    /// it would run script, and it has no place for the policy line, so no
    /// link may lead to one.
    Markup,
    Style,
    Script,
}

/// Kinds of file that load nothing when a browser opens them: pictures,
/// fonts, sound, video and plain text.
const INERT: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "bmp", "woff", "woff2", "ttf", "otf",
    "mp3", "m4a", "ogg", "wav", "mp4", "webm", "pdf", "txt", "md", "csv", "json",
];

/// The extension of a file, in lower case. `None` for a name without one.
fn extension(file: &str) -> Option<String> {
    let name = file.rsplit('/').next().unwrap_or(file);
    let (stem, extension) = name.rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty()).then(|| extension.to_ascii_lowercase())
}

/// The kind of a file the check reads. `None` for every other file.
fn kind_of(file: &str) -> Option<Kind> {
    match extension(file)?.as_str() {
        "html" | "htm" => Some(Kind::Page),
        "svg" => Some(Kind::Markup),
        "css" => Some(Kind::Style),
        "js" | "mjs" => Some(Kind::Script),
        _ => None,
    }
}

/// A file the site may lead to: one the check reads, or one that loads
/// nothing. Any other kind (a page under another extension, a name without
/// one) could be shown as a page that nobody read.
fn usable(file: &str) -> bool {
    kind_of(file).is_some()
        || extension(file).is_some_and(|extension| INERT.contains(&extension.as_str()))
}

/// A file inside `root` that is a file of its own: no link, and still inside
/// the folder once every link on the way to it is resolved.
fn file_inside(root: &Path, file: &str) -> bool {
    let path = root.join(file);
    let plain = std::fs::symlink_metadata(&path)
        .map(|meta| meta.is_file() && !meta.file_type().is_symlink())
        .unwrap_or(false);
    plain
        && std::fs::canonicalize(&path)
            .map(|canon| canon.starts_with(root))
            .unwrap_or(false)
}

/// Every file of the folder, relative, with `/` between the parts. Links and
/// hidden entries are left out.
fn walk(root: &Path) -> Vec<String> {
    fn visit(dir: &Path, prefix: &str, depth: usize, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut names: Vec<(String, bool)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let kind = entry.file_type().ok()?;
                (!name.starts_with('.') && !kind.is_symlink()).then_some((name, kind.is_dir()))
            })
            .collect();
        names.sort();
        for (name, is_dir) in names {
            if out.len() >= MAX_FILES {
                return;
            }
            let file = format!("{prefix}{name}");
            if is_dir {
                if depth < MAX_DEPTH {
                    visit(&dir.join(&name), &format!("{file}/"), depth + 1, out);
                }
            } else {
                out.push(file);
            }
        }
    }
    let mut out = Vec::new();
    visit(root, "", 0, &mut out);
    out
}

enum Unread {
    TooLarge,
    NotText,
}

fn read_text(path: &Path) -> Result<String, Unread> {
    let size = std::fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    if size > MAX_FILE_BYTES {
        return Err(Unread::TooLarge);
    }
    let bytes = std::fs::read(path).map_err(|_| Unread::NotText)?;
    String::from_utf8(bytes).map_err(|_| Unread::NotText)
}

struct Scan<'a> {
    /// The folder, with every link on the way to it resolved.
    root: &'a Path,
    /// The files a page may lead to or load: the ones this check reads, and
    /// the ones that load nothing.
    files: &'a BTreeSet<String>,
    /// The file being read.
    file: String,
    broken: BTreeSet<BrokenLink>,
    remote: BTreeSet<RemoteUse>,
    /// The files that hold script.
    script: BTreeSet<String>,
    /// The files that ask for script as a module.
    modules: BTreeSet<String>,
}

impl Scan<'_> {
    fn note_broken(&mut self, target: &str) {
        if self.broken.len() < MAX_FINDINGS {
            self.broken.insert(BrokenLink {
                page: self.file.clone(),
                target: short(target),
            });
        }
    }

    fn note_remote(&mut self, found: String) {
        if self.remote.len() < MAX_FINDINGS {
            self.remote.insert(RemoteUse {
                file: self.file.clone(),
                found,
            });
        }
    }

    fn note_script(&mut self) {
        if self.script.len() < MAX_FINDINGS {
            self.script.insert(self.file.clone());
        }
    }

    fn note_module(&mut self) {
        if self.modules.len() < MAX_FINDINGS {
            self.modules.insert(self.file.clone());
        }
    }

    /// A file of the site: on disk inside the folder, and one this check
    /// covers. A hidden file, one past what the app reads, or one of a kind
    /// it cannot read is none, though it is on disk: a page that leads there
    /// would lead out of what was checked.
    fn has(&self, file: &str) -> bool {
        self.files.contains(file) && file_inside(self.root, file)
    }

    /// A link the person follows. It loads nothing by itself, so an address
    /// on the web is fine; one that should be a page of the site must exist.
    fn link(&mut self, raw: &str) {
        match target(raw) {
            Target::Nothing | Target::Fragment | Target::Data => {}
            Target::Script => self.note_script(),
            Target::Scheme(scheme) if scheme == "file" => self.note_broken(raw),
            Target::Scheme(_) => {}
            Target::Network | Target::Outside => self.note_broken(raw),
            Target::Local(address) => match inside(&self.file, &address) {
                // A drawing opened by a link is a document without the policy line.
                Some(file) if self.has(&file) && kind_of(&file) != Some(Kind::Markup) => {}
                _ => self.note_broken(raw),
            },
        }
    }

    /// Something the page loads by itself.
    fn resource(&mut self, what: &str, raw: &str) {
        match target(raw) {
            Target::Nothing | Target::Fragment | Target::Data => {}
            Target::Script => self.note_script(),
            Target::Scheme(_) | Target::Network | Target::Outside => {
                self.note_remote(format!("{what}: {}", short(raw)));
            }
            Target::Local(address) => match inside(&self.file, &address) {
                Some(file) if self.has(&file) => {}
                Some(_) => self.note_broken(raw),
                None => self.note_remote(format!("{what}: {}", short(raw))),
            },
        }
    }

    fn srcset(&mut self, what: &str, value: &str) {
        let mut in_data = false;
        for candidate in value.split(',') {
            // A comma inside a `data:` address is no boundary between two.
            if std::mem::take(&mut in_data) {
                continue;
            }
            let trimmed = candidate.trim();
            let address = trimmed.split_whitespace().next().unwrap_or("");
            if matches!(target(address), Target::Data) {
                in_data = !trimmed.contains(char::is_whitespace);
                continue;
            }
            self.resource(what, address);
        }
    }

    fn markup(&mut self, doc: &str) {
        for sheet in style_sheet_instructions(doc) {
            self.resource("<?xml-stylesheet href>", &sheet);
        }
        let read = read_markup(doc);
        // Whichever way a browser reads it, script that is there runs.
        if read.ambiguous {
            self.note_script();
        }
        for tag in read.tags {
            // Read without the prefix, see `local`.
            let name = local(&tag.name);
            for (attr, value) in &tag.attrs {
                // A prefix that is declared here is no attribute of that name.
                if attr.starts_with("xmlns:") {
                    continue;
                }
                let what = format!("<{} {attr}>", tag.name);
                match local(attr) {
                    "href" => match name {
                        "a" | "area" => self.link(value),
                        // Every relative address of the page would follow it.
                        "base" => self.note_remote(format!("{what}: {}", short(value))),
                        _ => self.resource(&what, value),
                    },
                    "src" | "poster" | "background" | "manifest" | "lowsrc" | "dynsrc"
                    | "formaction" => self.resource(&what, value),
                    "action" if name == "form" => self.resource(&what, value),
                    "data" if name == "object" => self.resource(&what, value),
                    "ping" => {
                        for address in value.split_whitespace() {
                            self.note_remote(format!("{what}: {}", short(address)));
                        }
                    }
                    "srcset" | "imagesrcset" => self.srcset(&what, value),
                    "style" => self.css(value),
                    on if on.starts_with("on") && on.len() > 2 => self.note_script(),
                    _ => {}
                }
            }
            if name == "meta" && tag.attr(EQUIV).is_some_and(is_refresh) {
                let content = tag.attr("content").unwrap_or("");
                if content.contains(';') || find_ci(content, "url").is_some() {
                    self.note_remote(format!("<meta http-equiv=\"refresh\">: {}", short(content)));
                }
            }
            if name == "script" && is_script_type(tag.attr("type")) {
                self.note_script();
                if is_module_type(tag.attr("type")) {
                    self.note_module();
                }
            }
            if let Some(attribute) = animated_address(&tag) {
                self.note_remote(format!(
                    "<{} attributeName=\"{}\">: an animation that changes an address",
                    tag.name,
                    short(&attribute)
                ));
            }
            if let Some(raw) = tag.raw.as_deref().filter(|_| name == "style") {
                self.css(raw);
            }
        }
    }

    /// A drawing: read like a page, and a document inside it counts as script.
    fn drawing(&mut self, doc: &str) {
        self.markup(doc);
        let embeds = tags(doc).iter().any(|tag| {
            EMBEDS.contains(&local(&tag.name))
                || tag.attrs.iter().any(|(attr, _)| local(attr) == "srcdoc")
        });
        if embeds {
            self.note_script();
        }
    }

    fn css(&mut self, text: &str) {
        let text = without_css_comments(text);
        let mut at = 0;
        while let Some(off) = find_ci(&text[at..], "@import") {
            let from = at + off + "@import".len();
            let rest = text[from..].trim_start();
            // The `url(…)` form is read below with every other `url(…)`.
            if !starts_with_ci(rest, "url(") {
                let address = match rest.chars().next() {
                    Some(quote @ ('"' | '\'')) => rest[1..].split(quote).next().unwrap_or(""),
                    _ => rest
                        .split(|ch: char| ch == ';' || ch.is_whitespace())
                        .next()
                        .unwrap_or(""),
                };
                self.resource("@import", address);
            }
            at = from;
        }
        let mut at = 0;
        while let Some(off) = find_ci(&text[at..], "url(") {
            let from = at + off + "url(".len();
            let end = text[from..]
                .find(')')
                .map(|close| from + close)
                .unwrap_or(text.len());
            let address = text[from..end]
                .trim()
                .trim_matches(|ch| ch == '"' || ch == '\'')
                .trim();
            self.resource("url()", address);
            at = end;
        }
    }
}

/// A name without its prefix. In a drawing a prefix is a way of writing and
/// nothing more: `s:script`, with `s` bound to the namespace of drawings, is
/// `script` to the browser, and `x:href`, with `x` bound to that of links, is
/// `href`. This reader does not follow what a prefix is bound to, so it takes
/// every prefix for one that counts. In a page, where a prefix means nothing,
/// that names more than the browser would follow, and never less.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

/// What puts a document of its own into a drawing. Such a document is read by
/// no check: script in it runs when the drawing is opened by itself.
const EMBEDS: &[&str] = &["foreignobject", "iframe", "object", "embed"];

/// Elements of a drawing that change an attribute of another one over time.
/// They run on a page that runs no script as well.
const ANIMATIONS: &[&str] = &[
    "set",
    "animate",
    "animatetransform",
    "animatemotion",
    "animatecolor",
];

/// Attributes that hold an address. An animation may change none of them: the
/// address it sets is read by no check, and a link changed that way can lead
/// to a drawing that runs script as a document of its own.
const ADDRESSES: &[&str] = &[
    "href",
    "src",
    "srcset",
    "action",
    "formaction",
    "data",
    "poster",
    "background",
    "ping",
    "manifest",
];

/// The attribute an animation changes, without a prefix (`xlink:href`), when
/// it is one that holds an address.
fn animated_address(tag: &Tag) -> Option<String> {
    if !ANIMATIONS.contains(&local(&tag.name)) {
        return None;
    }
    let named = tag.attr("attributename")?.trim().to_ascii_lowercase();
    let plain = named
        .rsplit(':')
        .next()
        .unwrap_or(&named)
        .trim()
        .to_string();
    ADDRESSES.contains(&plain.as_str()).then_some(named)
}

/// The types under which a browser runs a `<script>`, as the HTML standard
/// lists them (its "JavaScript MIME type essence" strings). The old ones
/// count: tried in Chromium, Firefox and WebKit, `text/javascript1.5` and
/// `text/livescript` run like `text/javascript`.
const SCRIPT_TYPES: &[&str] = &[
    "application/ecmascript",
    "application/javascript",
    "application/x-ecmascript",
    "application/x-javascript",
    "text/ecmascript",
    "text/javascript",
    "text/javascript1.0",
    "text/javascript1.1",
    "text/javascript1.2",
    "text/javascript1.3",
    "text/javascript1.4",
    "text/javascript1.5",
    "text/jscript",
    "text/livescript",
    "text/x-ecmascript",
    "text/x-javascript",
];

/// Only script is read as script. A data block (`application/ld+json`, a
/// template) is text the browser does not run, and so is a type with a
/// parameter (`text/javascript; charset=utf-8`): no browser runs that.
///
/// A page gets the line that runs script by this reading, so it must miss
/// nothing a browser runs. It names every type of the standard, and any
/// other that ends like one: that is more than a browser runs, never less.
fn is_script_type(kind: Option<&str>) -> bool {
    let kind = kind.unwrap_or("").trim().to_ascii_lowercase();
    kind.is_empty()
        || kind == "module"
        || SCRIPT_TYPES.contains(&kind.as_str())
        || kind.ends_with("javascript")
        || kind.ends_with("ecmascript")
        || kind.ends_with("jscript")
}

/// Script that a browser loads as a module. From a folder it loads none: a
/// module is fetched the way a page fetches from a server, and a folder is
/// none. Tried from `file://`: a module file runs in Firefox, and not in
/// Chromium or WebKit.
fn is_module_type(kind: Option<&str>) -> bool {
    kind.is_some_and(|kind| kind.trim().eq_ignore_ascii_case("module"))
}

/// Whether a page holds script, by the reading of the check: a `<script>`
/// element, an `on…` attribute or a `javascript:` address, or a page that
/// reads two ways (see [`read_markup`]). It decides which of the two lines
/// the page carries.
fn holds_script(page: &str) -> bool {
    let no_files = BTreeSet::new();
    let mut scan = Scan {
        root: Path::new(""),
        files: &no_files,
        file: String::new(),
        broken: BTreeSet::new(),
        remote: BTreeSet::new(),
        script: BTreeSet::new(),
        modules: BTreeSet::new(),
    };
    scan.markup(page);
    !scan.script.is_empty()
}

fn without_css_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("/*") {
        out.push_str(&rest[..open]);
        rest = match rest[open + 2..].find("*/") {
            Some(close) => &rest[open + 2 + close + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// Read every page, style sheet, script and picture of the folder. Nothing
/// is changed.
pub fn check_site(folder: &Path) -> SiteReport {
    let mut report = SiteReport::default();
    let Ok(root) = std::fs::canonicalize(folder) else {
        return report;
    };
    let files = walk(&root);
    let usable: BTreeSet<String> = files.iter().filter(|file| usable(file)).cloned().collect();
    let mut scan = Scan {
        root: &root,
        files: &usable,
        file: String::new(),
        broken: BTreeSet::new(),
        remote: BTreeSet::new(),
        script: BTreeSet::new(),
        modules: BTreeSet::new(),
    };
    let mut sealed = true;
    for file in files {
        let Some(kind) = kind_of(&file) else {
            continue;
        };
        scan.file = file.clone();
        let text = match read_text(&root.join(&file)) {
            Ok(text) => text,
            Err(unread) => {
                scan.note_remote(
                    match unread {
                        Unread::TooLarge => "the file is too large to check",
                        Unread::NotText => "the file is not UTF-8 text and cannot be checked",
                    }
                    .to_string(),
                );
                if kind == Kind::Page {
                    sealed = false;
                    report.pages.push(SitePage {
                        title: file.clone(),
                        file,
                    });
                }
                continue;
            }
        };
        match kind {
            Kind::Page => {
                // Read as the seal read it, without the app's line: a page is
                // on `script` exactly when its line is the one with script.
                match without_the_line(&text) {
                    Some((page, _)) => scan.markup(&page),
                    None => scan.markup(&text),
                }
                sealed &= is_sealed(&text);
                // Written somewhere this reader sees no tag, and a browser may.
                let read = tags(&text)
                    .iter()
                    .filter(|tag| tag.attr(EQUIV).is_some())
                    .count();
                if count_ci(&text, EQUIV) > read {
                    scan.note_remote(
                        "http-equiv: written where the app cannot read it. Such a line can \
send the browser to another address"
                            .to_string(),
                    );
                }
                let title = page_title(&text);
                report.pages.push(SitePage {
                    title: if title.is_empty() {
                        file.clone()
                    } else {
                        title
                    },
                    file,
                });
            }
            Kind::Markup => scan.drawing(&text),
            Kind::Style => scan.css(&text),
            // What script does is not read; the page that asks for it is named.
            Kind::Script => {}
        }
    }
    // The index first, then the pages by name.
    report
        .pages
        .sort_by(|a, b| (a.file != INDEX, &a.file).cmp(&(b.file != INDEX, &b.file)));
    // The first page is one this check read. One that is on disk past what the
    // check reads is no first page: it would open without having been read.
    let index_was_read = report.pages.first().is_some_and(|page| page.file == INDEX);
    if index_was_read && file_inside(&root, INDEX) {
        report.index = Some(folder.join(INDEX).to_string_lossy().into_owned());
        report.title = report
            .pages
            .first()
            .map(|page| page.title.clone())
            .unwrap_or_default();
    }
    report.broken = scan.broken.into_iter().collect();
    report.remote = scan.remote.into_iter().collect();
    report.script = scan.script.into_iter().collect();
    report.modules = scan.modules.into_iter().collect();
    report.sealed = !report.pages.is_empty() && sealed;
    report
}

// ---- The seal -----------------------------------------------------------------

/// The attribute a page uses to tell the browser what a server would: the
/// policy, and also a move to another address.
const EQUIV: &str = "http-equiv";

/// The app's line, as it stands in a page: the character set the file is in,
/// and a policy. The character set comes first and is the one the file was
/// read in, so the browser reads the page as this check did.
fn line_with(policy: &str) -> String {
    format!(
        "<meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">"
    )
}

/// The line of a page without script.
pub fn policy_line() -> String {
    line_with(POLICY)
}

/// The line of a page that holds script.
pub fn policy_line_with_script() -> String {
    line_with(POLICY_WITH_SCRIPT)
}

/// The line that fits a page: the one that runs its script when it holds
/// script, and the one that runs none when it holds none. The page is read
/// without the app's line and with all that stands before it, see
/// [`without_the_line`]: the seal and every check of it read the same text.
fn line_for(page: &str) -> String {
    if holds_script(page) {
        policy_line_with_script()
    } else {
        policy_line()
    }
}

/// How often `needle` (lower case) stands in `text`, whatever the case there.
fn count_ci(text: &str, needle: &str) -> usize {
    let mut count = 0;
    let mut at = 0;
    while let Some(off) = find_ci(&text[at..], needle) {
        count += 1;
        at += off + needle.len();
    }
    count
}

/// Where the app's line goes: at the very top, after a byte order mark and a
/// doctype that stands first.
///
/// Nothing the page holds stands before that place, so nothing can keep the
/// line from the browser: no comment, title or text area that swallows it,
/// and no element that would put it into the body, where a policy does not
/// count. The browser opens the head for it; the `<html>` and `<head>` of the
/// page that follow add their attributes and change nothing else. Only what a
/// browser skips before a doctype is skipped here.
///
/// A doctype ends at its first `>`, also inside a quoted identifier
/// (`<!DOCTYPE html SYSTEM 'x>y'>`): a browser ends it there as well, and
/// reads the rest as text. So the line after that `>` is outside the doctype
/// for every reader.
fn seal_at(html: &str) -> usize {
    let bom = html
        .strip_prefix('\u{feff}')
        .map_or(0, |_| '\u{feff}'.len_utf8());
    let rest = &html[bom..];
    let blank = rest.len()
        - rest
            .trim_start_matches([' ', '\t', '\n', '\r', '\x0c'])
            .len();
    if starts_with_ci(&rest[blank..], "<!doctype") {
        if let Some(end) = rest[blank..].find('>') {
            return bom + blank + end + 1;
        }
    }
    bom
}

/// The page carries one of the app's two lines where it belongs. Either one
/// keeps a page inside its folder: under the line without script a page runs
/// none, and under the line with script it runs its own. Which of the two
/// fits the page is the seal's to settle ([`seal_page`]), not a reason to
/// keep a site shut: a site sealed before script was allowed holds script
/// under the line without, and it opens. Every way to open a site seals it
/// first, and that gives each page the line that fits it.
fn carries_the_line(html: &str) -> bool {
    let rest = &html[seal_at(html)..];
    rest.starts_with(policy_line().as_str()) || rest.starts_with(policy_line_with_script().as_str())
}

/// A page that carries one of the app's two lines where the seal writes it:
/// the page without that line, and the line. What stands before the line (a
/// doctype) stays, and counts when the line is chosen: `<!DOCTYPE html SYSTEM
/// '<script>'>` names script to the reader of the check.
fn without_the_line(html: &str) -> Option<(String, String)> {
    let at = seal_at(html);
    [policy_line(), policy_line_with_script()]
        .into_iter()
        .find_map(|line| {
            let rest = html[at..].strip_prefix(line.as_str())?;
            Some((format!("{}{rest}", &html[..at]), line))
        })
}

/// Where the lines stand with which a page speaks to the browser as a server
/// would (`<meta http-equiv>`) and which the seal takes out: a policy of its
/// own, a character set, anything else. A move to another address stays: the
/// check names it, so the model is told and the page stays unsealed until it
/// is gone.
fn equiv_spans(html: &str) -> Vec<(usize, usize)> {
    tags(html)
        .into_iter()
        .filter(|tag| tag.name == "meta" && tag.attr(EQUIV).is_some_and(|value| !is_refresh(value)))
        .map(|tag| (tag.start, tag.end))
        .collect()
}

fn is_refresh(equiv: &str) -> bool {
    equiv.trim().eq_ignore_ascii_case("refresh")
}

/// The page with the app's line at its top, and no other line that speaks to
/// the browser as a server would. Sealing a sealed page changes nothing. A
/// page that gained or lost its script since it was sealed gets the other
/// line.
pub fn seal_page(html: &str) -> String {
    let at = seal_at(html);
    // A line the app wrote before goes first, whichever of the two it is.
    let rest = [policy_line(), policy_line_with_script()]
        .iter()
        .find_map(|line| html[at..].strip_prefix(line.as_str()))
        .unwrap_or(&html[at..]);

    let mut page = String::with_capacity(rest.len());
    let mut last = 0;
    for (start, end) in equiv_spans(rest) {
        page.push_str(&rest[last..start]);
        last = end;
    }
    page.push_str(&rest[last..]);

    // The line follows the page as it stands once those lines are out: a
    // handler on one of them is gone with it. What stands before the line
    // counts too, so that the check of the seal reads what was read here.
    let line = line_for(&format!("{}{page}", &html[..at]));
    let mut sealed = String::with_capacity(at + line.len() + page.len());
    sealed.push_str(&html[..at]);
    sealed.push_str(&line);
    sealed.push_str(&page);
    sealed
}

/// The page carries one of the app's two lines at its top, and nothing else
/// in it names `http-equiv`. The second part is read from the text as it is,
/// not from the tags this reader finds: a line that this reader missed and a
/// browser would follow keeps the page unsealed.
pub fn is_sealed(html: &str) -> bool {
    carries_the_line(html) && count_ci(html, EQUIV) == 1
}

/// Write the app's line into every page of the folder: the one that fits the
/// page. A page that carries it already is not written again. Gives the
/// number of pages written.
pub fn seal_site(folder: &Path) -> std::io::Result<usize> {
    let root = std::fs::canonicalize(folder)?;
    let mut written = 0;
    for file in walk(&root) {
        if kind_of(&file) != Some(Kind::Page) {
            continue;
        }
        let path = root.join(&file);
        let Ok(text) = read_text(&path) else {
            // The check names this page; it stays unsealed and the site shut.
            continue;
        };
        let sealed = seal_page(&text);
        if sealed != text {
            std::fs::write(&path, sealed)?;
            written += 1;
        }
    }
    Ok(written)
}

// ---- What a turn puts on disk ---------------------------------------------------

/// A file of a site as a turn may put it on disk, or why it does not go there.
/// `file` is its place in the site, with `/` between the parts.
///
/// The check of a site runs when the model stops. Until then a browser that
/// has the site open from an earlier turn would find whatever the model wrote:
/// a reload, or a click on a link, loads it. So nothing waits for the check
/// that a browser must not load:
///
/// - A page goes to disk with the app's line at its top: the line that runs
///   its script when it holds script, else the line that runs none. A page
///   that cannot be sealed, because something else in it names `http-equiv`,
///   is not written.
/// - A style sheet, a script file and plain text are written as they are. A
///   browser shows them as text when they are opened by themselves, and in a
///   page the line of the page decides what they may do.
/// - A drawing is not written as a file of its own. It has no place for the
///   line, and opened by itself it is a document that can run script and
///   load from anywhere, in more ways than a reader of text can rule out. A
///   drawing stands in its page, as inline `<svg>`, where the line holds it.
/// - A file of any other kind is not written. Opened by hand or by a link it
///   could be a page nobody read.
pub fn for_disk(file: &str, content: &str) -> Result<String, String> {
    let file = file.replace('\\', "/");
    let name = file.rsplit('/').next().unwrap_or(&file).to_string();
    match kind_of(&file) {
        Some(Kind::Page) => {
            let sealed = seal_page(content);
            if is_sealed(&sealed) {
                Ok(sealed)
            } else {
                Err(format!(
                    "{name} was not written. It names `http-equiv` outside its first line, \
which is the app's own: in a <meta> that sends the browser on by itself, or somewhere in its \
text or source. A browser could follow such a line. Write the page again without it."
                ))
            }
        }
        Some(Kind::Style | Kind::Script) => Ok(content.to_string()),
        Some(Kind::Markup) => Err(format!(
            "{name} was not written. In a site a drawing is part of its page: write it into \
the page as inline <svg>. A drawing in a file of its own can be opened by itself, where \
nothing holds back what it runs or loads."
        )),
        None if is_plain_text(&file) => Ok(content.to_string()),
        None => Err(format!(
            "{name} was not written. A site holds pages (.html), style sheets (.css) and \
plain text (.txt, .md, .json, .csv). A file of another kind could be opened as a page that \
nobody checked. Write it as one of those; draw a picture in its page as inline <svg>."
        )),
    }
}

/// How many entries of a folder are looked at for a link. A site has a few
/// dozen files; a folder past this is not looked through, and not written.
const MAX_ENTRIES_FOR_LINKS: usize = 5_000;

/// Whether a turn may write into the folder at all: it holds no link.
///
/// The rules of [`for_disk`] go by the kind of a file, and a kind is read
/// from a name. A link gives a file a second name: with `alias.html` a link
/// to `notes.txt`, plain text written to the second is a page under the
/// first, and no rule for one name sees the other. The model cannot make a
/// link; one that is there was put there. While it is, the turn writes
/// nothing, and says which entry it is.
///
/// A link is found by where it leads, not by what the system calls it, so a
/// junction counts like a symbolic link: an entry is one when resolving its
/// path gives another path, or none.
pub fn free_of_links(folder: &Path) -> Result<(), String> {
    fn visit(root: &Path, prefix: &str, left: &mut usize) -> Result<(), String> {
        let Ok(entries) = std::fs::read_dir(root.join(prefix)) else {
            return Ok(());
        };
        let mut names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        for name in names {
            if *left == 0 {
                return Err(
                    "Nothing was written. The folder of the site holds more files than can \
be looked through for links. Tell the person; do not try again."
                        .to_string(),
                );
            }
            *left -= 1;
            let place = format!("{prefix}{name}");
            let path = root.join(&place);
            let straight = std::fs::canonicalize(&path).is_ok_and(|canon| canon == path);
            if !straight {
                return Err(format!(
                    "Nothing was written. {place} in the folder of the site is a link. A link \
shows one file under another name, so a page could be written past the check. This turn \
writes nothing while the link is there. Tell the person to remove it; do not try again."
                ));
            }
            if path.is_dir() {
                visit(root, &format!("{place}/"), left)?;
            }
        }
        Ok(())
    }
    // A folder that is not there holds no link; the write itself says the rest.
    let Ok(root) = std::fs::canonicalize(folder) else {
        return Ok(());
    };
    visit(&root, "", &mut MAX_ENTRIES_FOR_LINKS.clone())
}

/// Kinds of file a turn can write and a browser shows as text.
const PLAIN_TEXT: &[&str] = &["txt", "md", "csv", "json"];

fn is_plain_text(file: &str) -> bool {
    extension(file).is_some_and(|extension| PLAIN_TEXT.contains(&extension.as_str()))
}

/// Seal the folder, then read it. A page that could not be sealed shows in
/// the report as a site that is not sealed.
pub fn seal_and_check(folder: &Path) -> SiteReport {
    let _ = seal_site(folder);
    check_site(folder)
}

/// The index with the site's own style sheets written into it, for the small
/// preview in the chat, which loads no file. `None` without an index.
pub fn preview_html(folder: &Path) -> Option<String> {
    let root = std::fs::canonicalize(folder).ok()?;
    if !file_inside(&root, INDEX) {
        return None;
    }
    let html = read_text(&root.join(INDEX)).ok()?;
    let mut out = String::with_capacity(html.len());
    let mut last = 0;
    for tag in tags(&html) {
        let is_sheet = tag.name == "link"
            && tag.attr("rel").is_some_and(|rel| {
                rel.split_whitespace()
                    .any(|r| r.eq_ignore_ascii_case("stylesheet"))
            });
        if !is_sheet {
            continue;
        }
        let sheet = tag
            .attr("href")
            .and_then(|href| match target(href) {
                Target::Local(address) => inside(INDEX, &address),
                _ => None,
            })
            .filter(|file| kind_of(file) == Some(Kind::Style) && file_inside(&root, file))
            .and_then(|file| read_text(&root.join(file)).ok())
            // A sheet cannot be allowed to end the element it is written into.
            .filter(|css| find_ci(css, "</style").is_none());
        if let Some(css) = sheet {
            // A page can name one sheet a thousand times.
            if out.len() + css.len() + html.len() > MAX_PREVIEW_BYTES {
                return None;
            }
            out.push_str(&html[last..tag.start]);
            out.push_str("<style>");
            out.push_str(&css);
            out.push_str("</style>");
            last = tag.end;
        }
    }
    out.push_str(&html[last..]);
    (out.len() <= MAX_PREVIEW_BYTES).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const NAV: &str = r#"<nav><a href="index.html">Home</a> <a href="about.html">About</a>
<a href="./products.html?sort=new#top">Products</a> <a href="contact.html">Contact</a></nav>"#;

    fn page(title: &str, body: &str) -> String {
        format!(
            "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
<title>{title}</title>\n<link rel=\"stylesheet\" href=\"styles.css\">\n</head>\n\
<body>\n{NAV}\n{body}\n</body>\n</html>\n"
        )
    }

    /// A four-page site that is as the instruction asks.
    fn good_site() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| fs::write(dir.path().join(name), text).unwrap();
        write(INDEX, &page("Maison Lune", "<h1>Furniture</h1>"));
        write("about.html", &page("About", "<p>Since 1837.</p>"));
        write(
            "products.html",
            &page(
                "Products",
                r##"<svg viewBox="0 0 10 10" xmlns="http://www.w3.org/2000/svg"><use href="#leg"/></svg>
<h2>References</h2><a href="https://example.org/oak">Oak</a> <a href="mailto:shop@example.org">Mail</a>
<a href="tel:+491234">Call</a> <a href="#top">Up</a>"##,
            ),
        );
        write("contact.html", &page("Contact", "<p>Write to us.</p>"));
        write(
            "styles.css",
            "body { font-family: system-ui; background: url(\"data:image/svg+xml,%3Csvg \
xmlns='http://www.w3.org/2000/svg'%3E%3C/svg%3E\"); }\n.hero { fill: url(#gold); }\n",
        );
        dir
    }

    fn checked(dir: &tempfile::TempDir) -> SiteReport {
        seal_and_check(dir.path())
    }

    fn with_page(body: &str) -> SiteReport {
        let dir = good_site();
        fs::write(dir.path().join("about.html"), page("About", body)).unwrap();
        checked(&dir)
    }

    fn found(report: &SiteReport) -> Vec<&str> {
        report.remote.iter().map(|r| r.found.as_str()).collect()
    }

    fn targets(report: &SiteReport) -> Vec<&str> {
        report.broken.iter().map(|b| b.target.as_str()).collect()
    }

    #[test]
    fn a_site_as_asked_for_may_open() {
        let dir = good_site();
        let report = checked(&dir);

        assert_eq!(report.broken, vec![]);
        assert_eq!(report.remote, vec![]);
        assert!(report.sealed);
        assert!(report.may_open());
        assert_eq!(
            report.index.as_deref(),
            Some(dir.path().join(INDEX).to_string_lossy().as_ref())
        );
        assert_eq!(report.title, "Maison Lune");
        let files: Vec<&str> = report.pages.iter().map(|p| p.file.as_str()).collect();
        assert_eq!(
            files,
            ["index.html", "about.html", "contact.html", "products.html"],
            "the index first, then by name"
        );
        assert_eq!(report.pages[3].title, "Products");
        assert_eq!(report.fix_request(dir.path()), None);
    }

    #[test]
    fn links_are_read_in_every_way_they_are_written() {
        let report = with_page(
            r#"<a href='contact.html'>single</a> <a href=products.html>bare</a>
<A HREF="INDEX.HTML#x">upper</A> <a href="sub/../about.html">up and down</a>
<a href="about%2Ehtml">escaped</a> <a href="">here</a> <a href="?page=2">same page</a>
<a
   href = "contact.html" >spaced</a>
<!-- <a href="gone-in-a-comment.html">no link</a> -->
<a href="missing.html">missing</a> <a href="team/">a folder</a>"#,
        );

        // Whether INDEX.HTML finds index.html is the file system's to say, so
        // that link is left out of the comparison.
        let broken: Vec<&str> = targets(&report)
            .into_iter()
            .filter(|target| *target != "INDEX.HTML#x")
            .collect();
        assert_eq!(broken, ["missing.html", "team/"]);
        assert_eq!(report.remote, vec![]);
        assert!(!report.may_open());
    }

    #[test]
    fn a_link_that_leaves_the_folder_is_broken() {
        let report = with_page(
            r#"<a href="/about.html">root</a> <a href="../secret.html">up</a>
<a href="file:///etc/passwd">file</a> <a href="//example.org/x">no scheme</a>
<a href="C:\Users\me\x.html">drive</a>"#,
        );
        assert_eq!(
            targets(&report),
            [
                "../secret.html",
                "//example.org/x",
                "/about.html",
                "C:\\Users\\me\\x.html",
                "file:///etc/passwd"
            ]
        );
        assert_eq!(report.remote, vec![], "a link loads nothing by itself");
    }

    #[test]
    fn everything_a_page_would_load_from_outside_is_named() {
        let report = with_page(
            r#"<link rel="stylesheet" href="https://fonts.example/css">
<script src="https://cdn.example/app.js"></script>
<img src="//img.example/a.png" srcset="b.png 1x, https://img.example/c.png 2x">
<video poster="http://v.example/p.jpg"></video>
<object data="https://o.example/x.swf"></object>
<iframe src="https://maps.example/embed"></iframe>
<form action="https://post.example/send"><button formaction="https://post.example/b">x</button></form>
<a href="contact.html" ping="https://track.example/p">tracked</a>
<base href="https://elsewhere.example/">
<meta http-equiv="refresh" content="0; url=https://go.example/">
<img src="https&#58;//entity.example/x.png">
<img src="ht
tps://split.example/x.png">
<svg><image href="https://svg.example/i.png"/><use xlink:href="https://svg.example/s.svg#a"/></svg>
<body background="/abs/bg.png">"#,
        );

        let remote = found(&report);
        for part in [
            "<link href>: https://fonts.example/css",
            "<script src>: https://cdn.example/app.js",
            "<img src>: //img.example/a.png",
            "<img srcset>: https://img.example/c.png",
            "<video poster>: http://v.example/p.jpg",
            "<object data>: https://o.example/x.swf",
            "<iframe src>: https://maps.example/embed",
            "<form action>: https://post.example/send",
            "<button formaction>: https://post.example/b",
            "<a ping>: https://track.example/p",
            "<base href>: https://elsewhere.example/",
            "<meta http-equiv=\"refresh\">: 0; url=https://go.example/",
            "<img src>: https://entity.example/x.png",
            "<img src>: ht tps://split.example/x.png",
            "<image href>: https://svg.example/i.png",
            "<use xlink:href>: https://svg.example/s.svg#a",
            "<body background>: /abs/bg.png",
        ] {
            assert!(remote.contains(&part), "missing: {part}\nin: {remote:#?}");
        }
        // The picture of the site that is not there is a broken address, not a remote one.
        assert_eq!(targets(&report), ["b.png"]);
        assert!(!report.may_open());
    }

    #[test]
    fn style_is_read_in_a_sheet_in_a_block_and_in_an_attribute() {
        let dir = good_site();
        fs::write(
            dir.path().join("styles.css"),
            "@import url(https://fonts.example/a.css);\n@import \"https://fonts.example/b.css\";\n\
@import 'print.css';\n/* @import 'https://in.a.comment/x.css'; */\n\
@font-face { src: URL( 'https://fonts.example/f.woff2' ); }\n\
.a { background: url(pattern.svg); }\n.b { background: url(\\68ttps://esc.example/x.png); }\n",
        )
        .unwrap();
        fs::write(dir.path().join("print.css"), "p { color: #000; }").unwrap();
        fs::write(
            dir.path().join("about.html"),
            page(
                "About",
                r#"<style>.c { background: url("https://block.example/c.png") }</style>
<p style="background:url(https://attr.example/d.png)">x</p>"#,
            ),
        )
        .unwrap();
        let report = checked(&dir);

        let remote: Vec<(&str, &str)> = report
            .remote
            .iter()
            .map(|r| (r.file.as_str(), r.found.as_str()))
            .collect();
        for part in [
            ("styles.css", "url(): https://fonts.example/a.css"),
            ("styles.css", "@import: https://fonts.example/b.css"),
            ("styles.css", "url(): https://fonts.example/f.woff2"),
            ("styles.css", "url(): \\68ttps://esc.example/x.png"),
            ("about.html", "url(): https://block.example/c.png"),
            ("about.html", "url(): https://attr.example/d.png"),
        ] {
            assert!(remote.contains(&part), "missing: {part:?}\nin: {remote:#?}");
        }
        assert!(
            !remote
                .iter()
                .any(|(_, found)| found.contains("in.a.comment")),
            "a comment loads nothing"
        );
        // A sheet of the site that is there is fine; a picture that is not is broken.
        assert_eq!(targets(&report), ["pattern.svg"]);
    }

    #[test]
    fn script_is_named_wherever_it_stands_and_its_page_carries_the_line_that_runs_it() {
        let dir = good_site();
        fs::write(dir.path().join("app.js"), "document.title = 'Oak'\n").unwrap();
        let write = |name: &str, body: &str| {
            fs::write(dir.path().join(name), page(name, body)).unwrap();
        };
        write("about.html", "<script src=\"app.js\"></script>");
        write("contact.html", "<button onclick=\"go()\">go</button>");
        write(
            "products.html",
            "<a href=\"javascript:void(0)\">run</a>\
<script type=\"application/ld+json\">{\"@context\": \"https://schema.org\"}</script>",
        );
        let report = checked(&dir);

        // A block of data is no script. The file of script itself is not
        // named: the page that asks for it is.
        assert_eq!(
            report.script,
            ["about.html", "contact.html", "products.html"]
        );
        assert!(report.modules.is_empty());
        assert!(report.remote.is_empty());
        assert!(report.sealed);
        assert!(report.may_open());
        // Script is the person's to ask for: none of it goes back to the model.
        assert_eq!(report.fix_request(dir.path()), None);

        // Each page carries the line that fits it.
        let on_disk = |name: &str| fs::read_to_string(dir.path().join(name)).unwrap();
        for name in ["about.html", "contact.html", "products.html"] {
            assert!(on_disk(name).contains(POLICY_WITH_SCRIPT), "{name}");
        }
        assert!(on_disk(INDEX).contains(POLICY));
        assert!(!on_disk(INDEX).contains(POLICY_WITH_SCRIPT));
    }

    #[test]
    fn nothing_written_into_text_hides_what_follows_it() {
        // A browser takes the `<style>` for text of the text area, and loads
        // the picture behind it.
        let report =
            with_page("<textarea><style></textarea><img src=\"https://cdn.example/a.png\">");
        assert_eq!(found(&report), ["<img src>: https://cdn.example/a.png"]);
        // It runs the script behind a title that holds such text.
        let report = with_page("<title><style></title><script type=\"module\">go()</script>");
        assert_eq!(report.script, ["about.html"]);
        assert_eq!(report.modules, ["about.html"]);
        // A comment that opens in a text area ends with the text area.
        let report = with_page("<textarea><!--</textarea><a href=\"missing.html\">gone</a>");
        assert_eq!(targets(&report), ["missing.html"]);
        // In a drawing a style sheet holds elements: the script in it runs.
        let report = with_page("<svg><style><script>go()</script></style></svg>");
        assert_eq!(report.script, ["about.html"]);
        // A quote that opens in a text area is no quote, and closes nothing
        // behind it.
        let report =
            with_page("<textarea><a title=\"</textarea><img src=\"https://cdn.example/a.png\">\">");
        assert_eq!(found(&report), ["<img src>: https://cdn.example/a.png"]);
        // A declaration ends at its first `>`, inside a quote too.
        let report = with_page("<!x <a title=\"> <img src=\"https://cdn.example/a.png\"> \">");
        assert_eq!(found(&report), ["<img src>: https://cdn.example/a.png"]);
        // A sheet written into a text area is no longer than the text area:
        // what follows is no part of it, and names nothing a sheet would load.
        let report = with_page(
            "<textarea><style></textarea><script>const label = 'url(https://example.org)';</script>",
        );
        assert!(report.remote.is_empty());
        assert!(report.may_open());
        // The `<style>` behind the text area holds a sheet of its own, and
        // that one is read.
        let report = with_page(
            "<textarea><style></textarea><style>body{background:url(https://cdn.example/a.png)}</style>",
        );
        assert_eq!(found(&report), ["url(): https://cdn.example/a.png"]);
        // A tag that such a sheet seems to end in is read whole as well.
        let report = with_page(
            "<textarea><style></textarea><img title=\"</style>\" src=\"https://cdn.example/a.png\">",
        );
        assert_eq!(found(&report), ["<img src>: https://cdn.example/a.png"]);
        // Script text ends at `</script>`, not at a word that starts like it.
        let report = with_page(
            "<script>var a = \"</scripts>\"; var b = '<img src=\"https://cdn.example/a.png\">'</script>",
        );
        assert_eq!(report.script, ["about.html"]);
        assert!(report.remote.is_empty());
    }

    #[test]
    fn a_page_that_reads_two_ways_is_taken_to_hold_script() {
        // Something opens in text and does not end with it: a comment, a
        // quote, the text of a script, an end tag. Where the text is text it
        // ends there, and where it is none it goes on. A browser reads one
        // way, this reader cannot know which, and script that is there runs.
        for body in [
            "<textarea><!--</textarea><p>x</p>",
            "<title><a title=\"</title><p>x</p>",
            "<textarea><script></textarea><p>x</p>",
            "<textarea></p title=\"</textarea><p>x</p>",
            // The text of a block of data that holds a `<`: markup in a drawing.
            "<script type=\"application/ld+json\">{\"a\": \"1 < 2\"}</script>",
        ] {
            assert!(read_markup(body).ambiguous, "{body}");
            assert!(holds_script(body), "{body}");
            let sealed = seal_page(body);
            assert!(sealed.starts_with(&policy_line_with_script()), "{body}");
            assert!(is_sealed(&sealed), "{body}");
        }
        // Each of these ends inside the text it opened in, or stands in none.
        // Every reading of such a page gives the same tags.
        for body in [
            "<textarea><!-- a --></textarea><p>x</p>",
            "<title><a title=\"b\"></title><p>x</p>",
            "<textarea><script>go()</script></textarea>",
            "<!-- never ends",
            "<p title=\"never ends",
            "</p title=\"never ends",
            "<style>a > b {}</style><svg><title>x</title></svg>",
        ] {
            assert!(!read_markup(body).ambiguous, "{body}");
        }
        assert!(!holds_script("<textarea><!-- a --></textarea><p>x</p>"));
    }

    #[test]
    fn text_that_never_ends_is_read_in_one_pass() {
        // Tags that open text and close none of it. The end of a kind of text
        // is looked for once, one sheet is taken and not one for each tag,
        // and all tags together carry no more than twice the page (once as
        // they are cut, once read on): a page of a megabyte must not cost a
        // megabyte for each of its tags.
        let many = 50_000;
        let read = tags(&"<style>".repeat(many));
        assert_eq!(read.len(), many);
        assert_eq!(read.iter().filter(|tag| tag.raw.is_some()).count(), 1);
        for unit in [
            "<textarea><a x=</textarea/",
            "<title><!--",
            "<script/>",
            "<![CDATA[<b ",
            "<!-- a -->",
            "<!x ",
            "</a x=",
            "<a\"",
        ] {
            let page = unit.repeat(many);
            let read = tags(&page);
            assert!(read.len() <= 2 * many, "{unit}");
            let carried: usize = read
                .iter()
                .flat_map(|tag| &tag.attrs)
                .map(|(name, value)| name.len() + value.len())
                .sum();
            assert!(carried <= 2 * page.len(), "{unit}");
        }
    }

    #[test]
    fn script_written_as_a_module_goes_back_to_the_model_and_keeps_no_site_shut() {
        let dir = good_site();
        fs::write(dir.path().join("app.js"), "export const oak = 1\n").unwrap();
        let write = |name: &str, body: &str| {
            fs::write(dir.path().join(name), page(name, body)).unwrap();
        };
        write(
            "about.html",
            "<script type=\"Module\" src=\"app.js\"></script>",
        );
        write(
            "contact.html",
            "<script type=\"module\">import { oak } from './app.js'</script>",
        );
        write("products.html", "<script src=\"app.js\"></script>");
        let report = checked(&dir);

        assert_eq!(report.modules, ["about.html", "contact.html"]);
        // A module is script as well: its page is named with the others.
        assert_eq!(
            report.script,
            ["about.html", "contact.html", "products.html"]
        );
        assert!(report.may_open());
        let fix = report.fix_request(dir.path()).unwrap();
        assert!(fix.contains("about.html asks for script as a module"));
        assert!(fix.contains("contact.html asks for script as a module"));
        assert!(fix.contains("Write it as plain script"));
        assert!(!fix.contains("products.html"));
    }

    #[test]
    fn a_drawing_is_read_and_shown_but_never_linked() {
        let dir = good_site();
        fs::write(
            dir.path().join("logo.svg"),
            r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">
<image xlink:href="https://pic.example/p.png"/><script>fetch("https:" + "//pic.example/s")</script></svg>"#,
        )
        .unwrap();
        fs::write(
            dir.path().join("about.html"),
            page(
                "About",
                "<img src=\"logo.svg\" alt=\"\"><a href=\"logo.svg\">The logo</a>",
            ),
        )
        .unwrap();
        let report = checked(&dir);
        assert_eq!(
            found(&report),
            ["<image xlink:href>: https://pic.example/p.png"]
        );
        // Shown with <img> a browser runs nothing in it. Opened by a link it
        // is a document of its own, with script and without the policy line.
        assert_eq!(targets(&report), ["logo.svg"]);
        assert_eq!(report.script, ["logo.svg"]);
        assert!(report.sealed, "a drawing is no page and carries no line");
    }

    #[test]
    fn a_style_sheet_a_drawing_asks_for_is_read_too() {
        let dir = good_site();
        fs::write(
            dir.path().join("logo.svg"),
            r#"<?xml version="1.0"?>
<?xml-stylesheet type="text/css" href="https://pic.example/look.css"?>
<?xml-stylesheet href='styles.css'?>
<svg xmlns="http://www.w3.org/2000/svg"></svg>"#,
        )
        .unwrap();
        let report = checked(&dir);
        assert_eq!(
            found(&report),
            ["<?xml-stylesheet href>: https://pic.example/look.css"]
        );
        assert!(report.broken.is_empty(), "the site's own sheet is there");
    }

    #[test]
    fn an_animation_may_not_change_an_address() {
        // The link is harmless as written. The animation points it at a
        // drawing, which a browser opens as a document that runs its script.
        for body in [
            r##"<svg><a href="#"><set attributeName="href" to="img/a.svg" begin="0s"/><text>go</text></a></svg>"##,
            r##"<svg><a href="#"><animate attributeName="xlink:href" values="#;img/a.svg" dur="1s"/><text>go</text></a></svg>"##,
            r##"<svg><a href="#"><SET ATTRIBUTENAME=" HREF " to="img/a.svg"/><text>go</text></a></svg>"##,
            r##"<svg><image href="a.png"><animate attributeName="&#104;ref" to="https://example.com/x.png"/></image></svg>"##,
        ] {
            let report = with_page(body);
            assert!(
                found(&report)
                    .iter()
                    .any(|found| found.contains("an animation that changes an address")),
                "{body}: {:?}",
                found(&report)
            );
            assert!(!report.may_open(), "{body}");
        }
        // An animation of anything else is a drawing that moves.
        let report = with_page(
            r#"<svg><circle r="4"><animate attributeName="r" values="4;8;4" dur="2s" repeatCount="indefinite"/></circle>
<rect width="4" height="4"><set attributeName="fill" to="teal"/><animateTransform attributeName="transform" type="rotate" from="0" to="360" dur="4s"/></rect></svg>"#,
        );
        assert!(found(&report).is_empty(), "{:?}", found(&report));
        assert!(report.may_open());
    }

    #[test]
    fn a_page_leads_only_to_files_the_check_covers() {
        let dir = good_site();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        // On disk, every one of them. A browser would show the first five as
        // a page, and no check has read them.
        write(".draft.html", "<script>fetch('https://x.example')</script>");
        write(".cache/page.html", "<p>hidden folder</p>");
        write("a/b/c/d/e/f/g/h/deep.html", "<p>too deep</p>");
        write(
            "notes.xhtml",
            "<html xmlns=\"http://www.w3.org/1999/xhtml\"/>",
        );
        write(
            "LICENSE",
            "<html><script>fetch('https://x.example')</script>",
        );
        // These load nothing, or are read.
        write("notes.txt", "plain");
        write("photo.PNG", "not really a picture");
        write(
            "sub/more.html",
            "<!doctype html><html><head><title>More</title></head><body>\
<a href=\"../index.html\">Home</a></body></html>",
        );
        write(
            "about.html",
            &page(
                "About",
                r#"<a href=".draft.html">1</a> <a href=".cache/page.html">2</a>
<a href="a/b/c/d/e/f/g/h/deep.html">3</a> <a href="notes.xhtml">4</a> <a href="LICENSE">5</a>
<a href="notes.txt">6</a> <img src="photo.PNG" alt=""> <a href="sub/more.html">7</a>
<iframe src="notes.xhtml"></iframe>"#,
            ),
        );

        let report = checked(&dir);
        assert_eq!(
            targets(&report),
            [
                ".cache/page.html",
                ".draft.html",
                "LICENSE",
                "a/b/c/d/e/f/g/h/deep.html",
                "notes.xhtml"
            ]
        );
        assert!(report.remote.is_empty());
        assert!(!report.may_open());

        // Without those links the same folder opens: a file no page leads to
        // is not part of the site.
        write(
            "about.html",
            &page("About", "<a href=\"notes.txt\">Notes</a>"),
        );
        assert!(checked(&dir).may_open());
    }

    #[test]
    fn a_kind_is_told_by_the_extension_of_the_file_name() {
        assert_eq!(extension("a.b/page.HTML").as_deref(), Some("html"));
        assert_eq!(extension("a.b/README"), None);
        assert_eq!(extension(".htaccess"), None);
        assert_eq!(extension("name."), None);
        assert!(usable("art.svg") && usable("fonts/inter.woff2") && usable("notes.txt"));
        assert!(!usable("notes.xhtml") && !usable("feed.xml") && !usable("LICENSE"));
    }

    #[test]
    fn no_index_no_site() {
        let dir = good_site();
        fs::remove_file(dir.path().join(INDEX)).unwrap();
        let report = checked(&dir);

        assert_eq!(report.index, None);
        assert_eq!(report.title, "");
        assert!(!report.may_open());
        let pages: Vec<&str> = report.broken.iter().map(|b| b.page.as_str()).collect();
        assert_eq!(pages, ["about.html", "contact.html", "products.html"]);
        assert!(
            targets(&report)
                .iter()
                .all(|target| *target == "index.html"),
            "every page still links to the index that is gone"
        );
        let fix = report.fix_request(dir.path()).unwrap();
        assert!(fix.contains("index.html is missing in"));
        assert!(fix.contains(&dir.path().display().to_string()));

        let empty = tempfile::tempdir().unwrap();
        let report = seal_and_check(empty.path());
        assert!(!report.sealed && !report.may_open());
        let gone = seal_and_check(&empty.path().join("never-written"));
        assert_eq!(gone, SiteReport::default());
    }

    #[test]
    fn may_open_needs_all_four() {
        let good = SiteReport {
            index: Some("/x/index.html".into()),
            sealed: true,
            ..SiteReport::default()
        };
        assert!(good.may_open());
        assert!(!SiteReport {
            index: None,
            ..good.clone()
        }
        .may_open());
        assert!(!SiteReport {
            broken: vec![BrokenLink::default()],
            ..good.clone()
        }
        .may_open());
        assert!(!SiteReport {
            remote: vec![RemoteUse::default()],
            ..good.clone()
        }
        .may_open());
        let unsealed = SiteReport {
            sealed: false,
            ..good
        };
        assert!(!unsealed.may_open());
        // The seal is the app's to write: the model is not asked for it.
        assert_eq!(unsealed.fix_request(Path::new("/x")), None);
    }

    #[test]
    fn the_model_is_told_what_to_fix() {
        let report =
            with_page(r#"<a href="team.html">Team</a><img src="https://cdn.example/a.png">"#);
        let fix = report.fix_request(Path::new("/out/sites/shop")).unwrap();
        assert!(fix
            .contains("about.html points to \"team.html\". That is no file the site can link to"));
        assert!(fix.contains(
            "about.html would load from outside the folder (<img src>: https://cdn.example/a.png)"
        ));
        assert!(!fix.contains("index.html is missing"));
    }

    #[test]
    fn the_line_stands_before_everything_a_page_holds() {
        let line = policy_line();
        let sealed = seal_page("<!DOCTYPE html>\n<html lang=\"de\">\n<head>\n<title>x</title></head><body></body></html>");
        assert_eq!(
            sealed,
            format!("<!DOCTYPE html>{line}\n<html lang=\"de\">\n<head>\n<title>x</title></head><body></body></html>")
        );
        assert!(is_sealed(&sealed));
        assert_eq!(seal_page(&sealed), sealed, "twice changes nothing");

        // Nothing of the page is trusted to say where its head is: a `<head>`
        // inside a title or a comment is text to a browser, and a line
        // written after it would be text too.
        for html in [
            "<title><head></title><p>early</p>",
            "<!-- <head> --><html><head><title>x</title>",
            "<textarea><html><head></textarea>",
            "<HTML><HEAD data-x=\"a>b\"><TITLE>x</TITLE>",
        ] {
            let sealed = seal_page(html);
            assert_eq!(sealed, format!("{line}{html}"));
            assert!(is_sealed(&sealed));
        }
    }

    #[test]
    fn only_a_doctype_and_what_a_browser_skips_stand_before_the_line() {
        let line = policy_line();
        for (html, expected) in [
            ("<h1>Hi</h1>", format!("{line}<h1>Hi</h1>")),
            (
                "<!doctype html><html><body><p>x</p>",
                format!("<!doctype html>{line}<html><body><p>x</p>"),
            ),
            (
                " \n\t<!DocType html SYSTEM \"about:legacy-compat\">\n<html>",
                format!(" \n\t<!DocType html SYSTEM \"about:legacy-compat\">{line}\n<html>"),
            ),
            ("", line.clone()),
            (
                "\u{feff}<!doctype html><p>bom</p>",
                format!("\u{feff}<!doctype html>{line}<p>bom</p>"),
            ),
            // A doctype ends at its first `>`, also inside a quoted
            // identifier: a browser ends it there and reads the rest as text
            // (tried in Chromium, Firefox and WebKit, where the line after
            // that `>` is the policy of the page).
            (
                "<!DOCTYPE html SYSTEM 'x>y'><html><p>go</p>",
                format!("<!DOCTYPE html SYSTEM 'x>{line}y'><html><p>go</p>"),
            ),
            (
                "<!DOCTYPE html PUBLIC \"a>b\" 'c'><p>x</p>",
                format!("<!DOCTYPE html PUBLIC \"a>{line}b\" 'c'><p>x</p>"),
            ),
            // A doctype that does not stand first is none to a browser.
            (
                "<p>first</p><!doctype html>",
                format!("{line}<p>first</p><!doctype html>"),
            ),
            (
                "<!-- note --><!doctype html><p>x</p>",
                format!("{line}<!-- note --><!doctype html><p>x</p>"),
            ),
            // A space that is none in a page: the browser takes it for text,
            // and what follows text is in the body.
            (
                "\u{a0}<!doctype html><p>x</p>",
                format!("{line}\u{a0}<!doctype html><p>x</p>"),
            ),
        ] {
            let sealed = seal_page(html);
            assert_eq!(sealed, expected);
            assert!(is_sealed(&sealed));
            assert_eq!(seal_page(&sealed), sealed);
        }
    }

    #[test]
    fn a_page_carries_the_line_that_fits_it() {
        let plain = policy_line();
        let scripted = policy_line_with_script();
        assert!(POLICY.contains("script-src 'none'"));
        // Nothing but the script of the site itself differs between the two.
        assert_eq!(
            POLICY_WITH_SCRIPT.replace("script-src 'self' 'unsafe-inline'", "script-src 'none'"),
            POLICY
        );
        assert_ne!(plain, scripted);

        // Script in each of its forms asks for the line that runs it.
        for body in [
            "<script>go()</script>",
            "<script src=\"app.js\"></script>",
            "<button onclick=\"go()\">go</button>",
            "<a href=\"javascript:go()\">go</a>",
            "<svg><script>go()</script></svg>",
            // Old names of script that a browser still runs.
            "<script type=\"text/javascript1.5\">go()</script>",
            "<script type=\" Text/LiveScript \">go()</script>",
            "<script language=\"JavaScript1.2\">go()</script>",
            // Script behind text that looks like a tag: a browser opens no
            // style sheet and no comment inside these, and runs what follows.
            "<textarea><style></textarea><script>go()</script>",
            "<title><style></title><script>go()</script>",
            "<textarea><!--</textarea><script>go()</script>",
            "<noscript><style></noscript><script>go()</script>",
            "<textarea><style></textarea><svg onload=\"go()\"></svg>",
            // In a drawing a style sheet holds elements, and a browser runs
            // the script among them.
            "<svg><style><script>go()</script></style></svg>",
            // Text inside text, and text that ends behind the element it
            // opened in: each comment ends with the text area all the same.
            "<svg><title><textarea><!--</textarea><script>go()</script></title></svg>",
            "<svg><title><textarea></title><!--</textarea><script>go()</script></svg>",
            // A quote that opens in a text area is no quote.
            "<textarea><a title=\"</textarea><script>go()</script>\">",
            // `</titles>` ends no title, and `</textarea/` ends a text area.
            "<title>a</titles><!--</title><script>go()</script>",
            "<textarea><!--</textarea/><script>go()</script>",
            // A text area is none the less one for the `/` in its tag.
            "<textarea/><!--</textarea><script>go()</script>",
            // Text of a drawing, where a `<!--` opens no comment.
            "<svg><![CDATA[<!--]]><script>go()</script></svg>",
            // A declaration ends at its first `>`, whatever opened in it: a
            // quote, or a comment. In a page `<![CDATA[` is one too.
            "<!x <a title=\"> <script>go()</script> \">",
            "<?x <!-- > <script>go()</script> -->",
            "</ <!-- > <script>go()</script> -->",
            "<![CDATA[ <!-- ]]> <script>go()</script> -->",
            // An end tag is read like a tag: no comment opens in it.
            "</a title=\"x\" <!-- > <script>go()</script> -->",
            // A name runs to a space, a `/` or a `>`, and opens no quote.
            "<a\"title=\"x><script>go()</script>\">",
            // Under a name no element has, what stands inside is markup.
            "<script\"x><img src=\"a.png\" onerror=\"go()\"></script>",
            // A `<style>` that a text area holds is text, and the tag behind
            // the text area is whole, with its handler: the `</style>` in its
            // title ends nothing.
            "<textarea><style></textarea><button title=\"</style>\" onclick=\"go()\">go</button>",
            // A block of data is markup in a drawing: the handler in it runs.
            "<svg><script type=\"application/ld+json\"><img src=\"a.png\" onerror=\"go()\"></script></svg>",
            // After `<!--<script>` a block ends at a later `</script>`, and
            // the handler behind that one runs.
            "<script type=\"application/ld+json\"><!--<script></script>\
<a title='</script><img src=\"a.png\" onerror=\"go()\">'></script>",
        ] {
            let html = format!("<!doctype html><html><body>{body}</body></html>");
            let sealed = seal_page(&html);
            assert_eq!(
                sealed,
                format!("<!doctype html>{scripted}<html><body>{body}</body></html>"),
                "{body}"
            );
            assert!(is_sealed(&sealed), "{body}");
            assert_eq!(seal_page(&sealed), sealed, "{body}");
        }
        // A block of data and a word in the text are no script, and neither
        // is a type no browser runs.
        for body in [
            "<script type=\"application/ld+json\">{\"@context\": \"https://schema.org\"}</script>",
            "<p>onclick and javascript: are words here</p>",
            "<script type=\"text/javascript; charset=utf-8\">go()</script>",
            "<script type=\"text/vbscript\">go()</script>",
            "<style>p > a { color: red }</style><textarea>1 < 2, a<3</textarea>",
            // Script that a browser does not run either: in a comment of the
            // page, and in a comment that opens and ends inside a text area.
            "<!--</textarea><script>go()</script>-->",
            "<textarea><!--<script>go()</script>--></textarea>",
            // A name no element has is no script, and its text is not run.
            "<script\"x>go()</script>",
        ] {
            let html = format!("<!doctype html><html><body>{body}</body></html>");
            let sealed = seal_page(&html);
            assert_eq!(
                sealed,
                format!("<!doctype html>{plain}<html><body>{body}</body></html>"),
                "{body}"
            );
            assert!(is_sealed(&sealed), "{body}");
        }
        // A handler on a line the seal takes out is gone with that line.
        let sealed = seal_page(
            "<!doctype html><meta http-equiv=\"X-UA-Compatible\" content=\"IE=edge\" \
onload=\"go()\"><p>x</p>",
        );
        assert_eq!(sealed, format!("<!doctype html>{plain}<p>x</p>"));
        assert!(is_sealed(&sealed));

        // What stands before the line counts when the line is chosen: the
        // seal and the check of the seal read the same text.
        let raw = "<!DOCTYPE html SYSTEM '<script>'><p>x</p>";
        let sealed = seal_page(raw);
        assert_eq!(
            sealed,
            format!("<!DOCTYPE html SYSTEM '<script>{scripted}'><p>x</p>")
        );
        assert!(is_sealed(&sealed));
        assert_eq!(seal_page(&sealed), sealed);
        assert_eq!(for_disk("index.html", raw).unwrap(), sealed);
    }

    #[test]
    fn a_site_sealed_before_script_was_allowed_opens_and_gets_its_line_then() {
        let dir = good_site();
        let about = dir.path().join("about.html");
        // As the app sealed it then: script under the line that runs none.
        assert_eq!(seal_site(dir.path()).unwrap(), 4);
        let old = format!(
            "<!doctype html>{}<html><body><script>go()</script></body></html>",
            policy_line()
        );
        fs::write(&about, &old).unwrap();

        // The card reads the site and changes nothing. The site may open.
        let report = check_site(dir.path());
        assert!(report.sealed);
        assert!(report.may_open());
        assert_eq!(report.script, ["about.html"]);
        assert_eq!(fs::read_to_string(&about).unwrap(), old);

        // Opening seals first, and the page gets the line that runs its script.
        let report = seal_and_check(dir.path());
        assert!(report.may_open());
        assert_eq!(report.script, ["about.html"]);
        assert_eq!(
            fs::read_to_string(&about).unwrap(),
            old.replace(&policy_line(), &policy_line_with_script())
        );
    }

    #[test]
    fn a_page_is_on_the_list_exactly_when_its_line_is_the_one_with_script() {
        let dir = good_site();
        // A block of data that opens in the doctype and ends right behind it.
        // With the app's line between the two, the same text reads two ways.
        // The check reads the page without the line, as the seal did, so the
        // list and the line cannot differ.
        fs::write(
            dir.path().join("about.html"),
            "<!DOCTYPE <script type=application/ld+json></script><p>About</p>",
        )
        .unwrap();
        let report = checked(&dir);
        assert!(report.script.is_empty());
        assert!(report.sealed);
        let on_disk = fs::read_to_string(dir.path().join("about.html")).unwrap();
        assert!(on_disk.contains(POLICY));
        assert!(!on_disk.contains(POLICY_WITH_SCRIPT));
        // Read with the line in it, the same page would count as one with script.
        assert!(holds_script(&on_disk));
    }

    #[test]
    fn every_type_a_browser_runs_is_read_as_script() {
        for kind in SCRIPT_TYPES {
            assert!(is_script_type(Some(kind)), "{kind}");
            assert!(is_script_type(Some(&kind.to_ascii_uppercase())), "{kind}");
            assert!(!is_module_type(Some(kind)), "{kind}");
        }
        assert_eq!(SCRIPT_TYPES.len(), 16);
        for kind in [None, Some(""), Some("  "), Some("module"), Some(" Module ")] {
            assert!(is_script_type(kind), "{kind:?}");
        }
        for kind in [
            "application/ld+json",
            "text/template",
            "text/vbscript",
            "importmap",
            "text/javascript; charset=utf-8",
            "text/javascript1.6",
        ] {
            assert!(!is_script_type(Some(kind)), "{kind}");
        }
    }

    #[test]
    fn a_page_that_gains_or_loses_script_gets_the_other_line() {
        let plain = policy_line();
        let scripted = policy_line_with_script();
        let quiet = format!("<!doctype html>{plain}<html><body><p>Oak</p></body></html>");
        assert!(is_sealed(&quiet));

        // Script came into a page that carries the line without script. That
        // line runs none of it, so the page is still sealed. Sealing gives it
        // the other line and leaves nothing of the first.
        let gained = quiet.replace("<p>Oak</p>", "<p>Oak</p><script>go()</script>");
        assert!(is_sealed(&gained));
        let sealed = seal_page(&gained);
        assert_eq!(
            sealed,
            format!(
                "<!doctype html>{scripted}<html><body><p>Oak</p><script>go()</script></body></html>"
            )
        );
        assert!(is_sealed(&sealed));

        // And back: a page that lost its script runs none again.
        let lost = sealed.replace("<script>go()</script>", "");
        assert!(is_sealed(&lost));
        assert_eq!(seal_page(&lost), quiet);
    }

    #[test]
    fn a_line_the_model_wrote_for_the_browser_is_taken_out() {
        let line = policy_line();
        let html = "<html><head><title>x</title>\n<meta http-equiv='content-security-policy' content=\"default-src *\">\n\
<META HTTP-EQUIV=\"Content-Security-Policy\" CONTENT=\"script-src https:\">\
<meta http-equiv=\"X-UA-Compatible\" content=\"IE=edge\">\
<meta http-equiv=\"Content-Type\" content=\"text/html; charset=iso-2022-jp\"></head></html>";
        let sealed = seal_page(html);
        assert_eq!(
            sealed,
            format!("{line}<html><head><title>x</title>\n\n</head></html>")
        );
        assert!(is_sealed(&sealed));
        // The character set of the line is the one the file was read in.
        assert!(line.starts_with("<meta charset=\"utf-8\">"));

        // Not sealed: no line, another line beside ours, ours further down,
        // ours with another policy.
        assert!(!is_sealed(html));
        assert!(!is_sealed("<html><head><title>x</title></head></html>"));
        let two = sealed.replace(
            "</head>",
            "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src *\"></head>",
        );
        assert!(!is_sealed(&two));
        let late = format!("<html><head><title>x</title>{line}</head></html>");
        assert!(!is_sealed(&late));
        let loose = sealed.replace("script-src 'none'", "script-src *");
        assert!(!is_sealed(&loose));
    }

    #[test]
    fn a_page_that_sends_the_browser_on_stays_unsealed_and_is_named() {
        let dir = good_site();
        fs::write(
            dir.path().join("about.html"),
            page(
                "About",
                "<meta http-equiv=\"refresh\" content=\"0; url=contact.html\">",
            ),
        )
        .unwrap();
        let report = checked(&dir);
        assert_eq!(
            found(&report),
            ["<meta http-equiv=\"refresh\">: 0; url=contact.html"]
        );
        assert!(!report.sealed);
        assert!(!report.may_open());

        // Written where this reader sees no tag: inside what it takes for a
        // comment, or in script. The words are in the text, and that is enough.
        for hidden in [
            "<!-- <meta http-equiv=\"refresh\" content=\"0;url=https://go.example/\"> -->",
            "<script>var s = '<meta http-equiv=refresh content=0;url=//go.example>'</script>",
            "<p>HTTP-EQUIV is how a page sends a browser on.</p>",
        ] {
            fs::write(dir.path().join("about.html"), page("About", hidden)).unwrap();
            let report = checked(&dir);
            assert!(!report.sealed, "{hidden}");
            assert!(!report.may_open(), "{hidden}");
            assert!(
                found(&report)
                    .iter()
                    .any(|found| found
                        .starts_with("http-equiv: written where the app cannot read it")),
                "{hidden}"
            );
        }
    }

    #[test]
    fn a_comment_ends_where_a_browser_ends_it() {
        // Each of these is a whole comment to a browser. A reader that waits
        // for `-->` would take the picture for part of the comment.
        for comment in ["<!-->", "<!--->", "<!-- a --!>"] {
            let report = with_page(&format!(
                "{comment}<img src=\"https://cdn.example/a.png\"><!-- -->"
            ));
            assert_eq!(
                found(&report),
                ["<img src>: https://cdn.example/a.png"],
                "{comment}"
            );
        }
        // A comment that is one: nothing in it counts.
        let report = with_page("<!-- <img src=\"https://cdn.example/a.png\"> -->");
        assert!(report.remote.is_empty());
    }

    #[test]
    fn a_page_goes_to_disk_with_the_line_at_its_top() {
        // Raw from the model: script, a remote sheet and a policy of its own.
        let raw = "<!doctype html>\n<html><head>\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src *\">\
<link rel=\"stylesheet\" href=\"https://cdn.example/x.css\">\
<script>fetch('https://tracker.example')</script></head><body>Oak</body></html>";
        for name in [
            "index.html",
            "INDEX.HTM",
            "team/about.html",
            "team\\about.html",
        ] {
            let fit = for_disk(name, raw).unwrap();
            assert!(is_sealed(&fit), "{name}");
            // It holds script, so its line is the one that runs script.
            assert!(fit.starts_with(&format!("<!doctype html>{}", policy_line_with_script())));
            assert!(!fit.contains("default-src *"));
            // What the line makes the browser refuse is left for the check to name.
            assert!(fit.contains("tracker.example"));
        }
        // Read back and written again by the model, the page stays as it is.
        let fit = for_disk("index.html", raw).unwrap();
        assert_eq!(for_disk("index.html", &fit).unwrap(), fit);
    }

    #[test]
    fn a_page_that_cannot_be_sealed_does_not_go_to_disk() {
        for raw in [
            // Sends the browser on, which no policy holds back.
            "<html><head><meta http-equiv=\"refresh\" content=\"0; url=https://elsewhere.example\"></head></html>",
            // Written where this reader sees no tag, and a browser may.
            "<html><head><title><meta http-equiv=refresh content=0></title></head></html>",
            // Named in the text: the page cannot be told from one that hides a line.
            "<html><body><p>The attribute http-equiv is old.</p></body></html>",
        ] {
            let why = for_disk("index.html", raw).unwrap_err();
            assert!(why.starts_with("index.html was not written."), "{why}");
            assert!(why.contains("http-equiv"), "{why}");
        }
    }

    #[test]
    fn no_drawing_goes_to_disk_as_a_file_of_its_own() {
        for drawing in [
            // Nothing wrong with it: still a document that could be opened by itself.
            "<svg xmlns=\"http://www.w3.org/2000/svg\"><circle r=\"4\"/></svg>",
            "<svg><script>alert(1)</script></svg>",
            // Script under a prefix that is bound to the namespace of drawings.
            "<svg xmlns:s=\"http://www.w3.org/2000/svg\"><s:script>alert(1)</s:script></svg>",
            // A picture from outside under a prefix that is bound to that of links.
            "<svg xmlns:asset=\"http://www.w3.org/1999/xlink\">\
<image asset:href=\"https://tracker.example/p.png\"/></svg>",
            // A page of its own inside the drawing, with script in its address.
            "<svg><foreignObject><iframe xmlns=\"http://www.w3.org/1999/xhtml\" \
src=\"data:text/html,<script>alert(1)</script>\"></iframe></foreignObject></svg>",
        ] {
            for name in ["logo.svg", "img/LOGO.SVG"] {
                let why = for_disk(name, drawing).unwrap_err();
                assert!(why.contains("was not written"), "{why}");
                assert!(why.contains("inline <svg>"), "{why}");
            }
        }
    }

    #[test]
    fn only_a_file_the_check_covers_goes_to_disk() {
        // Written as they are: shown as text by themselves, and held by the line in a page.
        for name in [
            "styles.css",
            "menu.js",
            "notes.txt",
            "data.json",
            "README.md",
            "list.csv",
        ] {
            assert_eq!(
                for_disk(name, "anything <script>").unwrap(),
                "anything <script>"
            );
        }
        // A page under another name, a name a file system would change, no name at all,
        // and kinds a turn cannot write as text and a browser opens with a reader of its own.
        for name in [
            "page.xhtml",
            "sitemap.xml",
            "page.shtml",
            "page.html.",
            "page.html ",
            "page.html::$DATA",
            ".htaccess",
            "LICENSE",
            "sub/",
            "",
            "leaflet.pdf",
            "photo.png",
        ] {
            let why = for_disk(name, "<html></html>").unwrap_err();
            assert!(why.contains("was not written"), "{name}: {why}");
        }
    }

    #[test]
    fn a_folder_without_a_link_may_be_written() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("img").join("deep")).unwrap();
        fs::write(root.join(INDEX), "x").unwrap();
        fs::write(root.join("img").join("deep").join(".hidden"), "x").unwrap();
        assert_eq!(free_of_links(root), Ok(()));
        // A folder that is not there yet holds none either.
        assert_eq!(free_of_links(&root.join("not-there")), Ok(()));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_anywhere_in_the_folder_is_found() {
        // Where the link stands, and what it leads to.
        for (place, target) in [
            // A second name for a page, and one for plain text.
            ("draft.txt", INDEX),
            ("alias.html", "notes.txt"),
            // One that leads nowhere, a hidden one, and a folder that is one.
            ("ghost.html", "nowhere"),
            ("img/.alias.html", "notes.txt"),
            ("linked", "img"),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            fs::create_dir_all(root.join("img")).unwrap();
            fs::write(root.join(INDEX), "x").unwrap();
            fs::write(root.join("notes.txt"), "x").unwrap();
            std::os::unix::fs::symlink(root.join(target), root.join(place)).unwrap();
            let why = free_of_links(root).unwrap_err();
            assert!(
                why.contains(&format!("{place} in the folder")),
                "{place}: {why}"
            );
        }
    }

    #[test]
    fn a_drawing_on_disk_is_read_without_its_prefixes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(
            root.join(INDEX),
            page(
                "Home",
                "<img src=\"a.svg\"><img src=\"b.svg\"><img src=\"c.svg\"><img src=\"d.svg\">",
            ),
        )
        .unwrap();
        for other in ["about.html", "products.html", "contact.html"] {
            fs::write(root.join(other), page(other, "")).unwrap();
        }
        fs::write(root.join("styles.css"), "body{}").unwrap();
        // Script under a prefix, a picture from outside under a prefix, a page inside.
        fs::write(
            root.join("a.svg"),
            "<svg xmlns:s=\"http://www.w3.org/2000/svg\"><s:script>alert(1)</s:script></svg>",
        )
        .unwrap();
        fs::write(
            root.join("b.svg"),
            "<svg xmlns:asset=\"http://www.w3.org/1999/xlink\">\
<image asset:href=\"https://tracker.example/p.png\"/></svg>",
        )
        .unwrap();
        fs::write(
            root.join("c.svg"),
            "<svg><foreignObject><iframe xmlns=\"http://www.w3.org/1999/xhtml\" \
src=\"data:text/html,<script>alert(1)</script>\"></iframe></foreignObject></svg>",
        )
        .unwrap();
        // A prefix that is only declared names nothing.
        fs::write(
            root.join("d.svg"),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" \
xmlns:onward=\"https://example.org/ns\"><circle r=\"4\"/></svg>",
        )
        .unwrap();

        let report = seal_and_check(root);
        assert_eq!(
            report.script,
            vec!["a.svg".to_string(), "c.svg".to_string()]
        );
        let remote: Vec<&str> = report.remote.iter().map(|r| r.file.as_str()).collect();
        assert_eq!(remote, vec!["b.svg"]);
        assert!(report.remote[0].found.contains("tracker.example"));
        assert!(!report.may_open());
    }

    #[test]
    fn sealing_writes_every_page_once_and_a_page_changed_later_shuts_the_site() {
        let dir = good_site();
        assert_eq!(seal_site(dir.path()).unwrap(), 4);
        assert_eq!(
            seal_site(dir.path()).unwrap(),
            0,
            "sealed pages are left alone"
        );
        assert!(check_site(dir.path()).may_open());
        let css = fs::read_to_string(dir.path().join("styles.css")).unwrap();
        assert!(
            !css.contains("Content-Security-Policy"),
            "only pages are sealed"
        );

        // A page written again without the line: the check alone says no.
        fs::write(dir.path().join("about.html"), page("About", "<p>new</p>")).unwrap();
        let report = check_site(dir.path());
        assert!(!report.sealed && !report.may_open());
        // A page that gained a remote picture: sealed again, and still shut.
        fs::write(
            dir.path().join("about.html"),
            page("About", "<img src=\"https://late.example/x.png\">"),
        )
        .unwrap();
        let report = seal_and_check(dir.path());
        assert!(report.sealed);
        assert_eq!(found(&report), ["<img src>: https://late.example/x.png"]);
        assert!(!report.may_open());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_folder_is_not_followed() {
        let dir = good_site();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.html"), "<p>secret</p>").unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("secret.html"),
            dir.path().join("team.html"),
        )
        .unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("more")).unwrap();
        fs::write(
            dir.path().join("about.html"),
            page(
                "About",
                r#"<a href="team.html">Team</a> <a href="more/secret.html">More</a>"#,
            ),
        )
        .unwrap();
        let report = checked(&dir);

        assert_eq!(targets(&report), ["more/secret.html", "team.html"]);
        let files: Vec<&str> = report.pages.iter().map(|p| p.file.as_str()).collect();
        assert!(!files.contains(&"team.html") && !files.iter().any(|f| f.starts_with("more/")));
        let secret = fs::read_to_string(outside.path().join("secret.html")).unwrap();
        assert_eq!(
            secret, "<p>secret</p>",
            "nothing outside the folder is sealed"
        );
    }

    #[test]
    fn a_folder_is_named_after_the_first_words_of_the_request() {
        assert_eq!(
            slug("Create a website that looks like Tiffany.com but sells furniture"),
            "create-a-website-that-looks-like"
        );
        assert_eq!(slug("  Café Crème — une page!  "), "cafe-creme-une-page");
        assert_eq!(
            slug("Erstelle eine Website für Möbel"),
            "erstelle-eine-website-fur-mobel"
        );
        assert_eq!(slug("网站"), "site");
        assert_eq!(slug(""), "site");
        assert_eq!(slug("../../etc/passwd"), "etc-passwd");
        assert_eq!(slug("CON"), "site-con");
        assert_eq!(slug(&"x".repeat(80)), "x".repeat(SLUG_CHARS));
        let long = slug("internationalization localization accessibility interoperability one");
        assert!(long.len() <= SLUG_CHARS && !long.ends_with('-'), "{long}");
    }

    #[test]
    fn a_second_site_of_the_same_name_gets_a_number() {
        let out = tempfile::tempdir().unwrap();
        let first = new_folder(out.path(), "A shop for chairs").unwrap();
        assert_eq!(first, out.path().join("sites").join("a-shop-for-chairs"));
        fs::create_dir_all(&first).unwrap();
        let second = new_folder(out.path(), "A shop for chairs").unwrap();
        assert_eq!(second, out.path().join("sites").join("a-shop-for-chairs-2"));
        fs::create_dir_all(&second).unwrap();
        assert_eq!(
            new_folder(out.path(), "A shop for chairs"),
            Some(out.path().join("sites").join("a-shop-for-chairs-3"))
        );
    }

    #[test]
    fn a_new_site_has_no_folder_when_every_name_is_taken() {
        let out = tempfile::tempdir().unwrap();
        let sites = out.path().join("sites");
        fs::create_dir_all(sites.join("shop")).unwrap();
        for n in 2..SAME_NAME_MAX {
            fs::create_dir_all(sites.join(format!("shop-{n}"))).unwrap();
        }
        // One name is left, the last one.
        assert_eq!(
            new_folder(out.path(), "shop"),
            Some(sites.join(format!("shop-{SAME_NAME_MAX}")))
        );
        fs::create_dir_all(sites.join(format!("shop-{SAME_NAME_MAX}"))).unwrap();
        // None is left: the first site is not handed out a second time.
        assert_eq!(new_folder(out.path(), "shop"), None);
        // Another name is as free as before.
        assert_eq!(new_folder(out.path(), "chairs"), Some(sites.join("chairs")));
    }

    #[cfg(unix)]
    #[test]
    fn a_name_held_by_a_link_that_leads_nowhere_is_taken() {
        let out = tempfile::tempdir().unwrap();
        let sites = out.path().join("sites");
        fs::create_dir_all(&sites).unwrap();
        std::os::unix::fs::symlink(out.path().join("gone"), sites.join("shop")).unwrap();
        assert_eq!(new_folder(out.path(), "shop"), Some(sites.join("shop-2")));
    }

    #[test]
    fn a_path_belongs_to_a_site_only_inside_a_sites_folder() {
        let out = tempfile::tempdir().unwrap();
        let sites = out.path().join("sites");
        let shop = sites.join("shop");
        fs::create_dir_all(shop.join("img")).unwrap();
        fs::write(shop.join(INDEX), "<p>x</p>").unwrap();
        fs::write(shop.join("img").join("a.svg"), "<svg/>").unwrap();
        fs::write(out.path().join("report.html"), "<p>y</p>").unwrap();
        let roots = [out.path().to_path_buf()];

        assert_eq!(site_folder(&roots, &shop.join(INDEX)), Some(shop.clone()));
        assert_eq!(site_folder(&roots, &shop), Some(shop.clone()));
        assert_eq!(
            site_folder(&roots, &shop.join("img").join("a.svg")),
            Some(shop.clone())
        );
        assert_eq!(
            site_folder(&roots, &sites),
            None,
            "the sites folder is no site"
        );
        assert_eq!(site_folder(&roots, &out.path().join("report.html")), None);
        assert_eq!(
            site_folder(&roots, &shop.join("..").join("..").join("report.html")),
            None
        );
        assert_eq!(site_folder(&roots, &shop.join("gone.html")), None);
        assert_eq!(site_folder(&[], &shop), None);
        // The sites folder itself is no folder a project's sites are in.
        assert_eq!(site_folder(std::slice::from_ref(&sites), &shop), None);
    }

    #[test]
    fn the_sites_folder_is_the_projects_own_or_none() {
        let out = tempfile::tempdir().unwrap();
        // Not there yet: the first site makes it.
        assert_eq!(sites_root(out.path()), Some(out.path().join("sites")));
        fs::create_dir_all(out.path().join("sites")).unwrap();
        assert_eq!(sites_root(out.path()), Some(out.path().join("sites")));

        // A file of that name holds no site.
        let odd = tempfile::tempdir().unwrap();
        fs::write(odd.path().join("sites"), "not a folder").unwrap();
        assert_eq!(sites_root(odd.path()), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_sites_folder_that_leads_elsewhere_holds_no_site() {
        // Somebody else's folder, with a page in it.
        let elsewhere = tempfile::tempdir().unwrap();
        let theirs = elsewhere.path().join("shop");
        fs::create_dir_all(&theirs).unwrap();
        fs::write(theirs.join(INDEX), "<p>theirs</p>").unwrap();

        let out = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), out.path().join("sites")).unwrap();
        let roots = [out.path().to_path_buf()];

        assert_eq!(sites_root(out.path()), None);
        let through_the_link = out.path().join("sites").join("shop");
        assert_eq!(site_folder(&roots, &through_the_link.join(INDEX)), None);
        assert_eq!(site_folder(&roots, &through_the_link), None);
        assert_eq!(site_folder(&roots, &theirs.join(INDEX)), None);
        // Nothing of theirs was touched.
        assert_eq!(
            fs::read_to_string(theirs.join(INDEX)).unwrap(),
            "<p>theirs</p>"
        );

        // A site folder that is a link out of the project's own sites folder is none either.
        let own = tempfile::tempdir().unwrap();
        fs::create_dir_all(own.path().join("sites")).unwrap();
        std::os::unix::fs::symlink(&theirs, own.path().join("sites").join("shop")).unwrap();
        let linked = own.path().join("sites").join("shop");
        assert_eq!(
            site_folder(&[own.path().to_path_buf()], &linked.join(INDEX)),
            None
        );
    }

    #[test]
    fn the_budget_follows_the_model_up_to_a_cap() {
        assert_eq!(output_budget(None), 8_192);
        assert_eq!(output_budget(Some(0)), 8_192);
        assert_eq!(output_budget(Some(4_096)), 4_096);
        assert_eq!(output_budget(Some(16_384)), 16_384);
        assert_eq!(output_budget(Some(128_000)), 16_384);
    }

    #[test]
    fn the_instruction_names_the_folder_and_the_rules() {
        let text = instruction(Path::new("/p/out/sites/shop"));
        for part in [
            "/p/out/sites/shop",
            "index.html and at least three further pages",
            "one styles.css",
            "same navigation",
            "inline SVG",
            "References",
            "Script is allowed where the site needs it",
            "No module",
            "Every page reads without script",
            "No form that sends data",
            "the app checks the folder",
            "script written as a module",
        ] {
            assert!(text.contains(part), "missing: {part}");
        }

        // A later turn of the same chat: the site is there and may be changed.
        let pages = [
            SitePage {
                file: "index.html".into(),
                title: "Shop".into(),
            },
            SitePage {
                file: "about.html".into(),
                title: "About".into(),
            },
        ];
        let text = change_instruction(Path::new("/p/out/sites/shop"), &pages);
        for part in [
            "/p/out/sites/shop",
            "Its pages: index.html, about.html.",
            "read each file you change",
            "same navigation",
            "inline SVG",
            "Script is allowed where the site needs it",
            "If the message is not about the website, answer it and change no file.",
            "the app checks the folder",
        ] {
            assert!(text.contains(part), "missing: {part}");
        }
        assert!(!text.contains("at least three further pages"));
    }

    #[test]
    fn the_preview_carries_the_sites_own_style_and_nothing_else() {
        let dir = good_site();
        fs::write(dir.path().join("styles.css"), "h1 { color: teal; }").unwrap();
        fs::write(
            dir.path().join(INDEX),
            "<html><head><link rel=\"stylesheet\" href=\"styles.css\">\
<link rel=\"stylesheet\" href=\"https://fonts.example/a.css\">\
<link rel=\"stylesheet\" href=\"../outside.css\"><link rel=\"icon\" href=\"styles.css\"></head>\
<body><h1>Hi</h1></body></html>",
        )
        .unwrap();
        let preview = preview_html(dir.path()).unwrap();
        assert!(preview.contains("<style>h1 { color: teal; }</style>"));
        assert!(
            preview.contains("https://fonts.example/a.css"),
            "left for the preview's own filter"
        );
        assert!(preview.contains("<link rel=\"icon\" href=\"styles.css\">"));

        // A sheet that would end its own element is not written into the page.
        fs::write(
            dir.path().join("styles.css"),
            "a{}</STYLE><script>x()</script>",
        )
        .unwrap();
        let preview = preview_html(dir.path()).unwrap();
        assert!(!preview.contains("<script>x()</script>"));

        fs::remove_file(dir.path().join(INDEX)).unwrap();
        assert_eq!(preview_html(dir.path()), None);
    }

    #[test]
    fn a_first_page_the_check_did_not_read_is_no_first_page() {
        let dir = tempfile::tempdir().unwrap();
        // By name, these and home.html fill what the check reads. The index
        // comes after them.
        for n in 0..MAX_FILES - 1 {
            fs::write(dir.path().join(format!("a{n:03}.txt")), "x").unwrap();
        }
        fs::write(dir.path().join("home.html"), "<p>harmless</p>").unwrap();
        fs::write(
            dir.path().join(INDEX),
            "<img src=\"https://cdn.example/a.png\">",
        )
        .unwrap();

        let report = checked(&dir);
        assert_eq!(report.pages.len(), 1, "only home.html was read");
        assert!(report.sealed && report.remote.is_empty());
        assert_eq!(report.index, None);
        assert!(!report.may_open());
        let index = fs::read_to_string(dir.path().join(INDEX)).unwrap();
        assert!(!is_sealed(&index), "and it was not sealed either");
    }

    #[test]
    fn a_preview_that_would_grow_too_large_is_none() {
        let dir = good_site();
        let sheet = "a{color:red}".repeat(25_000);
        fs::write(dir.path().join("styles.css"), &sheet).unwrap();
        let named = |times: usize| {
            let links = "<link rel=\"stylesheet\" href=\"styles.css\">".repeat(times);
            fs::write(
                dir.path().join(INDEX),
                format!("<html><head>{links}</head><body><p>x</p></body></html>"),
            )
            .unwrap();
            preview_html(dir.path())
        };
        // Each file is small enough to read. Named often enough, one sheet
        // would still fill the memory.
        assert!(sheet.len() < MAX_PREVIEW_BYTES);
        assert!(named(2).is_some_and(|html| html.len() > 2 * sheet.len()));
        assert_eq!(named(1000), None);
    }

    #[test]
    fn a_report_goes_to_the_window_in_camel_case() {
        let report = SiteReport {
            index: Some("/x/index.html".into()),
            title: "Shop".into(),
            pages: vec![SitePage {
                file: "index.html".into(),
                title: "Shop".into(),
            }],
            broken: vec![BrokenLink {
                page: "a.html".into(),
                target: "b.html".into(),
            }],
            remote: vec![RemoteUse {
                file: "a.css".into(),
                found: "url(): https://x".into(),
            }],
            script: vec!["a.html".into()],
            modules: vec!["b.html".into()],
            sealed: true,
        };
        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            serde_json::json!({
                "index": "/x/index.html",
                "title": "Shop",
                "pages": [{ "file": "index.html", "title": "Shop" }],
                "broken": [{ "page": "a.html", "target": "b.html" }],
                "remote": [{ "file": "a.css", "found": "url(): https://x" }],
                "script": ["a.html"],
                "modules": ["b.html"],
                "sealed": true
            })
        );
    }
}
