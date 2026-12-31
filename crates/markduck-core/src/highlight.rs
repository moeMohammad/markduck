//! Turns source code into HTML with a short list of semantic classes.
//!
//! | Class | Marks |
//! |---|---|
//! | `hl-comment` | comments, documentation |
//! | `hl-keyword` | keywords, storage words, `self`, preprocessor words |
//! | `hl-operator` | operators |
//! | `hl-string` | strings, characters, regular expressions, links in markup |
//! | `hl-number` | numbers |
//! | `hl-constant` | `true`, `null`, escapes, named constants |
//! | `hl-function` | functions, methods, macros, shell commands |
//! | `hl-type` | types, classes, modules |
//! | `hl-variable` | parameters, options, shell and template variables |
//! | `hl-attribute` | attributes, decorators, CSS properties, classes and ids |
//! | `hl-tag` | HTML and XML tags, keys in YAML, TOML and JSON |
//! | `hl-heading` | headings in markup, sections in configuration files |
//! | `hl-inserted` | added lines in a diff |
//! | `hl-deleted` | removed lines in a diff |
//!
//! Everything else, punctuation included, has no span. Syntect's own class
//! output would write every scope of every token, several times the size of the
//! code, and the theme would still use only a handful.

use std::collections::HashMap;
use std::panic::catch_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use syntect::parsing::{
    BasicScopeStackOp, ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet,
};

use crate::escape::push_escaped;

pub(crate) const CLASSES: [&str; 14] = [
    "hl-comment",
    "hl-keyword",
    "hl-operator",
    "hl-string",
    "hl-number",
    "hl-constant",
    "hl-function",
    "hl-type",
    "hl-variable",
    "hl-attribute",
    "hl-tag",
    "hl-heading",
    "hl-inserted",
    "hl-deleted",
];

/// Scope prefixes and what they mean, the most specific first. `None` resets to
/// plain text, as code embedded in a string is not a string.
const RULES: &[(&str, Option<&str>)] = &[
    ("comment", Some("hl-comment")),
    ("meta.interpolation", None),
    ("meta.template.expression", None),
    ("meta.string-contents.quoted.double.interpolated", None),
    ("source", None),
    ("constant.numeric", Some("hl-number")),
    ("constant", Some("hl-constant")),
    ("string", Some("hl-string")),
    ("markup.underline.link", Some("hl-string")),
    ("markup.raw", Some("hl-string")),
    ("markup.heading", Some("hl-heading")),
    ("markup.inserted", Some("hl-inserted")),
    ("markup.deleted", Some("hl-deleted")),
    ("meta.diff.header", Some("hl-comment")),
    ("meta.diff.range", Some("hl-comment")),
    ("keyword.operator.word", Some("hl-keyword")),
    ("keyword.operator", Some("hl-operator")),
    ("keyword.other.unit", Some("hl-number")),
    ("keyword", Some("hl-keyword")),
    ("storage.type.string", Some("hl-string")),
    ("storage", Some("hl-keyword")),
    ("variable.language", Some("hl-keyword")),
    ("variable.function", Some("hl-function")),
    ("variable.annotation", Some("hl-attribute")),
    ("variable.parameter", Some("hl-variable")),
    ("variable.other.constant", Some("hl-constant")),
    ("meta.group.expansion.parameter", Some("hl-variable")),
    ("entity.name.function", Some("hl-function")),
    ("entity.name.macro", Some("hl-function")),
    ("entity.name.constant", Some("hl-constant")),
    ("entity.name.tag", Some("hl-tag")),
    ("entity.name.section", Some("hl-heading")),
    ("entity.name.table", Some("hl-heading")),
    ("entity.name.label", Some("hl-constant")),
    ("entity.name", Some("hl-type")),
    ("entity.other.inherited-class", Some("hl-type")),
    ("entity.other.attribute-name", Some("hl-attribute")),
    ("entity.other.pseudo", Some("hl-keyword")),
    ("support.type.property-name", Some("hl-attribute")),
    ("support.type", Some("hl-type")),
    ("support.class", Some("hl-type")),
    ("support.constant", Some("hl-constant")),
    ("support.function", Some("hl-function")),
    ("support.macro", Some("hl-function")),
    ("meta.mapping.key", Some("hl-tag")),
];

