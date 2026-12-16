import AppKit
import SwiftUI

/// The Settings window: one toolbar item per pane, and a window that resizes
/// to the pane it shows. AppKit's own tab view controller does both.
final class SettingsWindow: NSObject, NSWindowDelegate {
    let model: SettingsModel
    let window: NSWindow
    let panes = NSTabViewController()

    init(model: SettingsModel) {
        self.model = model
        panes.tabStyle = .toolbar
        panes.addTabViewItem(Self.pane("General", symbol: "gearshape", GeneralPane(model: model)))
        panes.addTabViewItem(Self.pane("Notifications", symbol: "bell.badge", NotificationsPane(model: model)))
        window = NSWindow(contentViewController: panes)
        super.init()
        window.styleMask = [.titled, .closable]
        window.toolbarStyle = .preference
        window.isReleasedWhenClosed = false
        window.collectionBehavior = .moveToActiveSpace
        window.delegate = self
        window.center()
    }

    /// Brings the window to the front, where and as it was last left.
    func show() {
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    func windowWillClose(_: Notification) {
        model.closed()
    }

    private static func pane(_ title: String, symbol: String, _ view: some View) -> NSTabViewItem {
        let host = NSHostingController(rootView: view)
        host.sizingOptions = .preferredContentSize
        host.title = title
        let item = NSTabViewItem(viewController: host)
        item.label = title
        item.image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)
        return item
    }
}
