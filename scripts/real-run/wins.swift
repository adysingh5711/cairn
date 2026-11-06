// Prints the CGWindowID of the "Logos Basecamp" window that belongs to the process id in argv[1]. Used by real-run.sh for screencapture -l.
import CoreGraphics
import Foundation
let pid = Int(CommandLine.arguments[1])!
let l = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
for w in l where (w["kCGWindowOwnerPID"] as? Int) == pid && (w["kCGWindowName"] as? String) == "Logos Basecamp" {
    print(w["kCGWindowNumber"]!)
    break
}
