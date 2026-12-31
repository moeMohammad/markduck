//! Prints the HTML and outline of a Markdown file: `cargo run --example render -- file.md`

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("a file to render");
    let bytes = std::fs::read(path).expect("a readable file");
    let resolve = |path: &str| Some(format!("mdimg://localhost/1/{path}"));
    let rendered = markduck_core::render(
        &bytes,
        &markduck_core::RenderOptions {
            allow_remote_images: args.next().is_some_and(|arg| arg == "--remote"),
            resolve_image: Some(&resolve),
        },
    );
    println!("{}", rendered.html);
    eprintln!(
        "{:#?}",
        markduck_core::Rendered {
            html: String::new(),
            ..rendered
        }
    );
}
