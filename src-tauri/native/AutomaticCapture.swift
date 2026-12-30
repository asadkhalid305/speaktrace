import AppKit
import AVFoundation
import CoreAudio
import Speech

/// Consent is bound to the exact observed set of input processes.
struct InputEpisode {
    private(set) var processes: Set<pid_t> = []
    private(set) var generation = 0
    private var confirmed = false

    mutating func update(_ next: Set<pid_t>) -> Bool {
        guard next != processes else { return false }
        let remainsWithinConsent = confirmed && !next.isEmpty && next.isSubset(of: processes)
        processes = next
        generation += 1
        confirmed = remainsWithinConsent
        return true
    }

    mutating func confirm(_ token: Int) -> Bool {
        guard token == generation, !processes.isEmpty else { return false }
        confirmed = true
        return true
    }

    func permitsInput(isTrusted: (pid_t) -> Bool) -> Bool {
        !processes.isEmpty && (confirmed || processes.allSatisfy(isTrusted))
    }
}

/// All controller state lives on the main queue. Audio buffers are copied before
/// the tap returns, and the number of copies waiting on the main queue is bounded.
@available(macOS 14.2, *)
final class AutomaticCapture {
    private let parentPID: pid_t
    private let slots = DispatchSemaphore(value: 12)
    private let workspace = NSWorkspace.shared
    private let clock = ISO8601DateFormatter()
    private let allowed: Set<String>
    private var engine: AVAudioEngine?
    private var recognizer: SFSpeechRecognizer?
    private var device: AudioDeviceID?
    private var episode = InputEpisode()
    private var inputGeneration = 0
    private var status = ""
    private var draining = false
    private var current: Utterance?
    private var pending: [Int: Utterance] = [:]
    private var sequence = 0
    private var lastBuffer = ProcessInfo.processInfo.systemUptime
    private var timer: Timer?
    private var observers: [NSObjectProtocol] = []

    private final class Utterance {
        let request = SFSpeechAudioBufferRecognitionRequest()
        let start = Date()
        let tick = ProcessInfo.processInfo.systemUptime
        let app: NSRunningApplication?
        var lastVoice = ProcessInfo.processInfo.systemUptime
        var end = Date()
        var task: SFSpeechRecognitionTask?
        var result: String?
        init(app: NSRunningApplication?) { self.app = app }
    }

    init(parentPID: pid_t) {
        self.parentPID = parentPID
        allowed = Set((ProcessInfo.processInfo.environment["SPEAKTRACE_TRUSTED_INPUT_APPS"] ?? "")
            .split(separator: ",").map(String.init))
    }

    func run() {
        observers.append(workspace.notificationCenter.addObserver(
            forName: NSWorkspace.willSleepNotification, object: nil, queue: .main
        ) { [weak self] _ in self?.halt("Mac went to sleep. Enable capture again when ready.", status: "paused") })
        observers.append(workspace.notificationCenter.addObserver(
            forName: NSWorkspace.sessionDidResignActiveNotification, object: nil, queue: .main
        ) { [weak self] _ in self?.halt("The Mac session became inactive.", status: "paused") })
        observers.append(NotificationCenter.default.addObserver(
            forName: .AVAudioEngineConfigurationChange, object: nil, queue: .main
        ) { [weak self] notice in
            guard let self, let engine = self.engine, notice.object as AnyObject? === engine else { return }
            self.halt("Audio configuration changed. Check the selected input and enable again.", status: "paused")
        })
        DispatchQueue.global().async { [weak self] in
            while let line = readLine() {
                DispatchQueue.main.async { self?.command(line) }
            }
            DispatchQueue.main.async { self?.halt("", status: "off") }
        }
        requestPermissions()
        RunLoop.main.run()
    }

    private func requestPermissions() {
        report("starting", "Checking microphone and speech permissions…")
        SFSpeechRecognizer.requestAuthorization { [weak self] speech in
            DispatchQueue.main.async {
                guard let self else { return }
                guard speech == .authorized else { self.halt("Allow Speech Recognition in macOS Privacy & Security.") }
                AVCaptureDevice.requestAccess(for: .audio) { [weak self] granted in
                    DispatchQueue.main.async {
                        guard let self else { return }
                        guard granted else { self.halt("Allow Microphone access in macOS Privacy & Security.") }
                        self.report("armed", "")
                        self.timer = Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in self?.checkActivity() }
                        self.checkActivity()
                    }
                }
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 120) { [weak self] in
            if self?.timer == nil { self?.halt("Permission request timed out.") }
        }
    }

