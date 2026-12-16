import SwiftUI

/// The window's state. It only ever holds what Rust last sent: an edit goes
/// out, and the control moves when the answer comes back.
@Observable
final class SettingsModel {
    private(set) var content: Content
    /// macOS is set to show none of macbar's notifications.
    private(set) var notificationsOff = false

    @ObservationIgnored private let events: Events

    /// What the window reports to Rust.
    struct Events {
        var change: (Edit) -> Void
        var openFile: () -> Void
        var openNotificationSettings: () -> Void
        var closed: () -> Void
    }

    init(content: Content, events: Events) {
        self.content = content
        self.events = events
    }

    func show(_ content: Content) {
        self.content = content
    }

    func show(notificationsOff: Bool) {
        withAnimation { self.notificationsOff = notificationsOff }
    }

    func openFile() {
        events.openFile()
    }

    func openNotificationSettings() {
        events.openNotificationSettings()
    }

    func closed() {
        events.closed()
    }

    /// A control's value: reads what Rust sent, and sends an edit when set.
    subscript<Value: Equatable>(_ path: WritableKeyPath<Preferences, Value>) -> Value {
        get { content.preferences[keyPath: path] }
        set {
            guard newValue != content.preferences[keyPath: path] else { return }
            var edited = content.preferences
            edited[keyPath: path] = newValue
            events.change(Edit(from: content.preferences, to: edited))
        }
    }
}
