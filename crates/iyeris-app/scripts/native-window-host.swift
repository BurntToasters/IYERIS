import ApplicationServices
import AppKit
import CoreGraphics
import Foundation

struct FixtureError: Error, CustomStringConvertible {
  var description: String
  init(_ description: String) { self.description = description }
}

func emit(_ value: [String: Any]) {
  let data = try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys])
  FileHandle.standardOutput.write(data)
  FileHandle.standardOutput.write(Data([0x0a]))
}

func fail(_ message: String) -> Never {
  FileHandle.standardError.write(Data("native-window-host: \(message)\n".utf8))
  exit(2)
}

func pidArgument(_ value: String?) -> pid_t {
  guard let value, let pid = Int32(value), pid > 0 else { fail("expected a positive process id") }
  return pid
}

func axElement(_ pid: pid_t) -> AXUIElement {
  AXUIElementCreateApplication(pid)
}

func axValue(_ element: AXUIElement, _ name: String) -> Any? {
  var value: CFTypeRef?
  guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else { return nil }
  return value
}

func stringValue(_ value: Any?) -> String? {
  guard let value else { return nil }
  if let string = value as? String { return string }
  if let attributed = value as? NSAttributedString { return attributed.string }
  if let number = value as? NSNumber { return number.stringValue }
  return nil
}

func axChildren(_ element: AXUIElement) -> [AXUIElement] {
  axValue(element, "AXChildren") as? [AXUIElement] ?? []
}

func axWindows(_ app: AXUIElement) -> [AXUIElement] {
  axValue(app, "AXWindows") as? [AXUIElement] ?? []
}

func pointValue(_ element: AXUIElement, _ name: String, size: Bool) -> [String: Double]? {
  guard let raw = axValue(element, name) else { return nil }
  let value = raw as! AXValue
  if size {
    var result = CGSize.zero
    guard AXValueGetValue(value, .cgSize, &result) else { return nil }
    return ["width": result.width, "height": result.height]
  }
  var result = CGPoint.zero
  guard AXValueGetValue(value, .cgPoint, &result) else { return nil }
  return ["x": result.x, "y": result.y]
}

func axNode(_ element: AXUIElement, depth: Int, counter: inout Int) -> [String: Any] {
  counter += 1
  let attributes: [(String, String)] = [
    ("role", "AXRole"), ("subrole", "AXSubrole"), ("title", "AXTitle"),
    ("description", "AXDescription"), ("value", "AXValue"),
    ("identifier", "AXIdentifier"), ("help", "AXHelp"),
  ]
  var node: [String: Any] = [:]
  for (key, name) in attributes {
    if let value = stringValue(axValue(element, name)) { node[key] = value }
  }
  if let position = pointValue(element, "AXPosition", size: false) { node["position"] = position }
  if let size = pointValue(element, "AXSize", size: true) { node["size"] = size }
  if let focused = axValue(element, "AXFocused") as? NSNumber { node["focused"] = focused.boolValue }

  if depth < 10 && counter < 2500 {
    let children = axChildren(element)
    if !children.isEmpty {
      node["children"] = children.prefix(500).map { axNode($0, depth: depth + 1, counter: &counter) }
    }
  }
  return node
}

func containsWindowKey(_ element: AXUIElement, _ key: String, depth: Int = 0, budget: inout Int) -> Bool {
  budget -= 1
  if budget < 0 || depth > 10 { return false }
  let names = ["AXTitle", "AXDescription", "AXValue", "AXIdentifier", "AXHelp"]
  if names.contains(where: { stringValue(axValue(element, $0)) == key }) { return true }
  return axChildren(element).contains { containsWindowKey($0, key, depth: depth + 1, budget: &budget) }
}

func windowKey(_ element: AXUIElement) -> String? {
  var budget = 2500
  if containsWindowKey(element, "main", budget: &budget) { return "main" }
  budget = 2500
  if budget > 0 && containsWindowKey(element, "iyeris-window-1", budget: &budget) { return "iyeris-window-1" }
  // Window indices grow monotonically within the fixture process. Keep the accepted range
  // bounded so unrelated AX labels can never be treated as a window key.
  for index in 2...64 {
    budget = 2500
    let candidate = "iyeris-window-\(index)"
    if containsWindowKey(element, candidate, budget: &budget) { return candidate }
  }
  return nil
}

