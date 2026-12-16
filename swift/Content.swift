import Foundation

/// What Rust shows in the window; `Content` in `src/settings_window.rs`.
struct Content: Decodable, Equatable {
    var preferences: Preferences
    var terminals: [AppChoice]
    var editors: [AppChoice]
    var file: String
    var problem: String?
    var error: String?
}

struct AppChoice: Decodable, Equatable, Identifiable {
    var name: String
    var bundleId: String

    var id: String {
        name
    }
}

/// The preferences document of `docs/settings.md`. Rust owns the rules: it
/// parses every edit strictly and answers with what it accepted.
struct Preferences: Codable, Equatable {
    var icon: IconStyle
    var checks: Checks
    var notify: Notify
    var terminal: String
    var editor: String

    enum IconStyle: String, Codable {
        case template
        case colour
    }

    struct Checks: Codable, Equatable {
        var macMinutes: Int
        var githubMinutes: Int
    }

    struct Notify: Codable, Equatable {
        var doctorFails: Bool
        var doctorWarns: Bool
        var updatePassing: Bool
        var loginWaiting: Bool
        var clickOpens: ClickOpens
        var quietHours: QuietHours
    }

    enum ClickOpens: String, Codable {
        case map
        case menu
    }

    struct QuietHours: Codable, Equatable {
        var enabled: Bool
        var from: TimeOfDay
        var to: TimeOfDay
    }
}

/// An edit: what the window showed, and what it should become. Rust refuses it
/// when the file says something else by then.
struct Edit: Encodable {
    var from: Preferences
    var to: Preferences
}

/// `HH:MM` on a 24-hour clock, as a `DatePicker` reads and writes it.
struct TimeOfDay: Codable, Equatable {
    var hour: Int
    var minute: Int

    init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        let text = try container.decode(String.self)
        let parts = text.split(separator: ":").compactMap { Int($0) }
        guard parts.count == 2 else {
            throw DecodingError.dataCorruptedError(in: container, debugDescription: "expected HH:MM, got \(text)")
        }
        hour = parts[0]
        minute = parts[1]
    }

    func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        try container.encode(String(format: "%02d:%02d", hour, minute))
    }

    /// This time on a fixed day, so a clock change never moves it.
    var date: Date {
        get {
            Calendar.current.date(from: DateComponents(year: 2001, month: 1, day: 1, hour: hour, minute: minute))
                ?? .distantPast
        }
        set {
            let parts = Calendar.current.dateComponents([.hour, .minute], from: newValue)
            hour = parts.hour ?? hour
            minute = parts.minute ?? minute
        }
    }
}