    private func checkActivity() {
        guard AVCaptureDevice.authorizationStatus(for: .audio) == .authorized,
              SFSpeechRecognizer.authorizationStatus() == .authorized else {
            halt("Microphone or speech permission changed.")
        }
        if let engine {
            guard engine.isRunning, ProcessInfo.processInfo.systemUptime - lastBuffer < 3,
                  device == defaultInput() else {
                halt("The selected input changed or stopped responding. Enable again to use the current input.", status: "paused")
            }
        }
        do {
            applyActivity(try MicrophoneActivity.inputProcessIDs(excluding: [getpid(), parentPID]))
        } catch {
            halt("Microphone activity monitoring failed. Enable again to retry.")
        }
    }

    private func applyActivity(_ inputs: Set<pid_t>) {
        if episode.update(inputs) {
            if inputs.isEmpty, engine != nil {
                finishInput()
            } else {
                stopInput()
            }
        }
        guard !episode.processes.isEmpty else {
            if !draining && engine == nil { startInput() }
            return
        }
        let permitted = episode.permitsInput { pid in
            guard let bundle = NSRunningApplication(processIdentifier: pid)?.bundleIdentifier else { return false }
            let id = bundle.lowercased()
            if allowed.contains(bundle) { return true }
            if id == "com.openai.codex" || id.hasPrefix("com.openai.codex.helper") { return true }
            let meetingIndicators = ["zoom", "teams", "slack", "webex", "discord", "meet", "skype", "chrome", "firefox", "safari", "edge", "brave"]
            return !meetingIndicators.contains { id.contains($0) }
        }
        guard permitted else {
            let apps = episode.processes.sorted().compactMap { pid in
                NSRunningApplication(processIdentifier: pid)?.bundleIdentifier
            }
            let identity = apps.isEmpty ? "An unidentified process" : apps.joined(separator: ", ")
            report("consent", "Microphone activity: \(identity). This could be a meeting.")
            return
        }
        if engine == nil { startInput() }
    }

    private func command(_ line: String) {
        guard line.hasPrefix("confirm "), let token = Int(line.dropFirst(8)),
              token == episode.generation, status == "consent" else { return }
        // Re-read before accepting an approval issued against an older prompt.
        checkActivity()
        guard status == "consent", episode.confirm(token) else { return }
        checkActivity()
    }

