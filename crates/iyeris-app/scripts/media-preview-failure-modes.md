# Native media Preview and Quick Look failure inventory

Written before the native media fixture scripts and cases.

1. Media fixtures are nondeterministic, require an external encoder on each run, or launch host playback/audio.
2. A valid video opens as unsupported/error, exposes no duration, or displays a frame with incorrect dimensions or pixels.
3. Malformed, unsupported, or over-limit video/audio is accepted as playable, loses its useful error, or triggers unbounded reads.
4. Default autoplay starts video or audio without user input; enabling the setting does not match v3 video behavior.
5. Ordinary Preview audio autoplays when v3 keeps it paused, including after enabling video autoplay.
6. Quick Look uses stale autoplay settings or starts media after its request becomes stale.
7. Play/pause controls report state without changing playback, or pause leaves audio/video advancing.
8. Seeking changes the displayed timestamp but not the media position, is unbounded, or fails at either end.
9. Mute or volume state changes visually but does not alter media output; setting either state causes an unexpected playback start.
10. Closing Preview or Quick Look, switching selection, or opening another file leaves a decoder or playback session active.
11. Preview and Quick Look share playback time, mute, volume, or page state unexpectedly, or Quick Look input reaches the ordinary Preview beneath it.
12. Playback state, controls, timestamps, or errors are inaccessible or cannot be reached with real keyboard/pointer input.
13. Media pixels are inferred from labels or a placeholder instead of a decoded frame from the fixture file.
14. A tiny fixture's codecs, container metadata, or timing vary by host and make later Linux/Windows runs impossible to repeat.
