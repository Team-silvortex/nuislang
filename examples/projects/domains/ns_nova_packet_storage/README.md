# Strict packet and image storage

The native callback reads its grid and binding slots from the public constants
in [PixelMagicImageSurface](../../../../stdlib/pixelmagic/lib/image_surface.ns).
The [callback](main.ns) sends a packet window through `link ... = output`
and receives it with `link ... = input`. A second pair returns the frame
window before Nuis decides whether to present it.
By default it binds the received packet at fragment slot 2 and an immutable
snapshot of 768 packed pixels at slot 3.
PixelMagic's Nuis `fill_checkerboard` borrows the callback's buffer and writes
the 32x24 image through its row and pixel loops; no host code generates it.
Nuis reads the first pixel and calls `recolor_run` on the first row. It
snapshots the result, overwrites the first source pixel, then frees the Buffer.
Before touching Data or Shader it requires a successful fill and run stats
`(end, written, checksum) == (4, 4, 17113021440)`. On rejection, returning
releases the snapshot. On success, the GPU must see all four green source
pixels, not the later overwrite. These are synchronous
uploads, not zero-copy device memory or persistent resource state.

On macOS with a Metal device, run from the repository root:

```sh
cargo run -p nuis -- build examples/projects/domains/ns_nova_packet_storage target/strict-storage --packaging-mode native-session-aot-bundle:frame
cargo run -p nuis -- run-artifact target/strict-storage --native-session frame --open-args '' --event-args 0 --event-args 2 --event-args 3 --event-args 4 --event-args 5 --event-args 6 --event-args -1 --event-args 1 --close-args ''
```

Expect three draws but only two presentations. Channel 0 presents an inverted
cyan/yellow checkerboard. Channel 2 draws and receives a frame, then releases it.
Channel 3 rejects an invalid fill phase. Channels 4, 5 and 6 all change pixels
after a successful fill, but fail validation: starting at 8 gives
`(12, 4, 17113021440)`, starting at 1 gives `(4, 3, 12834766080)`,
and changing green by one gives `(4, 4, 17113021444)`. None issues a draw
or advances the completion clock. Channel -1 skips allocation entirely.
Channel 1 then presents the opposite phase. The four recolored pixels become
a 20x5 magenta strip. Its first 5x5 block has alpha 27, 29 and 28 on the
three GPU readbacks, so the released
frame is distinguishable from both visible frames. Each draw crosses the
same Data output/input pair once. Look for two `native_session_frame`
receipts of 76,800 bytes: their digests must match readbacks one and three.
The test also checks the storage upload hashes, uniform payloads,
every pixel, pipe/draw/present order, dispatch count and the full callback
states against an independent reference run:

```sh
cargo test -p nuis --test strict_packet_draw --locked -j1 -- --test-threads=1
```
