//! Documents built to be slow, or to overflow the stack, of about `size` bytes.

pub fn documents(size: usize) -> Vec<(&'static str, String)> {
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
        ("& in text", repeat("&")),
        ("& in code", format!("```\n{}\n```", repeat("a=1&b=2\n"))),
        ("& in HTML", format!("<div>{}</div>", repeat("&amp;"))),
        ("& in an HTML table", format!("<table>{}", repeat("&amp;"))),
        (
            "& between rows",
            format!("<table>{}", repeat("&amp;&amp;<tr>")),
        ),
        ("& in an address", format!("[a](/{})", repeat("&"))),
        (
            "& in a data image",
            format!("![a](data:image/png,{})", repeat("&")),
        ),
        ("spaces that do not break", repeat("\u{a0}a")),
        ("© in code", format!("```\n{}\n```", repeat("©"))),
        ("NUL", repeat("\0")),
    ]
}
