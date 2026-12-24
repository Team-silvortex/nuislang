"""Independent source-to-upload and readback pixel oracles for the native preview gates."""
import re
import struct

DEFAULT_GRID = (32, 24)


def pixels(width, height):
    return bytes(channel for y in range(height) for x in range(width)
                 for channel in ((x + width) % 256, (3 * y + height) % 256, (7 * x + 5 * y) % 256))


def ppm(width, height, rgb):
    return f"P6\n{width} {height}\n255\n".encode() + rgb


def source_crop(src, x, y, stride=160, *, width=80, height=60):
    return ppm(width, height, b"".join(src[3 * (stride * row + x):3 * (stride * row + x + width)]
                                      for row in range(y, y + height)))


def source_upload(src, stride, x0, y0, width, height, *, grid=DEFAULT_GRID):
    assert stride > 0 and len(src) % (3 * stride) == 0
    assert width > 0 and 0 <= x0 <= stride - width
    assert height > 0 and 0 <= y0 <= len(src) // (3 * stride) - height
    columns, rows = grid
    assert 1 <= columns <= 2048 and 1 <= rows <= 2048
    upload = bytearray()
    for row in range(rows):
        y = y0 + row * height // rows
        for col in range(columns):
            x = x0 + col * width // columns
            pos = 3 * (stride * y + x)
            upload.extend(src[pos:pos + 3] + b"\xff")
    return bytes(upload)


def mirror_rows(upload, *, grid=DEFAULT_GRID):
    # Mirror sampled texels within each row, not source columns or RGBA bytes.
    columns, rows = grid
    stride = 4 * columns
    assert columns > 0 and rows > 0 and len(upload) == stride * rows
    return b"".join(upload[pos:pos + 4] for row in range(0, len(upload), stride)
                    for pos in range(row + stride - 4, row - 1, -4))


def preview_result(upload, *, threshold, grayscale=False, grid=DEFAULT_GRID):
    columns, rows = grid
    # This oracle covers exact integer display scales, independently on each axis.
    assert columns > 0 and rows > 0 and 160 % columns == 0 and 120 % rows == 0
    assert len(upload) == columns * rows * 4
    scale_x, scale_y = 160 // columns, 120 // rows
    rgba, rgb = bytearray(), bytearray()
    for row in range(rows):
        line = bytearray()
        for col in range(columns):
            pos = 4 * (row * columns + col)
            r, g, b = (255 - c for c in upload[pos:pos + 3])
            if grayscale or threshold:
                luma = (77 * r + 150 * g + 29 * b + 128) // 256
                if threshold:
                    luma = 255 if luma >= 129 else 0
                r = g = b = luma
            line.extend(bytes((r, g, b, 213 if row == col == 0 else 255)) * scale_x)
        rgba.extend(line * scale_y)
        rgb.extend(b"".join(line[i:i + 3] for i in range(0, len(line), 4)) * scale_y)
    return (rgba, ppm(160, 120, rgb), fnv1a64(upload))


def oracle(src, stride, x0, y0, width, height):
    return preview_result(source_upload(src, stride, x0, y0, width, height), threshold=True)


def fnv1a64(payload):
    h = 0xcbf29ce484222325
    for byte in payload:
        h = ((h ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return f"0x{h:016x}"


def storage_field(slot, digest, grid):
    count = grid[0] * grid[1]
    return f"fragment.storage.{slot}:immutable-upload-le:u32:{count}:{4 * count}:{digest}"


def check_preview_bindings(wire, digest, *, grayscale=False, slots=(2, 3), grid=DEFAULT_GRID):
    """Check both the content identities and all four lanes of the preview packet."""
    fields = wire.split("|")
    uniform_slot, storage_slot = slots
    assert 0 <= uniform_slot <= 30 and 0 <= storage_slot <= 30 and uniform_slot != storage_slot
    storage = storage_field(storage_slot, digest, grid)
    uniform = struct.pack("<4f", 4109 + (65536 if grayscale else 0), 266, 134, 0)
    expected = f"fragment.uniform.{uniform_slot}:immutable-le:f32:4:{fnv1a64(uniform)}:{uniform.hex()}"
    assert [f for f in fields if f.startswith("fragment.storage.")] == [storage], wire
    assert [f for f in fields if f.startswith("fragment.uniform.")] == [expected], wire
    return storage, expected


def check_dispatch_receipt(directory, index, header, frame, rgba):
    """Join an intercepted live request to the persisted result, not just its pixels."""
    source, module, instruction, node, resource, wire = (
        directory / f"dispatch-{index}.txt").read_text().splitlines()
    for record, key, expected in (
        (header, "source_yir_fnv1a64", source),
        (frame, "module", module),
        (frame, "instruction", instruction),
        (frame, "node", node),
        (frame, "resource", resource),
        (frame, "dispatch_arguments", wire),
        (frame, "payload_hash", fnv1a64(rgba)),
    ):
        assert re.findall(rf'^{key} = "([^"]+)"$', record, re.M) == [expected], (index, key)
    assert re.findall(r"^index = (\d+)$", frame, re.M) == [str(index)], index


def check_provider_frames(bundle, views, last_tick=0, *, color_bindings=False, capture_dir=None,
                          slots=(2, 3), grid=DEFAULT_GRID):
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text()
    header, *frames = stream.split("[[frame]]\n")
    assert f"frame_count = {len(views)}" in header.splitlines() and len(frames) == len(views)
    if capture_dir is not None:
        assert {p.name for p in capture_dir.glob("dispatch-*.txt")} == {
            f"dispatch-{i}.txt" for i in range(len(views))
        }, "missing or extra captured draw"
    for i, (rgba, _, digest) in enumerate(views):
        assert (bundle / f"nuis.runtime.provider-result.{i:04}.bin").read_bytes() == rgba, (bundle, i)
        if capture_dir is not None:
            check_dispatch_receipt(capture_dir, i, header, frames[i], rgba)
        if color_bindings:
            calls = re.findall(r'^dispatch_arguments = "([^"]+)"$', frames[i], re.M)
            assert len(calls) == 1 and f"index = {i}" in frames[i].splitlines(), frames[i]
            check_preview_bindings(calls[0], digest, slots=slots, grid=grid)
        else:
            assert storage_field(slots[1], digest, grid) in frames[i], (bundle, i)
        ticks = re.findall(r'^completion_wire = "nuis-yir-provider-physical-completion-v1\|shader\.clock\.frame\.v1\|'
                           r'apple\.mach-continuous\.v1\|metal\.command-buffer\.completed\|([1-9]\d*)"$', frames[i], re.M)
        assert len(ticks) == 1 and int(ticks[0]) > last_tick, (bundle, i, ticks)
        last_tick = int(ticks[0])
    return last_tick
