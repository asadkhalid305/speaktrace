import Foundation
import CoreAudio

/// Read-only Core Audio activity metadata; this never opens a microphone or reads audio.
/// A positive signal is not proof of a meeting, and a negative signal is not proof of privacy.
@available(macOS 14.2, *)
enum MicrophoneActivity {
    enum QueryError: Error {
        case osStatus(OSStatus)
        case malformedData
    }

    static func inputProcessIDs(excluding excluded: Set<pid_t>) throws -> Set<pid_t> {
        var address = AudioObjectPropertyAddress(
            mSelector: kAudioHardwarePropertyProcessObjectList,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain
        )
        let system = AudioObjectID(kAudioObjectSystemObject)
        var bytes: UInt32 = 0
        var status = AudioObjectGetPropertyDataSize(system, &address, 0, nil, &bytes)
        guard status == noErr else { throw QueryError.osStatus(status) }
        guard Int(bytes) % MemoryLayout<AudioObjectID>.size == 0 else { throw QueryError.malformedData }
        var objects = [AudioObjectID](repeating: 0, count: Int(bytes) / MemoryLayout<AudioObjectID>.size)
        if bytes > 0 {
            status = objects.withUnsafeMutableBytes { buffer in
                AudioObjectGetPropertyData(system, &address, 0, nil, &bytes, buffer.baseAddress!)
            }
            guard status == noErr else { throw QueryError.osStatus(status) }
            guard Int(bytes) <= objects.count * MemoryLayout<AudioObjectID>.size,
                  Int(bytes) % MemoryLayout<AudioObjectID>.size == 0 else { throw QueryError.malformedData }
            objects = Array(objects.prefix(Int(bytes) / MemoryLayout<AudioObjectID>.size))
        }
        var active = Set<pid_t>()
        for object in objects {
            var running: UInt32 = 0
            try readScalar(object, kAudioProcessPropertyIsRunningInput, &running)
            if running == 0 { continue }
            var pid: pid_t = 0
            try readScalar(object, kAudioProcessPropertyPID, &pid)
            guard pid > 0 else { throw QueryError.malformedData }
            if !excluded.contains(pid) { active.insert(pid) }
        }
        return active
    }

    private static func readScalar<T: FixedWidthInteger>(_ object: AudioObjectID, _ selector: AudioObjectPropertySelector, _ value: inout T) throws {
        var address = AudioObjectPropertyAddress(mSelector: selector, mScope: kAudioObjectPropertyScopeGlobal, mElement: kAudioObjectPropertyElementMain)
        var size = UInt32(MemoryLayout<T>.size)
        let status = withUnsafeMutablePointer(to: &value) { pointer in
            AudioObjectGetPropertyData(object, &address, 0, nil, &size, UnsafeMutableRawPointer(pointer))
        }
        guard status == noErr else { throw QueryError.osStatus(status) }
        guard size == UInt32(MemoryLayout<T>.size) else { throw QueryError.malformedData }
    }
}
