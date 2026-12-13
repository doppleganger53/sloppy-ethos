"""Save and compare exactly what the WebSimulator canvas displays."""

from __future__ import annotations

from io import BytesIO
from itertools import combinations
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw


def _canvas_levels(maximum: int) -> list[int]:
    # Pillow expands RGB565 by truncating. The GUI's Uint8ClampedArray rounds.
    return [round(round(value * maximum / 255) * 255 / maximum) for value in range(256)]


_RGB565_LEVELS = _canvas_levels(31) + _canvas_levels(63) + _canvas_levels(31)
_BLANK = "Blank capture. Check simulator startup and crop."


def _decode(raw: bytes, width: int, height: int, crop: tuple[int, int, int, int] | None) -> Image.Image:
    if not all(type(v) is int and v > 0 for v in (width, height)) or len(raw) != 2 * width * height:
        raise ValueError(f"Invalid RGB565 frame: got {len(raw)} bytes for {width}x{height}")
    if crop is not None:
        left, top, right, bottom = crop
        if not all(type(v) is int for v in crop) or not (0 <= left < right <= width and 0 <= top < bottom <= height):
            raise ValueError(f"Invalid crop {crop} for {width}x{height} frame")

    # Low bits are blue, rows are bottom-up. Match expandRgb565 in harness/run.py.
    frame = Image.frombytes("RGB", (width, height), raw, "raw", "BGR;16", 0, -1)
    if crop is not None:
        frame = frame.crop(crop)
    return frame.point(_RGB565_LEVELS)


def _read_png(data: bytes) -> Image.Image:
    # Pillow verify() stops at the IEND header, even if its checksum is missing.
    if not data.endswith(b"\0\0\0\0IEND\xae\x42\x60\x82"):
        raise ValueError("Incomplete PNG")
    with Image.open(BytesIO(data), formats=("PNG",)) as png:
        png.verify()
    with Image.open(BytesIO(data), formats=("PNG",)) as png:
        if png.is_animated:
            raise ValueError("Animated PNG")
        rgba = png.convert("RGBA")
        if rgba.getchannel("A").getextrema() != (255, 255):
            raise ValueError("Transparent PNG")
        return rgba.convert("RGB")


def compare_frame(
    raw: bytes,
    width: int,
    height: int,
    *,
    output: Path,
    key: str,
    baseline: Path,
    crop: tuple[int, int, int, int] | None = None,
) -> dict[str, str]:
    """Compare a display-space crop against an already cropped, read-only PNG."""
    if "\\" in key or ":" in key or any(part in ("", ".", "..") for part in key.split("/")):
        raise ValueError(f"Invalid visual report key {key!r}")
    directory = output / key
    actual_path = directory / "actual.png"
    expected_path = directory / "expected.png"
    diff_path = directory / "diff.png"
    root, reference = output.resolve(), baseline.resolve()
    for path in (actual_path, expected_path, diff_path, directory / "layout.png"):
        destination = path.resolve()
        if not destination.is_relative_to(root):
            raise ValueError("Visual report path escapes output directory")
        if destination == reference or (path.exists() and baseline.exists() and path.samefile(baseline)):
            raise ValueError("Visual report would overwrite its baseline")

    actual = _decode(raw, width, height, crop)
    directory.mkdir(parents=True, exist_ok=True)
    actual.save(actual_path)
    result = {"name": directory.name, "actual": actual_path.relative_to(output).as_posix(), "status": "fail"}
    blank = all(low == high for low, high in actual.getextrema())
    try:
        data = baseline.read_bytes()
    except FileNotFoundError:
        if blank:
            return {**result, "message": _BLANK}
        return {**result, "status": "review", "message": "No baseline. Review the capture before accepting it."}
    except OSError:
        return {**result, "message": "Could not read the baseline PNG."}
    try:
        expected = _read_png(data)
    except (OSError, SyntaxError, ValueError, Image.DecompressionBombError):
        return {**result, "message": "Invalid baseline. Supply a complete, opaque, single-frame PNG."}
    expected_path.write_bytes(data)
    result["expected"] = expected_path.relative_to(output).as_posix()
    if actual.size != expected.size:
        return {
            **result,
            "message": (
                f"Capture is {actual.width}x{actual.height}, baseline is {expected.width}x{expected.height}. "
                "Check the display size and crop."
            ),
        }

    red, green, blue = ImageChops.difference(actual, expected).split()
    mask = ImageChops.lighter(ImageChops.lighter(red, green), blue).point([0] + [255] * 255)
    changed = mask.histogram()[255]
    if changed:
        # Keep the screen recognizable and highlight even a one-channel, one-level change.
        diff = actual.convert("L").point(lambda level: level // 2).convert("RGB")
        diff.paste((255, 0, 128), mask=mask)
        diff.save(diff_path)
        result["diff"] = diff_path.relative_to(output).as_posix()
        message = f"{changed} of {actual.width * actual.height} pixels differ."
        return {**result, "message": f"{_BLANK} {message}" if blank else message}
    if blank:
        return {**result, "message": _BLANK}
    return {**result, "status": "pass", "message": "All pixels match the baseline."}


def annotate_layout(output: Path, image: dict, boxes: list[list[int]]) -> None:
    """Flag possible text collisions in capture coordinates without grading them."""
    rects = sorted({(x, y, x + w, y + h) for x, y, w, h in boxes if w > 0 and h > 0})
    if not rects:
        return
    actual = output / image["actual"]
    layout = actual.with_name("layout.png")
    if not all(path.resolve().is_relative_to(output.resolve()) for path in (actual, layout)):
        raise ValueError("Layout path escapes output directory")
    with Image.open(actual) as capture:
        marked = capture.convert("RGB")
    width, height = marked.size
    draw = ImageDraw.Draw(marked, "RGBA")
    clipped = overlaps = 0
    for x, y, right, bottom in rects:
        if x < 0 or y < 0 or right > width or bottom > height:
            # Pin even a wholly offscreen box to its nearest visible edge.
            bounds = [
                min(max(0, value), limit - 1)
                for value, limit in zip((x, y, right - 1, bottom - 1), (width, height, width, height))
            ]
            draw.rectangle(bounds, fill=(255, 174, 0, 42), outline=(236, 143, 0, 230))
            clipped += 1
    for (x1, y1, r1, b1), (x2, y2, r2, b2) in combinations(rects, 2):
        left, top = max(0, x1, x2), max(0, y1, y2)
        right, bottom = min(width, r1, r2), min(height, b1, b2)
        # Ignore tiny slivers and ordinary leading between consecutive lines.
        if right - left >= 3 and bottom - top >= max(3, min(b1 - y1, b2 - y2) / 4):
            draw.rectangle((left, top, right - 1, bottom - 1), fill=(246, 35, 105, 75), outline=(215, 0, 75, 230))
            overlaps += 1
    if clipped or overlaps:
        with layout.open("xb") as stream:
            marked.save(stream, format="PNG")
        image["layout"] = layout.relative_to(output).as_posix()
        image["layoutMessage"] = (
            f"Advisory for {image['name']} — possible clipping (amber) × {clipped}, overlap (pink) × {overlaps}. "
            "Font boxes may extend beyond visible ink."
        )