/// Names people write after ``` that the syntax set does not know.
const ALIASES: &[(&str, &str)] = &[
    ("angular", "html"),
    ("console", "bash"),
    ("cxx", "cpp"),
    ("csharp", "cs"),
    ("c#", "cs"),
    ("docker", "dockerfile"),
    ("f#", "fs"),
    ("golang", "go"),
    ("jsonc", "json"),
    ("json5", "json"),
    ("jsx", "tsx"),
    ("cjs", "js"),
    ("mjs", "js"),
    ("node", "js"),
    ("kotlin", "kt"),
    ("latex", "tex"),
    ("objc", "m"),
    ("objectivec", "m"),
    ("objective-c", "m"),
    ("patch", "diff"),
    ("plaintext", "txt"),
    ("shell", "bash"),
    ("shellscript", "bash"),
    ("shellsession", "bash"),
    ("sh-session", "bash"),
    ("text", "txt"),
    ("viml", "vim"),
];

/// A longer line is minified or generated. The matching cost grows faster than
/// the line, and nobody reads such code by its colours.
const MAX_LINE: usize = 2_000;

/// All code of one document together. What is not done by then stays plain.
const TIME_LIMIT: Duration = Duration::from_millis(1_500);

/// Below this, starting threads costs more than it saves.
const PARALLEL_FROM: usize = 4_096;

const MAX_THREADS: usize = 8;

/// Highlights many blocks of `(language, code)`. The result is HTML, or `None`
/// where the language is unknown or plain.
pub(crate) fn highlight_all(blocks: &[(&str, &str)]) -> Vec<Option<String>> {
    let deadline = Instant::now() + TIME_LIMIT;
    let total: usize = blocks.iter().map(|(_, code)| code.len()).sum();
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MAX_THREADS)
        .min(blocks.len());
    if threads < 2 || total < PARALLEL_FROM {
        return blocks
            .iter()
            .map(|(lang, code)| highlight_or_plain(lang, code, deadline))
            .collect();
    }

    let next = AtomicUsize::new(0);
    let results = Mutex::new(vec![None; blocks.len()]);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some((i, (lang, code))) = {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    blocks.get(i).map(|block| (i, block))
                } {
                    let html = highlight_or_plain(lang, code, deadline);
                    if let Ok(mut results) = results.lock() {
                        results[i] = html;
                    }
                }
            });
        }
    });
    results.into_inner().unwrap_or_default()
}

/// Loads the syntax definitions, and compiles the patterns of the languages a
/// README is most likely to use. Safe to call from any thread, any number of times.
pub fn prewarm() {
    let samples = [
        (
            "bash",
            "npm install --save \"$HOME/x\" # y\nif true; then echo 1; fi\n",
        ),
        ("json", "{\"a\": [1, true, \"b\"]}\n"),
        (
            "ts",
            "import { a } from \"b\";\nexport const f = (x: string): number => 1; // y\n",
        ),
        (
            "rust",
            "use a::b;\n/// x\npub fn f<T>(x: &str) -> u8 { println!(\"{x}\"); 1 }\n",
        ),
        (
            "python",
            "import a\n\n@b\ndef f(x: int = 1) -> str:\n    return f\"{x}\"  # y\n",
        ),
        ("yaml", "a: b\nc:\n  - 1\n"),
    ];
    highlight_all(&samples);
}

fn syntaxes() -> &'static SyntaxSet {
    static SYNTAXES: OnceLock<SyntaxSet> = OnceLock::new();
    SYNTAXES.get_or_init(two_face::syntax::extra_newlines)
}

