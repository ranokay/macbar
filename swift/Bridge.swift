import AppKit

// The C functions Rust calls, all on the main thread. Structured values cross
// as JSON in both directions, with the field names of `docs/settings.md`.

typealias TextEvent = @convention(c) (UnsafePointer<CChar>) -> Void
typealias Event = @convention(c) () -> Void

private var events: SettingsModel.Events?
private var settings: SettingsWindow?

@c(macbar_settings_install)
func settingsInstall(
    change: @escaping TextEvent,
    openFile: @escaping Event,
    openNotificationSettings: @escaping Event,
    closed: @escaping Event,
) {
    events = SettingsModel.Events(
        change: { preferences in
            if let json = encode(preferences) {
                json.withCString(change)
            }
        },
        openFile: { openFile() },
        openNotificationSettings: { openNotificationSettings() },
        closed: { closed() },
    )
}

@c(macbar_settings_show)
func settingsShow(_ json: UnsafePointer<CChar>) {
    guard let events, let content = decode(Content.self, from: json) else { return }
    if let settings {
        settings.model.show(content)
    } else {
        settings = SettingsWindow(model: SettingsModel(content: content, events: events))
    }
    settings?.show()
}

@c(macbar_settings_update)
func settingsUpdate(_ json: UnsafePointer<CChar>) {
    guard let settings, settings.window.isVisible, let content = decode(Content.self, from: json) else { return }
    settings.model.show(content)
}

@c(macbar_settings_notifications)
func settingsNotifications(off: Bool) {
    settings?.model.show(notificationsOff: off)
}

/// Closes every window as its close button would.
@c(macbar_windows_close)
func windowsClose() {
    for window in NSApp.windows where window.isVisible && window.styleMask.contains(.closable) {
        window.performClose(nil)
    }
}

@c(macbar_about_show)
func aboutShow(_ json: UnsafePointer<CChar>) {
    decode(About.self, from: json)?.show()
}

private func decode<Value: Decodable>(_: Value.Type, from json: UnsafePointer<CChar>) -> Value? {
    let decoder = JSONDecoder()
    decoder.keyDecodingStrategy = .convertFromSnakeCase
    do {
        return try decoder.decode(Value.self, from: Data(String(cString: json).utf8))
    } catch {
        report("\(Value.self) could not be read: \(error)")
        return nil
    }
}

private func encode(_ preferences: Preferences) -> String? {
    let encoder = JSONEncoder()
    encoder.keyEncodingStrategy = .convertToSnakeCase
    do {
        return try String(bytes: encoder.encode(preferences), encoding: .utf8)
    } catch {
        report("the preferences could not be written: \(error)")
        return nil
    }
}

private func report(_ message: String) {
    FileHandle.standardError.write(Data("macbar: \(message)\n".utf8))
}
