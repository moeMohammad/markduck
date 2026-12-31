//! Prints the licences of the bundled syntax definitions, for packaging/notices.mjs.

fn main() {
    println!("{}", two_face::acknowledgement::listing().to_md());
}
