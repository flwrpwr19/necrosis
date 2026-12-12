// Exercise the macOS Accessibility bridge in a real, live native preview.
import ApplicationServices
import Darwin
import Foundation

struct SmokeFailure: Error, CustomStringConvertible {
    let description: String
    init(_ description: String) { self.description = description }
}

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    let result = AXUIElementCopyAttributeValue(element, name as CFString, &value)
    return result == .success ? value : nil
}

func element(in window: AXUIElement, role: String, named name: String) -> AXUIElement? {
    let nameAttribute = role == kAXStaticTextRole ? kAXValueAttribute : kAXTitleAttribute
    var pending = [window]
    while let candidate = pending.popLast() {
        if attribute(candidate, kAXRoleAttribute) as? String == role,
           attribute(candidate, nameAttribute) as? String == name {
            return candidate
        }
        let children = attribute(candidate, kAXChildrenAttribute) as? [AXUIElement] ?? []
        pending.append(contentsOf: children.reversed())
    }
    return nil
}

func waitFor<T>(_ description: String, preview: Process, read: () -> T?) throws -> T {
    let deadline = ProcessInfo.processInfo.systemUptime + 8
    while preview.isRunning && ProcessInfo.processInfo.systemUptime < deadline {
        if let result = read() { return result }
        Thread.sleep(forTimeInterval: 0.05)
    }
    throw SmokeFailure("Timed out waiting for \(description)")
}

func require(_ condition: Bool, _ description: String) throws {
    if !condition { throw SmokeFailure(description) }
}

func actionNames(_ element: AXUIElement) throws -> [String] {
    var actions: CFArray?
    let result = AXUIElementCopyActionNames(element, &actions)
    try require(result == .success, "Could not read accessibility actions: \(result.rawValue)")
    return actions as? [String] ?? []
}

func typeIntoPreview(_ text: String, pid: pid_t) throws {
    // A quartz event addressed to the preview leaves the user's other apps alone.
    let key: CGKeyCode = 7
    guard let down = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: true),
          let up = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: false) else {
        throw SmokeFailure("Could not construct preview keyboard events")
    }
    let characters = Array(text.utf16)
    down.keyboardSetUnicodeString(stringLength: characters.count, unicodeString: characters)
    down.postToPid(pid)
    up.postToPid(pid)
}

