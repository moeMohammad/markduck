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
    // Being the only app for a rare extension is no takeover: nothing opened it before.
    if first == "MarkDuck.app" && all.count > 1 { print("FAIL: MarkDuck became the default for .\(ext)") }
}
