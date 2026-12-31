//! Times rendering: `cargo run --profile fast --example bench`
//!
//! The first group is the speed target from SPEC.md. The second is documents made
//! to be slow; they should all take well under a second.

use std::time::{Duration, Instant};

use markduck_core::{prewarm, render, RenderOptions};

fn main() {
    let options = RenderOptions::default();
    let first = |text: &str| {
        let start = Instant::now();
        render(text.as_bytes(), &options);
        start.elapsed()
    };

    println!("first use");
    let code = "```rust\nfn main() {}\n```\n";
    println!("  one line of prose         {:>9.2?}", first("a"));
    println!("  one small block of Rust   {:>9.2?}", first(code));
    let start = Instant::now();
    prewarm();
    println!("  prewarm                   {:>9.2?}", start.elapsed());

    println!("\n100 KB documents, median of 15");
    for (name, share) in [("no code", 0), ("a quarter code", 25), ("half code", 50)] {
        let text = document(100_000, share);
        let html = render(text.as_bytes(), &options).html.len();
        let time = median(&text);
        println!("  {name:<25} {time:>9.2?}   {} KB of HTML", html / 1000);
    }
    let long = document(1_900_000, 25);
    println!("\n1.9 MB, a quarter code      {:>9.2?}", first(&long));

    println!("\nhostile, 300 KB each");
    for (name, text) in hostile(300_000) {
        println!("  {name:<25} {:>9.2?}", first(&text));
    }
}

fn median(text: &str) -> Duration {
    let mut times: Vec<_> = (0..15)
        .map(|_| {
            let start = Instant::now();
            render(text.as_bytes(), &RenderOptions::default());
            start.elapsed()
        })
        .collect();
    times.sort();
    times[times.len() / 2]
}

/// A document like a manual: headings, prose with links, lists, tables and code.
fn document(size: usize, code_percent: usize) -> String {
    const PROSE: &str = "Lorem ipsum *dolor* sit amet, [consectetur](https://example.com/a) \
        adipiscing elit, sed do `eiusmod` tempor incididunt ut **labore et dolore** magna \
        aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris.\n\n";
    const LIST: &str = "- one item with `code`\n- another item\n  - nested, <kbd>Ctrl</kbd>\n\n";
    const TABLE: &str = "| Name | Value |\n|---|--:|\n| a | 1 |\n| **b** | 2 |\n\n";
    const CODE: [&str; 4] = [
        "```rust\nimpl Duck {\n    /// Says it.\n    pub fn quack(&self, times: usize) -> Option<String> {\n        if times == 0 { return None; }\n        Some(format!(\"{}\\n\", self.name).repeat(times))\n    }\n}\n```\n\n",
        "```ts\nexport async function quack(times: number): Promise<string | null> {\n  const name = await duck.name(); // slow\n  return times > 0 ? `${name}: quack` : null;\n}\n```\n\n",
        "```bash\nfor file in \"$HOME\"/*.md; do\n  echo \"Found $file\" && grep -c '^#' \"$file\"\ndone\n```\n\n",
        "```json\n{ \"name\": \"duck\", \"legs\": 2, \"wet\": true, \"tags\": [\"a\", null] }\n```\n\n",
    ];
    let (mut text, mut code) = (String::new(), 0);
    let mut i = 0;
    while text.len() < size {
        if code * 100 < text.len() * code_percent {
            let block = CODE[i % CODE.len()];
            text.push_str(block);
            code += block.len();
        } else {
            text.push_str(&format!("## Section {i}\n\n{PROSE}{PROSE}"));
            text.push_str(if i % 2 == 0 { LIST } else { TABLE });
        }
        i += 1;
    }
    text
}

fn hostile(size: usize) -> Vec<(&'static str, String)> {
    let repeat = |text: &str| text.repeat(size / text.len());
    let numbered = |make: &dyn Fn(usize) -> String| {
        let mut text = String::new();
        for i in 0.. {
            if text.len() >= size {
                break;
            }
            text.push_str(&make(i));
        }
        text
    };
    let half = size / 2;
    vec![
        ("nested >", repeat(">") + "a"),
        (
            "nested > with lines",
            (">".repeat(500) + "a\n").repeat(size / 502),
        ),
        ("nested lists", repeat("- ") + "a"),
        (
            "nested lists, blank lines",
            "- ".repeat(half / 2) + "a" + &"\n".repeat(half),
        ),
        ("nested [", repeat("[")),
        (
            "nested []()",
            "[".repeat(half / 2) + "a" + &"](b)".repeat(half / 4),
        ),
        ("nested ![", repeat("![")),
        ("nested *", repeat("*") + "a" + &repeat("*")),
        ("emphasis", repeat("*a _b ")),
        ("emphasis pairs", repeat("**a *b** c* ")),
        ("backticks", numbered(&|i| "`".repeat(i % 700) + " ")),
        ("dollars", repeat("$a $$b ")),
        ("open <", repeat("<a ")),
        ("open <!--", repeat("<!-- a ")),
        ("open raw <b>", numbered(&|i| format!("<b title={i}>\n\n"))),
        (
            "open raw <b>, paragraphs",
            numbered(&|i| format!("<b title={i}>a\n\n")),
        ),
        (
            "open <div>, paragraphs",
            "<div>\n\n".repeat(half / 7) + &"a\n\n".repeat(half / 3),
        ),
        ("open <h1>", repeat("<h1>")),
        (
            "open <h1> in one block",
            "<p>\n".to_owned() + &repeat("<h1>\na<br>\n"),
        ),
        ("open <table>", repeat("<table><tr><td>")),
        (
            "table and loose text",
            "<table>\n".to_owned() + &repeat("a<br>"),
        ),
        (
            "many attributes",
            "<a ".to_owned() + &numbered(&|i| format!("a{i} ")) + ">",
        ),
        (
            "long srcset",
            format!("<img srcset='{}'>", repeat("https://a 1x, ")),
        ),
        (
            "wide table",
            repeat("|a") + "\n" + &"|-".repeat(size / 2) + "\n|b|\n|c|\n",
        ),
        ("same headings", repeat("# a\n")),
        (
            "footnotes",
            "[^1]".repeat(half / 4) + "\n\n[^1]: " + &"[^1]".repeat(half / 4),
        ),
        ("entities", repeat("&amp;&#58;")),
        (
            "link definitions",
            numbered(&|i| format!("[{i}]: b\n")) + &"[1]".repeat(100),
        ),
        ("autolinks", repeat("www.a.b@")),
        (
            "mermaid backslashes",
            format!("```mermaid\n{}\n```", repeat("\\a&#")),
        ),
        (
            "one long line of code",
            format!("```js\n{}\n```", repeat("a(\"b\");")),
        ),
        (
            "regexes in code",
            format!("```js\n{}\n```", repeat("/(((((a*)*)*)*)*$/ a\n")),
        ),
        (
            "open strings in code",
            format!("```ts\n{}\n```", repeat("`${`${\"\n")),
        ),
        (
            "C++ in code",
            format!("```cpp\n{}\n```", repeat("a<b<c<d<e<f<g<h<(\n")),
        ),
        ("many code blocks", repeat("```rust\nfn a() {}\n```\n")),
        ("one huge word", repeat("a")),
        ("NUL", repeat("\0")),
    ]
}
