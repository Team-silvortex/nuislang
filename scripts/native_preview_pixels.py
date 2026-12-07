"""Independent source-to-upload and readback pixel oracles for the native preview gates."""
import re


def pixels(width, height):
    return bytes(channel for y in range(height) for x in range(width)
                 for channel in ((x + width) % 256, (3 * y + height) % 256, (7 * x + 5 * y) % 256))


def ppm(width, height, rgb):
    return f"P6\n{width} {height}\n255\n".encode() + rgb


def source_crop(src, x, y, stride=160, *, width=80, height=60):
    return ppm(width, height, b"".join(src[3 * (stride * row + x):3 * (stride * row + x + width)]
                                      for row in range(y, y + height)))


def source_upload(src, stride, x0, y0, width, height):
    assert stride > 0 and len(src) % (3 * stride) == 0
    assert width > 0 and 0 <= x0 <= stride - width
    assert height > 0 and 0 <= y0 <= len(src) // (3 * stride) - height
    upload = bytearray()
    for row in range(24):
        y = y0 + row * height // 24
        for col in range(32):
            x = x0 + col * width // 32
            pos = 3 * (stride * y + x)
            upload.extend(src[pos:pos + 3] + b"\xff")
    return bytes(upload)


def preview_result(upload, *, threshold):
    rgba, rgb = bytearray(), bytearray()
    for row in range(24):
        line = bytearray()
        for col in range(32):
            pos = 4 * (row * 32 + col)
            r, g, b = (255 - c for c in upload[pos:pos + 3])
            if threshold:
                r = g = b = 255 if (77 * r + 150 * g + 29 * b + 128) // 256 >= 129 else 0
            line.extend(bytes((r, g, b, 213 if row == col == 0 else 255)) * 5)
        rgba.extend(line * 5)
        rgb.extend(b"".join(line[i:i + 3] for i in range(0, len(line), 4)) * 5)
    return (rgba, ppm(160, 120, rgb), fnv1a64(upload))


def oracle(src, stride, x0, y0, width, height):
    return preview_result(source_upload(src, stride, x0, y0, width, height), threshold=True)


def fnv1a64(payload):
    h = 0xcbf29ce484222325
    for byte in payload:
        h = ((h ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return f"0x{h:016x}"


def check_provider_frames(bundle, views, last_tick=0):
    stream = (bundle / "nuis.runtime.provider-result-stream.toml").read_text()
    header, *frames = stream.split("[[frame]]\n")
    assert f"frame_count = {len(views)}" in header.splitlines() and len(frames) == len(views)
    for i, (rgba, _, digest) in enumerate(views):
        assert (bundle / f"nuis.runtime.provider-result.{i:04}.bin").read_bytes() == rgba, (bundle, i)
        assert f"fragment.storage.3:immutable-upload-le:u32:768:3072:{digest}" in frames[i], (bundle, i)
        ticks = re.findall(r'^completion_wire = "nuis-yir-provider-physical-completion-v1\|shader\.clock\.frame\.v1\|'
                           r'apple\.mach-continuous\.v1\|metal\.command-buffer\.completed\|([1-9]\d*)"$', frames[i], re.M)
        assert len(ticks) == 1 and int(ticks[0]) > last_tick, (bundle, i, ticks)
        last_tick = int(ticks[0])
    return last_tick
