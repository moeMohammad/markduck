// Asks Launch Services what Finder would show for each Markdown extension.
import AppKit
import UniformTypeIdentifiers

let folder = URL(fileURLWithPath: CommandLine.arguments[1])
for ext in ["md", "markdown", "mdown", "mkd"] {
    let file = folder.appendingPathComponent("handler.\(ext)")
    try! "# Test".write(to: file, atomically: true, encoding: .utf8)
    let type = UTType(filenameExtension: ext)?.identifier ?? "none"
    let first = NSWorkspace.shared.urlForApplication(toOpen: file)?.lastPathComponent ?? "none"
    let all = NSWorkspace.shared.urlsForApplications(toOpen: file).map { $0.lastPathComponent }
    print(".\(ext) type=\(type) default=\(first) all=\(all)")
    if !all.contains("MarkDuck.app") { print("FAIL: .\(ext) does not offer MarkDuck") }
    // The list is in order of preference. Its first entry says little on a machine with
    // Xcode, which takes Markdown for itself, but TextEdit has to stay ahead of MarkDuck.
    // Being the only app for a rare extension is no takeover: nothing opened it before.
    if let ours = all.firstIndex(of: "MarkDuck.app"), all.count > 1,
       ours < all.firstIndex(of: "TextEdit.app") ?? 1 {
        print("FAIL: MarkDuck goes before TextEdit for .\(ext)")
    }
}
}
