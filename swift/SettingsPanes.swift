import AppKit
import SwiftUI

struct GeneralPane: View {
    @Bindable var model: SettingsModel

    var body: some View {
        Pane(model: model) {
            Section {
                Picker("Menu bar icon", selection: $model[\.icon]) {
                    Text("Monochrome").tag(Preferences.IconStyle.template)
                    Text("Coloured by state").tag(Preferences.IconStyle.colour)
                }
            }
            Section {
                Picker("This Mac", selection: $model[\.checks.macMinutes]) {
                    ForEach([5, 15, 30], id: \.self) { Text("Every \($0) minutes") }
                }
                Picker("GitHub", selection: $model[\.checks.githubMinutes]) {
                    ForEach([15, 30], id: \.self) { Text("Every \($0) minutes") }
                    Text("Every hour").tag(60)
                }
            } header: {
                Text("Check for changes")
            } footer: {
                Footnote("macbar also checks when the Mac wakes, after a commit and after mac apply.")
            }
            Section {
                AppPicker("Run commands in", choices: model.content.terminals, selection: $model[\.terminal])
                AppPicker("Open files in", choices: model.content.editors, selection: $model[\.editor])
            } footer: {
                if model.content.problem == nil {
                    HStack {
                        Footnote("Saved in \(model.content.file)")
                            .truncationMode(.middle)
                            .textSelection(.enabled)
                        Spacer()
                        Button("Open File", action: model.openFile)
                            .buttonStyle(.link)
                            .font(.footnote)
                    }
                    .lineLimit(1)
                }
            }
        }
    }
}

struct NotificationsPane: View {
    @Bindable var model: SettingsModel

    var body: some View {
        VStack(spacing: 0) {
            if model.notificationsOff {
                NoticeForm("macOS shows none of macbar's notifications.", symbol: "bell.slash.fill") {
                    Button("Open System Settings", action: model.openNotificationSettings)
                }
            }
            form
        }
    }

    private var form: some View {
        Pane(model: model) {
            Section("Notify when") {
                Toggle("A doctor check fails", isOn: $model[\.notify.doctorFails])
                Toggle("A doctor check warns", isOn: $model[\.notify.doctorWarns])
                Toggle("An update PR passes its checks", isOn: $model[\.notify.updatePassing])
                Toggle("A setting waits for a logout", isOn: $model[\.notify.loginWaiting])
            }
            Section {
                Picker("Clicking a notification opens", selection: $model[\.notify.clickOpens]) {
                    Text("The Map").tag(Preferences.ClickOpens.map)
                    Text("The menu").tag(Preferences.ClickOpens.menu)
                }
            }
            Section {
                Toggle("Quiet hours", isOn: $model[\.notify.quietHours.enabled])
                if model[\.notify.quietHours.enabled] {
                    TimePicker("From", time: $model[\.notify.quietHours.from])
                    TimePicker("To", time: $model[\.notify.quietHours.to])
                }
            } footer: {
                Footnote("What happens in quiet hours is not announced later.")
            }
        }
    }
}

/// A pane: what needs attention first, then its settings, disabled while
/// macbar cannot read the file they are saved in. The two are separate forms
/// because a section that comes or goes rebuilds the rest of its form, which
/// would take the keyboard focus out of the control being edited.
private struct Pane<Settings: View>: View {
    let model: SettingsModel
    @ViewBuilder let settings: Settings

    var body: some View {
        VStack(spacing: 0) {
            if let problem = model.content.problem {
                NoticeForm(problem, symbol: "exclamationmark.triangle.fill") {
                    Button("Open File", action: model.openFile)
                }
            }
            if let error = model.content.error {
                NoticeForm(error, symbol: "exclamationmark.triangle.fill") { EmptyView() }
            }
            Form { settings }
                .fittedGroupedStyle()
                .disabled(model.content.problem != nil)
        }
        .frame(width: 480)
    }
}

private extension View {
    /// System Settings' form style at its own height, so the window fits it.
    func fittedGroupedStyle() -> some View {
        formStyle(.grouped)
            .scrollDisabled(true)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// One thing that needs attention, with what can be done about it.
private struct NoticeForm<Action: View>: View {
    let text: String
    let symbol: String
    let action: Action

    init(_ text: String, symbol: String, @ViewBuilder action: () -> Action) {
        self.text = text
        self.symbol = symbol
        self.action = action()
    }

    var body: some View {
        Form {
            HStack {
                Label {
                    Text(text).textSelection(.enabled)
                } icon: {
                    Image(systemName: symbol).foregroundStyle(.orange)
                }
                Spacer()
                action
            }
        }
        .fittedGroupedStyle()
        // The settings' form brings its own margin above its first section.
        .padding(.bottom, -20)
    }
}

private struct Footnote: View {
    let text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        Text(text).font(.footnote).foregroundStyle(.secondary)
    }
}

private struct TimePicker: View {
    let title: String
    @Binding var time: TimeOfDay

    init(_ title: String, time: Binding<TimeOfDay>) {
        self.title = title
        _time = time
    }

    var body: some View {
        DatePicker(title, selection: $time.date, displayedComponents: .hourAndMinute)
    }
}

/// A picker of apps, each with its own icon.
private struct AppPicker: View {
    let title: String
    let choices: [AppChoice]
    @Binding var selection: String

    init(_ title: String, choices: [AppChoice], selection: Binding<String>) {
        self.title = title
        self.choices = choices
        _selection = selection
    }

    var body: some View {
        Picker(title, selection: $selection) {
            ForEach(choices) { choice in
                Label {
                    Text(choice.name)
                } icon: {
                    if let icon = choice.icon {
                        Image(nsImage: icon)
                    }
                }
                .labelStyle(.titleAndIcon)
            }
        }
    }
}

private extension AppChoice {
    /// The app's icon at menu size, when the app is installed.
    var icon: NSImage? {
        guard let app = NSWorkspace.shared.urlForApplication(withBundleIdentifier: bundleId) else { return nil }
        let icon = NSWorkspace.shared.icon(forFile: app.path)
        icon.size = NSSize(width: 16, height: 16)
        return icon
    }
}