fn find_syntax(lang: &str) -> Option<&'static SyntaxReference> {
    let lang = lang.to_ascii_lowercase();
    let lang = ALIASES
        .iter()
        .find(|(alias, _)| *alias == lang)
        .map_or(lang.as_str(), |(_, name)| name);
    if matches!(lang, "" | "txt") {
        return None;
    }
    syntaxes().find_syntax_by_token(lang)
}

/// A panic in the syntax engine costs one block its colours, not the document.
fn highlight_or_plain(lang: &str, code: &str, deadline: Instant) -> Option<String> {
    catch_unwind(|| highlight(lang, code, deadline))
        .ok()
        .flatten()
}

fn highlight(lang: &str, code: &str, deadline: Instant) -> Option<String> {
    let syntax = find_syntax(lang)?;
    let mut state = ParseState::new(syntax);
    let mut classes = ClassStack::default();
    let mut out = Spans::new(code);
    let mut line_start = 0;

    for line in code.split_inclusive('\n') {
        // The rest of the block stays plain: the parser has lost its place.
        if line.len() > MAX_LINE || Instant::now() > deadline {
            break;
        }
        let Ok(ops) = state.parse_line(line, syntaxes()) else {
            break;
        };
        let mut position = 0;
        for (index, op) in ops {
            if index > position {
                out.extend(line_start + index, classes.current());
                position = index;
            }
            classes.apply(&op);
        }
        line_start += line.len();
        out.extend(line_start, classes.current());
    }
    Some(out.finish())
}

/// Follows syntect's scope stack, keeping the class each scope stands for.
#[derive(Default)]
struct ClassStack {
    scopes: ScopeStack,
    /// The class in effect at each depth.
    effective: Vec<Option<&'static str>>,
    known: HashMap<Scope, Option<Option<&'static str>>>,
}

impl ClassStack {
    fn current(&self) -> Option<&'static str> {
        self.effective.last().copied().flatten()
    }

    fn apply(&mut self, op: &syntect::parsing::ScopeStackOp) {
        let (effective, known) = (&mut self.effective, &mut self.known);
        // An error means a bug in a syntax definition: colours may be off, nothing else.
        let _ = self.scopes.apply_with_hook(op, |change, _| match change {
            BasicScopeStackOp::Push(scope) => {
                let inherited = effective.last().copied().flatten();
                let own = known.entry(scope).or_insert_with(|| class_of(scope));
                effective.push(match (inherited, *own) {
                    // JSON keys are strings, but being keys says more.
                    (Some("hl-tag"), Some(Some("hl-string"))) | (_, None) => inherited,
                    (_, Some(class)) => class,
                });
            }
            BasicScopeStackOp::Pop => {
                effective.pop();
            }
        });
    }
}

/// The outer `None` means the scope says nothing, so its parent decides.
fn class_of(scope: Scope) -> Option<Option<&'static str>> {
    static PARSED: OnceLock<Vec<(Scope, Option<&'static str>)>> = OnceLock::new();
    let rules = PARSED.get_or_init(|| {
        RULES
            .iter()
            .filter_map(|&(prefix, class)| Some((Scope::new(prefix).ok()?, class)))
            .collect()
    });
    rules
        .iter()
        .find(|(prefix, _)| prefix.is_prefix_of(scope))
        .map(|&(_, class)| class)
}

/// Writes code as HTML, joining neighbours of the same class. Whitespace joins
/// them too, but never starts or ends a span.
struct Spans<'a> {
    code: &'a str,
    html: String,
    /// End of what has been looked at.
    end: usize,
    /// The span being built, not written yet.
    open: Option<(&'static str, usize, usize)>,
    /// End of what has been written.
    written: usize,
}

impl<'a> Spans<'a> {
    fn new(code: &'a str) -> Self {
        Self {
            code,
            html: String::with_capacity(code.len() * 3),
            end: 0,
            open: None,
            written: 0,
        }
    }

