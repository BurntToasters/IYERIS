# Native media fixture contract

`rgbw-tone.mp4` is a checked-in, 19,643-byte ISO BMFF sample. Its H.264 video is
64 × 36 at 4 fps for four seconds, with solid one-second red, green, blue, and
white sections in that order. It also contains a four-second mono AAC 440 Hz
tone at 44.1 kHz. The video source is converted from BT.601 to the BT.709 matrix
before encoding, and the MP4 explicitly tags the matrix as BT.709. This keeps
the flat colors consistent across AVFoundation and FFmpeg decoders. Its color
primaries and transfer characteristics are intentionally unspecified; only
the matrix conversion is under test.

The checked-in file is the reproducible fixture input: test setup copies its
bytes and verifies this SHA-256, so fixture runs need no encoder. To regenerate,
use four one-second 64 × 36 RGB color sources at 4 fps and a four-second mono
440 Hz sine source. Encode H.264 Baseline/yuv420p plus AAC after converting the
source YUV matrix from BT.601 to BT.709; set MP4 matrix metadata to BT.709.
The checked file has video keyframes at 0, 2, and 3 seconds, 16 frame timestamps
from 0 through 3.75 seconds, and exactly four seconds of audio. Verify keyframe
timing with `ffprobe` and sample each segment center with zero tolerance in the
AVFoundation pixel sampler before changing the pinned hash.

AVFoundation sampled segment centers at 0.25, 1.25, 2.25, and 3.25 seconds as
`(253, 0, 0)`, `(0, 255, 1)`, `(0, 0, 254)`, and `(254, 254, 254)` at 64 × 36.
Screenshot checks retain a 35-level tolerance for decoder and compositor
rounding. SHA-256:
`55f2357edeb8f144d738998dbe0a9fde3af59d871919146752f79192adec82ab`.

The fixture script creates an eight-second, mono, 44.1 kHz, PCM16 WAV with a
440 Hz sine wave. It writes malformed MP4/WAV inputs, an unsupported `.bin`,
and 1 MiB + 1 byte video/audio files to the fresh fixture root. The test run
needs no encoder and never asks the desktop to open or play media.