func windowRows(_ pid: pid_t, options: CGWindowListOption) -> [[String: Any]] {
  let rows = CGWindowListCopyWindowInfo(options, kCGNullWindowID) as? [[String: Any]] ?? []
  return rows.compactMap { row in
    guard (row[kCGWindowOwnerPID as String] as? NSNumber)?.int32Value == pid,
          let number = row[kCGWindowNumber as String] as? NSNumber
    else { return nil }
    let bounds = row[kCGWindowBounds as String] as? [String: NSNumber] ?? [:]
    let rect: [String: Double] = [
      "x": bounds["X"]?.doubleValue ?? 0,
      "y": bounds["Y"]?.doubleValue ?? 0,
      "width": bounds["Width"]?.doubleValue ?? 0,
      "height": bounds["Height"]?.doubleValue ?? 0,
    ]
    return [
      "windowId": number.uint32Value,
      "title": row[kCGWindowName as String] as? String ?? "",
      "onScreen": (row[kCGWindowIsOnscreen as String] as? NSNumber)?.boolValue ?? false,
      "layer": (row[kCGWindowLayer as String] as? NSNumber)?.intValue ?? -1,
      "bounds": rect,
      "ownerPid": pid,
    ]
  }
}

func nativeWindows(_ pid: pid_t) -> [[String: Any]] {
  let options: CGWindowListOption = [.optionOnScreenOnly, .excludeDesktopElements]
  return windowRows(pid, options: options).filter { ($0["layer"] as? Int) == 0 }
}

func allOwnedWindows(_ pid: pid_t) -> [[String: Any]] {
  let options: CGWindowListOption = [.optionAll, .excludeDesktopElements]
  return windowRows(pid, options: options)
}

func processDetails(_ pid: pid_t) -> [String: Any] {
  let application = NSRunningApplication(processIdentifier: pid)
  let frontmost = NSWorkspace.shared.frontmostApplication
  let policy = application?.activationPolicy
  let policyName: String? = {
    guard let policy else { return nil }
    switch policy {
    case .regular: return "regular"
    case .accessory: return "accessory"
    case .prohibited: return "prohibited"
    @unknown default: return "unknown"
    }
  }()
  let policyValue: Any = policyName.map { $0 as Any } ?? NSNull()
  return [
    "processActive": application?.isActive ?? false,
    "activationPolicy": policy?.rawValue ?? -1,
    "activationPolicyName": policyValue,
    "frontmostApplication": [
      "pid": frontmost?.processIdentifier ?? -1,
      "name": frontmost?.localizedName ?? "",
      "bundleId": frontmost?.bundleIdentifier ?? "",
    ],
  ]
}

func activateProcess(_ pid: pid_t) -> [String: Any] {
  guard let application = NSRunningApplication(processIdentifier: pid) else {
    fail("no running application for pid \(pid)")
  }
  let activated = application.activate(options: [.activateAllWindows])
  return [
    "pid": pid,
    "activationReturned": activated,
    "processDetails": processDetails(pid),
  ]
}

func snapshot(_ pid: pid_t) -> [String: Any] {
  guard AXIsProcessTrusted() else {
    fail("Accessibility permission is unavailable for this runner; AX/window proof cannot be collected")
  }
  let app = axElement(pid)
  let windows = axWindows(app)
  let rows = windows.map { window -> [String: Any] in
    var counter = 0
    var node = axNode(window, depth: 0, counter: &counter)
    node["windowKey"] = windowKey(window) ?? NSNull()
    return node
  }
  var focusedWindow: [String: Any] = [:]
  if let raw = axValue(app, "AXFocusedWindow") {
    let focused = raw as! AXUIElement
    var counter = 0
    focusedWindow = axNode(focused, depth: 0, counter: &counter)
    focusedWindow["windowKey"] = windowKey(focused) ?? NSNull()
  }
  var focusedElement: [String: Any] = [:]
  if let raw = axValue(app, "AXFocusedUIElement") {
    let focused = raw as! AXUIElement
    var counter = 0
    focusedElement = axNode(focused, depth: 0, counter: &counter)
  }
  return [
    "pid": pid,
    "processDetails": processDetails(pid),
    "nativeWindows": nativeWindows(pid),
    "accessibilityWindows": rows,
    "focusedWindow": focusedWindow,
    "focusedElement": focusedElement,
  ]
}