    fn extend(&mut self, end: usize, class: Option<&'static str>) {
        let start = std::mem::replace(&mut self.end, end);
        let Some(text) = self.code.get(start..end) else {
            return;
        };
        if text.trim().is_empty() {
            return;
        }
        match (&mut self.open, class) {
            (Some((open, _, open_end)), Some(class)) if *open == class => *open_end = end,
            _ => {
                self.flush();
                let start = start + (text.len() - text.trim_start().len());
                self.open = class.map(|class| (class, start, end));
            }
        }
    }

    fn flush(&mut self) {
        let Some((class, start, end)) = self.open.take() else {
            return;
        };
        let end = start + self.code[start..end].trim_end().len();
        push_escaped(&mut self.html, &self.code[self.written..start]);
        self.html.push_str("<span class=\"");
        self.html.push_str(class);
        self.html.push_str("\">");
        push_escaped(&mut self.html, &self.code[start..end]);
        self.html.push_str("</span>");
        self.written = end;
    }

    fn finish(mut self) -> String {
        self.flush();
        push_escaped(&mut self.html, &self.code[self.written..]);
        self.html
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(lang: &str, code: &str) -> String {
        highlight(lang, code, Instant::now() + Duration::from_secs(60)).expect(lang)
    }

    #[test]
    fn rules_parse_and_use_listed_classes() {
        for (prefix, class) in RULES {
            assert!(Scope::new(prefix).is_ok(), "{prefix}");
            assert!(class.is_none_or(|c| CLASSES.contains(&c)), "{prefix}");
        }
    }

    #[test]
    fn aliases_and_common_languages_exist() {
        let common = "bash c c++ cmake cpp cs css dart diff dockerfile elixir go graphql \
                      haskell html ini java javascript js json kotlin lua makefile markdown \
                      nix ocaml perl php powershell ps1 protobuf py python r rb ruby rs rust \
                      scala scss sh sql swift tf toml ts tsx typescript vue xml yaml yml zig zsh";
        let missing: Vec<_> = common
            .split_whitespace()
            .chain(ALIASES.iter().map(|(alias, _)| *alias))
            .filter(|l| !matches!(*l, "text" | "plaintext"))
            .filter(|l| find_syntax(l).is_none())
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn merges_and_escapes() {
        assert_eq!(
            html("rust", "// a <b>\n// c\nlet x = \"<\";\n"),
            "<span class=\"hl-comment\">// a &lt;b&gt;\n// c</span>\n\
             <span class=\"hl-keyword\">let</span> x <span class=\"hl-operator\">=</span> \
             <span class=\"hl-string\">&quot;&lt;&quot;</span>;\n"
        );
    }

    #[test]
    fn text_survives_unchanged() {
        let code = "fn a() {\r\n\t// ünï\n\n  \"unterminated\n";
        let stripped = html("rust", code);
        let mut text = String::new();
        let mut inside = false;
        for c in stripped.chars() {
            match c {
                '<' => inside = true,
                '>' => inside = false,
                c if !inside => text.push(c),
                _ => {}
            }
        }
        assert_eq!(text.replace("&quot;", "\""), code);
    }

    #[test]
    fn unknown_and_plain_languages_are_left_alone() {
        let far = Instant::now() + Duration::from_secs(60);
        for lang in ["", "text", "plaintext", "nonsense"] {
            assert_eq!(highlight(lang, "x", far), None, "{lang}");
        }
    }

    #[test]
    fn long_lines_end_highlighting() {
        let code = format!(
            "let a = 1;\nlet b = \"{}\";\nlet c = 1;\n",
            "x".repeat(MAX_LINE)
        );
        let html = html("rust", &code);
        assert_eq!(html.matches("hl-keyword").count(), 1);
        assert!(html.ends_with("let c = 1;\n"));
    }

    #[test]
    fn a_passed_deadline_leaves_code_plain() {
        assert_eq!(
            highlight("rust", "let a = 1;", Instant::now()).as_deref(),
            Some("let a = 1;")
        );
    }
}