    private func defaultInput() -> AudioDeviceID? {
        var address = AudioObjectPropertyAddress(mSelector: kAudioHardwarePropertyDefaultInputDevice,
            mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        var id: AudioDeviceID = 0
        var bytes = UInt32(MemoryLayout<AudioDeviceID>.size)
        let result = AudioObjectGetPropertyData(AudioObjectID(kAudioObjectSystemObject), &address, 0, nil, &bytes, &id)
        return result == noErr && id != 0 ? id : nil
    }

    private func startInput() {
        guard let device = defaultInput(), let recognizer = SFSpeechRecognizer(locale: Locale(identifier: "en-US")),
              recognizer.isAvailable, recognizer.supportsOnDeviceRecognition else {
            halt("No selected microphone or on-device English recognizer is available.")
        }
        let engine = AVAudioEngine()
        let input = engine.inputNode
        let format = input.outputFormat(forBus: 0)
        guard format.sampleRate > 0, format.channelCount > 0, format.commonFormat == .pcmFormatFloat32,
              !format.isInterleaved else { halt("The selected microphone format is unavailable.") }
        self.device = device
        self.recognizer = recognizer
        inputGeneration += 1
        let token = inputGeneration
        let slots = self.slots
        input.installTap(onBus: 0, bufferSize: 1024, format: format) { [weak self] buffer, _ in
            guard slots.wait(timeout: .now()) == .success else { return }
            guard let copy = AVAudioPCMBuffer(pcmFormat: buffer.format, frameCapacity: buffer.frameLength),
                  let source = buffer.floatChannelData, let dest = copy.floatChannelData else { slots.signal(); return }
            copy.frameLength = buffer.frameLength
            for channel in 0..<Int(buffer.format.channelCount) {
                dest[channel].update(from: source[channel], count: Int(buffer.frameLength))
            }
            DispatchQueue.main.async {
                defer { slots.signal() }
                guard let self, token == self.inputGeneration, self.engine != nil else { return }
                self.accept(copy)
            }
        }
        do { try engine.start() }
        catch { input.removeTap(onBus: 0); halt("Could not start the selected microphone.") }
        self.engine = engine
        lastBuffer = ProcessInfo.processInfo.systemUptime
        report("capturing", "Listening on the selected microphone.")
    }

    private func accept(_ buffer: AVAudioPCMBuffer) {
        let now = ProcessInfo.processInfo.systemUptime
        lastBuffer = now
        guard let channels = buffer.floatChannelData, buffer.frameLength > 0 else { return }
        let count = Int(buffer.frameLength)
        // Energy is a first-pass gate. It can mistake noise for speech.
        var energy: Float = 0
        for channel in 0..<Int(buffer.format.channelCount) {
            for index in 0..<count {
                let sample = channels[channel][index]
                energy += sample * sample
            }
        }
        let voice = energy / Float(count * Int(buffer.format.channelCount)) >= 0.000144
        if let utterance = current, now - utterance.lastVoice >= 0.9 || now - utterance.tick >= 20 {
            finishUtterance()
        }
        if voice, current == nil { startUtterance() }
        guard let utterance = current else { return }
        if voice { utterance.lastVoice = now; utterance.end = Date() }
        if utterance.result == nil { utterance.request.append(buffer) }
    }

    private func startUtterance() {
        guard let recognizer else { return }
        guard pending.count < 3 else { halt("Speech recognition fell behind. Enable again to retry.") }
        let utterance = Utterance(app: workspace.frontmostApplication)
        utterance.request.requiresOnDeviceRecognition = true
        utterance.request.shouldReportPartialResults = false
        sequence += 1
        let id = sequence
        pending[id] = utterance
        current = utterance
        utterance.task = recognizer.recognitionTask(with: utterance.request) { [weak self] result, error in
            DispatchQueue.main.async {
                guard let self, let item = self.pending[id] else { return }
                if let result, result.isFinal {
                    item.result = result.bestTranscription.formattedString
                    self.flushCompleted()
                } else if let error {
                    let failure = error as NSError
                    // Apple returns this for a request with no recognizable speech.
                    if failure.domain == "kAFAssistantErrorDomain", failure.code == 1110 {
                        item.result = ""
                        self.flushCompleted()
                    } else { self.halt("On-device speech recognition failed. Enable again to retry.") }
                }
            }
        }
    }

    private func finishUtterance() {
        guard let utterance = current else { return }
        current = nil
        utterance.request.endAudio()
        flushCompleted()
        DispatchQueue.main.asyncAfter(deadline: .now() + 15) { [weak self, weak utterance] in
            guard let self, let utterance, utterance.result == nil,
                  self.pending.values.contains(where: { $0 === utterance }) else { return }
            self.halt("On-device speech recognition timed out.")
        }
    }

    private func flushCompleted() {
        while let id = pending.keys.min(), let item = pending[id], item !== current, let text = item.result {
            do {
                let inputs = try MicrophoneActivity.inputProcessIDs(excluding: [getpid(), parentPID])
                if inputs != episode.processes {
                    applyActivity(inputs)
                    return
                }
            } catch {
                halt("Microphone activity monitoring failed. Enable again to retry.")
            }
            pending.removeValue(forKey: id)
            if !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                var event = ["kind": "segment", "text": text, "epoch": String(inputGeneration),
                             "start": clock.string(from: item.start), "end": clock.string(from: item.end),
                             "start_ms": String(UInt64(item.tick * 1000)), "end_ms": String(UInt64(item.lastVoice * 1000))]
                event["app_name"] = item.app?.localizedName
                event["app_bundle_id"] = item.app?.bundleIdentifier
                emit(event)
            }
        }
        if draining && pending.isEmpty {
            draining = false
            recognizer = nil
            startInput()
        }
    }

    private func releaseInput() {
        if let engine { engine.stop(); engine.inputNode.removeTap(onBus: 0) }
        engine = nil
    }

    private func finishInput() {
        releaseInput()
        draining = true
        report("finishing", "Microphone released. Finishing the last transcript.")
        finishUtterance()
        flushCompleted()
    }

    private func stopInput() {
        inputGeneration += 1
        releaseInput()
        draining = false
        recognizer = nil
        current = nil
        let discarded = pending
        pending.removeAll()
        for item in discarded.values { item.task?.cancel() }
    }

    private func halt(_ detail: String, status: String = "error") -> Never {
        stopInput()
        report(status, detail)
        exit(status == "error" ? 1 : 0)
    }

    private func report(_ value: String, _ detail: String) {
        guard value != status || value == "consent" && reportedGeneration != episode.generation else { return }
        status = value
        reportedGeneration = episode.generation
        emit(["kind": "status", "status": value, "detail": detail, "generation": String(episode.generation)])
    }
    private var reportedGeneration = -1

    private func emit(_ event: [String: String]) {
        guard let data = try? JSONSerialization.data(withJSONObject: event),
              let line = String(data: data, encoding: .utf8) else { exit(1) }
        print(line)
        fflush(stdout)
    }
}
