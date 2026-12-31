//! Times rendering: `cargo run --profile fast --example bench`
//!
//! The first group is the speed target from docs/performance.md. The second is documents made
//! to be slow; they should all take well under a second.

#[path = "../tests/common/slow.rs"]
mod slow;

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

    let size = std::env::args()
        .nth(1)
        .map_or(300, |kb| kb.parse().expect("KB"));
    println!("\nhostile, {size} KB each");
    for (name, text) in slow::documents(size * 1000) {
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
