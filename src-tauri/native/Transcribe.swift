import Foundation
import AVFoundation
import Speech
import Darwin

func finish(_ result: [String: String], _ code: Int32 = 0) -> Never {
    if let data = try? JSONSerialization.data(withJSONObject: result), let line = String(data: data, encoding: .utf8) { print(line) }
    fflush(stdout)
    exit(code)
}

@main
struct Transcriber {
static func main() {
// Stop if the app disappears unexpectedly, including a crash or force quit.
guard let parentValue = ProcessInfo.processInfo.environment["SPEAKTRACE_PARENT_PID"],
      let parentPID = Int32(parentValue), getppid() == parentPID else { exit(1) }
let parentMonitor = DispatchSource.makeProcessSource(identifier: parentPID, eventMask: .exit, queue: .global())
parentMonitor.setEventHandler { exit(1) }
parentMonitor.resume()
if getppid() != parentPID { exit(1) }
if CommandLine.arguments.contains("--automatic") {
    guard #available(macOS 14.2, *) else { finish(["status": "error", "detail": "Automatic capture requires macOS 14.2 or later."], 1) }
    withExtendedLifetime(parentMonitor) { AutomaticCapture(parentPID: parentPID).run() }
    return
}

let semaphore = DispatchSemaphore(value: 0)
let permissionSignal = DispatchSemaphore(value: 0)
let stopSignal = DispatchSemaphore(value: 0)
let stopLock = NSLock()
var stopRequested = false
func wasStopped() -> Bool {
    stopLock.lock(); defer { stopLock.unlock() }
    return stopRequested
}
DispatchQueue.global().async {
    if readLine() == "stop" {
        stopLock.lock(); stopRequested = true; stopLock.unlock()
        stopSignal.signal()
        permissionSignal.signal()
    }
}
var speechStatus = SFSpeechRecognizer.authorizationStatus()
if speechStatus == .notDetermined {
    SFSpeechRecognizer.requestAuthorization { status in speechStatus = status; permissionSignal.signal() }
    if permissionSignal.wait(timeout: .now() + 60) == .timedOut { finish(["error": "Permission request timed out. Try again when you are ready to respond to the macOS prompt."], 1) }
}
if wasStopped() { finish(["error": "Sample stopped before speech could be transcribed."], 1) }
guard speechStatus == .authorized else { finish(["error": "Speech recognition permission was denied. Allow it in System Settings → Privacy & Security → Speech Recognition."], 1) }
var micAllowed = AVCaptureDevice.authorizationStatus(for: .audio) == .authorized
if AVCaptureDevice.authorizationStatus(for: .audio) == .notDetermined {
    AVCaptureDevice.requestAccess(for: .audio) { allowed in micAllowed = allowed; permissionSignal.signal() }
    if permissionSignal.wait(timeout: .now() + 60) == .timedOut { finish(["error": "Permission request timed out. Try again when you are ready to respond to the macOS prompt."], 1) }
}
if wasStopped() { finish(["error": "Sample stopped before speech could be transcribed."], 1) }
guard micAllowed else { finish(["error": "Microphone permission was denied. Allow it in System Settings → Privacy & Security → Microphone."], 1) }
guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: "en-US")), recognizer.isAvailable, recognizer.supportsOnDeviceRecognition else {
    finish(["error": "On-device English speech recognition is unavailable on this Mac. Check that offline speech recognition is installed and try again."], 1)
}
// The main thread waits for the recording to finish, so recognition callbacks
// must run on a different queue.
let recognitionQueue = OperationQueue()
recognitionQueue.maxConcurrentOperationCount = 1
recognizer.queue = recognitionQueue
let sampleStarted = Date()
let engine = AVAudioEngine()
let request = SFSpeechAudioBufferRecognitionRequest()
request.requiresOnDeviceRecognition = true
request.shouldReportPartialResults = true
let input = engine.inputNode
let format = input.outputFormat(forBus: 0)
guard format.sampleRate > 0 && format.channelCount > 0 else { finish(["error": "No microphone input is available."], 1) }
input.installTap(onBus: 0, bufferSize: 1024, format: format) { buffer, _ in request.append(buffer) }
let resultLock = NSLock()
var lastText = ""
var recognitionError: Error?
let task = recognizer.recognitionTask(with: request) { result, error in
    resultLock.lock()
    if let result = result { lastText = result.bestTranscription.formattedString }
    if let error = error { recognitionError = error }
    resultLock.unlock()
    if result?.isFinal == true || error != nil { semaphore.signal() }
}
do { try engine.start() } catch { input.removeTap(onBus: 0); task.cancel(); finish(["error": "Could not start microphone: \(error.localizedDescription)"], 1) }
_ = stopSignal.wait(timeout: .now() + 10)
engine.stop()
input.removeTap(onBus: 0)
request.endAudio()
_ = semaphore.wait(timeout: .now() + 15)
task.cancel()
resultLock.lock()
let text = lastText
let error = recognitionError
resultLock.unlock()
if text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
    if let error = error as NSError? {
        finish(["error": "Speech recognition failed: \(error.localizedDescription) (\(error.domain), code \(error.code))."], 1)
    }
    finish(["error": "No speech was recognised before the sample ended. Check the selected microphone and try again."], 1)
}
var usage = rusage()
getrusage(RUSAGE_SELF, &usage)
let cpuSeconds = Double(usage.ru_utime.tv_sec + usage.ru_stime.tv_sec) + Double(usage.ru_utime.tv_usec + usage.ru_stime.tv_usec) / 1_000_000
finish([
    "text": text,
    "recorded_at": ISO8601DateFormatter().string(from: sampleStarted),
    "elapsed_seconds": String(format: "%.2f", Date().timeIntervalSince(sampleStarted)),
    "helper_cpu_seconds": String(format: "%.3f", cpuSeconds),
    "helper_peak_bytes": String(usage.ru_maxrss)
])

}
}
