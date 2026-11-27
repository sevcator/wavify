This is Rodio 0.19.0, under its original MIT/Apache-2.0 licenses.

Wavify adds `Decoder::new_with_media_source` in `src/decoder/mod.rs`.
It passes a Symphonia `MediaSource` through without the `ReadSeekSource`
adapter, which reports a seekable source with no byte length. Symphonia's
ISO-MP4 reader requires a length for seekable inputs; the adapter causes
AAC/fMP4 initialization to panic even for complete cached files.

The added constructor preserves file lengths and lets a growing stream
advertise that it is not yet seekable, so fragmented MP4 plays while loading.
Existing Rodio APIs and decoders remain unchanged.
