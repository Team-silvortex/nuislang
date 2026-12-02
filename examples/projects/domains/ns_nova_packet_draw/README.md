# Strict packet draw

This small application session uses PixelMagic's inline render shader. Its Nuis
event callback sends an immutable four-word tint through a Data pipe, binds the
received window at fragment slot 2, and draws. Negative input returns before
either Data event. The callback observes the draw as `frame_ready` and stores
the receipt's clock, token and root in its own state, not the frame pixels.

On a Mac with the Metal render provider, run from the repository root:

```sh
cargo run -p nuis -- build examples/projects/domains/ns_nova_packet_draw target/strict-frame --packaging-mode native-session-aot-bundle:frame
cargo run -p nuis -- run-artifact target/strict-frame --native-session frame --open-args '' --event-args 0 --event-args -1 --event-args 1 --close-args ''
```

Expect two physical invocations: red, no draw, blue. Each draw receipt follows
its output/input pipe events. `cargo test -p nuis --test strict_packet_draw`
also compares the full callback state to a separate embedded-YIR run and checks
the transmitted uniform and RGBA8 readbacks. The draw clocks are 2, then 4:
each executed pass and completed draw advances Shader's logical clock once.
The skipped event retains the entire first receipt. This strict binary
needs live provider authority; it cannot substitute replay or reference rendering.