func check(binary: URL, demo: URL) throws {
    let files = FileManager.default
    let directory = files.temporaryDirectory.appendingPathComponent("necrosis-ax-\(UUID())")
    try files.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? files.removeItem(at: directory) }
    let source = directory.appendingPathComponent("counter.nc")
    let original = try String(contentsOf: demo, encoding: .utf8)
    try original.write(to: source, atomically: true, encoding: .utf8)

    let logURL = directory.appendingPathComponent("preview.log")
    try Data().write(to: logURL)
    let log = try FileHandle(forWritingTo: logURL)
    let preview = Process()
    preview.executableURL = binary
    preview.arguments = [
        "preview", "--native", source.path, "--surface", "CounterView",
        "--pulse", "model.count=0", "--pulse", "model.name=Ada", "--no-color",
    ]
    preview.standardOutput = log
    preview.standardError = log
    try preview.run()
    defer {
        if preview.isRunning {
            preview.terminate()
            let deadline = ProcessInfo.processInfo.systemUptime + 1
            while preview.isRunning && ProcessInfo.processInfo.systemUptime < deadline {
                Thread.sleep(forTimeInterval: 0.02)
            }
            if preview.isRunning { kill(preview.processIdentifier, SIGKILL) }
        }
        preview.waitUntilExit()
    }

    let app = AXUIElementCreateApplication(preview.processIdentifier)
    let timeout = AXUIElementSetMessagingTimeout(app, 0.5)
    try require(timeout == .success, "Could not configure AX messaging timeout")
    do {
        let window = try waitFor("CounterView accessibility window", preview: preview) {
            let windows = attribute(app, kAXWindowsAttribute) as? [AXUIElement] ?? []
            return windows.first { attribute($0, kAXTitleAttribute) as? String == "CounterView" }
        }
        func find(_ role: String, _ name: String) throws -> AXUIElement {
            try waitFor("\(role) \(name)", preview: preview) {
                element(in: window, role: role, named: name)
            }
        }

        _ = try find(kAXStaticTextRole, "Count: 0")
        let increment = try find(kAXButtonRole, "Increment")
        _ = try find(kAXButtonRole, "Reset")
        let name = try find(kAXTextFieldRole, "Name")
        try require(attribute(name, kAXValueAttribute) as? String == "Ada", "Name should expose Ada")
        let focus = AXUIElementSetAttributeValue(name, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        try require(focus == .success, "AX focus request failed: \(focus.rawValue)")
        _ = try waitFor("Name to receive focus", preview: preview) {
            (attribute(name, kAXFocusedAttribute) as? Bool) == true ? true : nil
        }
        try typeIntoPreview("x", pid: preview.processIdentifier)
        _ = try waitFor("the keyboard edit to reach the Name pulse", preview: preview) {
            attribute(name, kAXValueAttribute) as? String == "Adax" ? true : nil
        }
        _ = try find(kAXStaticTextRole, "Hello, Adax!")

        let press = AXUIElementPerformAction(increment, kAXPressAction as CFString)
        try require(press == .success, "AX press on Increment failed: \(press.rawValue)")
        _ = try find(kAXStaticTextRole, "Count: 1")

        let replacement = original
            .replacingOccurrences(of: "Button(\"Reset\", on_press:", with: "Button(\"Reset\", disabled: true, on_press:")
            .replacingOccurrences(of: "label: \"Name\"", with: "label: \"Display name\"")
        try replacement.write(to: source, atomically: true, encoding: .utf8)
        let renamed = try find(kAXTextFieldRole, "Display name")
        try require(attribute(renamed, kAXValueAttribute) as? String == "Adax", "Reload lost the edited Name pulse")
        try require(element(in: window, role: kAXTextFieldRole, named: "Name") == nil, "Old field remained exposed")
        _ = try find(kAXStaticTextRole, "Count: 1")
        let disabled = try find(kAXButtonRole, "Reset")
        try require(!(try actionNames(disabled)).contains(kAXPressAction), "Disabled Reset advertises AXPress")
        // macOS can report success for delivery of an action that has no effect.
        // Check the mounted state after the requests reach the preview instead.
        _ = AXUIElementPerformAction(disabled, kAXPressAction as CFString)
        _ = AXUIElementPerformAction(increment, kAXPressAction as CFString)
        let refocus = AXUIElementSetAttributeValue(renamed, kAXFocusedAttribute as CFString, kCFBooleanTrue)
        try require(refocus == .success, "Reloaded field rejected AX focus: \(refocus.rawValue)")
        _ = try waitFor("the reloaded field to receive focus", preview: preview) {
            (attribute(renamed, kAXFocusedAttribute) as? Bool) == true ? true : nil
        }
        try require(element(in: window, role: kAXStaticTextRole, named: "Count: 1") != nil,
                    "A disabled or stale press changed the counter")

        let current = try find(kAXButtonRole, "Increment")
        try require(AXUIElementPerformAction(current, kAXPressAction as CFString) == .success, "Reloaded Increment rejected AXPress")
        _ = try find(kAXStaticTextRole, "Count: 2")
    } catch {
        let output = (try? String(contentsOf: logURL, encoding: .utf8)) ?? ""
        throw SmokeFailure("\(error)\n\(output)")
    }
}

do {
    let args = CommandLine.arguments
    try require(args.count == 2, "Usage: swift scripts/native-a11y-smoke.swift <necrosis binary>")
    try require(AXIsProcessTrusted(), "Allow Accessibility access for the terminal running this check")
    let script = URL(fileURLWithPath: args[0]).standardizedFileURL
    let demo = script.deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("demo/phase5-native.nc")
    try check(binary: URL(fileURLWithPath: args[1]).standardizedFileURL, demo: demo)
    print("macOS AX smoke passed for roles, names, focus, press, and live reload")
} catch {
    FileHandle.standardError.write(Data("\(error)\n".utf8))
    exit(1)
}