func raiseWindow(_ pid: pid_t, key: String) {
  guard AXIsProcessTrusted() else { fail("Accessibility permission is unavailable; cannot focus a specific native window") }
  let app = axElement(pid)
  guard let window = axWindows(app).first(where: { candidate in
    var budget = 2500
    return containsWindowKey(candidate, key, budget: &budget)
  }) else { fail("AX window \(key) is missing") }
  let status = AXUIElementPerformAction(window, "AXRaise" as CFString)
  guard status == .success else { fail("AXRaise \(key) failed with status \(status.rawValue)") }
  emit(["raised": key, "status": status.rawValue])
}

func postKey(_ pid: pid_t, name: String, modifiers: Set<String>) {
  let keyCodes: [String: CGKeyCode] = [
    "a": 0, "k": 40, "l": 37, "n": 45, "o": 31, "w": 13,
    "return": 36, "enter": 36, "escape": 53, "tab": 48,
  ]
  guard let code = keyCodes[name.lowercased()] else { fail("unsupported key \(name)") }
  guard let down = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: true),
        let up = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: false)
  else { fail("could not construct a \(name) keyboard event") }
  var flags: CGEventFlags = []
  if modifiers.contains("command") { flags.insert(.maskCommand) }
  if modifiers.contains("shift") { flags.insert(.maskShift) }
  if modifiers.contains("option") { flags.insert(.maskAlternate) }
  if modifiers.contains("control") { flags.insert(.maskControl) }
  down.flags = flags
  up.flags = flags
  down.postToPid(pid)
  usleep(25_000)
  up.postToPid(pid)
  emit(["postedKey": name, "modifiers": Array(modifiers).sorted(), "pid": pid])
}

func postText(_ pid: pid_t, value: String) {
  let units = Array(value.utf16)
  guard !units.isEmpty,
        let event = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: true)
  else { fail("could not construct a text keyboard event") }
  units.withUnsafeBufferPointer { buffer in
    if let base = buffer.baseAddress {
      event.keyboardSetUnicodeString(stringLength: units.count, unicodeString: base)
    }
  }
  event.postToPid(pid)
  let release = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: false)
  release?.postToPid(pid)
  emit(["postedTextCharacters": value.count, "pid": pid])
}

let args = Array(CommandLine.arguments.dropFirst())
guard let command = args.first else { fail("expected snapshot, raise, key, or text") }
switch command {
case "trust":
  emit(["accessibilityTrusted": AXIsProcessTrusted()])
case "snapshot":
  emit(snapshot(pidArgument(args.dropFirst().first)))
case "native":
  let pid = pidArgument(args.dropFirst().first)
  emit([
    "pid": pid,
    "processDetails": processDetails(pid),
    "nativeWindows": nativeWindows(pid),
    "allOwnedWindows": allOwnedWindows(pid),
  ])
case "activate":
  emit(activateProcess(pidArgument(args.dropFirst().first)))
case "raise":
  guard args.count >= 3 else { fail("raise needs pid and window key") }
  raiseWindow(pidArgument(args.dropFirst().first), key: args[2])
case "key":
  guard args.count >= 3 else { fail("key needs pid and key name") }
  postKey(pidArgument(args.dropFirst().first), name: args[2], modifiers: Set(args.dropFirst(3)))
case "text":
  guard args.count >= 3 else { fail("text needs pid and text") }
  postText(pidArgument(args.dropFirst().first), value: args[2])
default:
  fail("unknown command \(command)")
}
