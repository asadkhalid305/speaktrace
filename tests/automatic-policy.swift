import Foundation

@main
struct AutomaticPolicyTests {
    static func main() {
        var episode = InputEpisode()
        let trusted: (pid_t) -> Bool = { $0 == 1 }
        precondition(!episode.permitsInput(isTrusted: trusted))
        precondition(episode.update([1]))
        precondition(episode.permitsInput(isTrusted: trusted))
        precondition(episode.update([1, 2]))
        precondition(!episode.permitsInput(isTrusted: trusted))
        let prompt = episode.generation
        precondition(!episode.update([2, 1]))
        precondition(episode.confirm(prompt))
        precondition(episode.permitsInput(isTrusted: trusted))
        precondition(episode.update([2]))
        precondition(episode.permitsInput(isTrusted: trusted))
        precondition(episode.update([]))
        precondition(!episode.permitsInput(isTrusted: trusted))
        precondition(episode.update([1, 2]))
        precondition(!episode.confirm(prompt))
        precondition(!episode.permitsInput(isTrusted: trusted))
        print("Automatic consent policy passed")
    }
}
