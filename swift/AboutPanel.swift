import AppKit

/// What the system's About panel says about macbar; `About` in
/// `src/about_panel.rs`.
struct About: Decodable {
    struct Link: Decodable {
        var title: String
        var target: URL
    }

    var version: String
    var lines: [String]
    var links: [Link]

    func show() {
        NSApp.activate()
        NSApp.orderFrontStandardAboutPanel(options: [
            .applicationVersion: version,
            // The build number repeats the version, so the panel leaves it out.
            .version: "",
            .credits: credits,
        ])
    }

    private var credits: NSAttributedString {
        let centred = NSMutableParagraphStyle()
        centred.alignment = .center
        centred.paragraphSpacing = 4
        let font = NSFont.preferredFont(forTextStyle: .subheadline)
        let text = NSMutableAttributedString(
            string: lines.map { $0 + "\n" }.joined(),
            attributes: [.foregroundColor: NSColor.secondaryLabelColor],
        )
        for (index, link) in links.enumerated() {
            if index > 0 {
                text.append(NSAttributedString(string: "   "))
            }
            text.append(NSAttributedString(string: link.title, attributes: [.link: link.target]))
        }
        text.addAttributes([.font: font, .paragraphStyle: centred], range: NSRange(location: 0, length: text.length))
        return text
    }
}
