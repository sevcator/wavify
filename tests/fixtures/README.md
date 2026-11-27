`aac-silence.mp4` is a synthetic ISO-BMFF fragmented MP4: 44 AAC-LC packets
of stereo silence at 44.1 kHz. It contains no recorded music or user metadata.
The `free` atom pads it beyond the player's initial 8192-byte sniff threshold.

The fixture checks streaming startup before EOF, completed streams, cached
file decoding, and seeking. In Rodio 0.19's generic Read+Seek adapter these
MP4 inputs panic because the adapter advertises seekability but no length.
