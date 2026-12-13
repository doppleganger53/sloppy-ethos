from __future__ import annotations

import os
from pathlib import Path
from struct import pack

import pytest
from PIL import Image

from tools.sim.lab.visual import annotate_layout, compare_frame

KEY = "SensorList/X20RS-FCC/1.6.6/present"
FRAME = pack("<4H", 0x001F, 0xFFFF, 0xF800, 0x07E0)
COLORS = [(255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 255)]


def _baseline(path: Path, pixels=COLORS, size=(2, 2)) -> None:
    image = Image.new("RGB", size)
    image.putdata(pixels)
    image.save(path)


def _compare(tmp_path: Path, raw=FRAME, **kwargs):
    return compare_frame(raw, 2, 2, output=tmp_path / "report", key=KEY, baseline=tmp_path / "baseline.png", **kwargs)


def test_missing_baseline_exports_bottom_up_little_endian_frame_without_approving(tmp_path):
    result = _compare(tmp_path)
    assert result["status"] == "review"
    assert result["name"] == "present"
    assert result["actual"] == f"{KEY}/actual.png"
    assert "expected" not in result and "diff" not in result
    assert not (tmp_path / "baseline.png").exists()
    with Image.open(tmp_path / "report" / result["actual"]) as actual:
        assert actual.tobytes() == bytes(channel for color in COLORS for channel in color)


def test_all_rgb565_values_match_gui_rounding(tmp_path):
    # Every RGB565 level is representable, including those Pillow would round down.
    values = range(65536)
    expected = [
        (round((v >> 11) * 255 / 31), round(((v >> 5) & 63) * 255 / 63), round((v & 31) * 255 / 31)) for v in values
    ]
    baseline = tmp_path / "baseline.png"
    _baseline(baseline, expected, size=(65536, 1))
    before = baseline.read_bytes()
    result = compare_frame(pack("<65536H", *values), 65536, 1, output=tmp_path, key=KEY, baseline=baseline)
    assert result["status"] == "pass"
    assert "diff" not in result
    assert (tmp_path / result["expected"]).read_bytes() == before == baseline.read_bytes()


def test_crop_uses_display_coordinates_and_excludes_changes_outside_box(tmp_path):
    _baseline(tmp_path / "baseline.png", COLORS[:2], (2, 1))
    result = _compare(tmp_path, raw=b"\x00" * 4 + FRAME[4:], crop=(0, 0, 2, 1))
    assert result["status"] == "pass"
    with Image.open(tmp_path / "report" / result["actual"]) as actual:
        assert actual.size == (2, 1)


@pytest.mark.parametrize("channel", [0, 1, 2])
def test_single_channel_difference_marks_only_changed_pixel(tmp_path, channel):
    altered = list(COLORS[-1])
    altered[channel] -= 1
    _baseline(tmp_path / "baseline.png", COLORS[:-1] + [tuple(altered)])
    result = _compare(tmp_path)
    assert result["status"] == "fail"
    assert "1 of 4" in result["message"]
    with Image.open(tmp_path / "report" / result["diff"]) as diff:
        assert diff.getpixel((1, 1)) == (255, 0, 128)
        for xy in ((0, 0), (1, 0), (0, 1)):
            assert len(set(diff.getpixel(xy))) == 1


def test_size_mismatch_keeps_both_screens_and_identifies_dimensions(tmp_path):
    _baseline(tmp_path / "baseline.png", size=(4, 1))
    result = _compare(tmp_path)
    assert result["status"] == "fail"
    assert "2x2" in result["message"] and "4x1" in result["message"]
    assert "diff" not in result
    assert all((tmp_path / "report" / result[name]).is_file() for name in ("expected", "actual"))


@pytest.mark.parametrize("with_baseline", [False, True])
def test_solid_color_never_passes_or_becomes_review_candidate(tmp_path, with_baseline):
    if with_baseline:
        _baseline(tmp_path / "baseline.png", [COLORS[0]] * 4)
    result = _compare(tmp_path, raw=pack("<4H", *([0xF800] * 4)))
    assert result["status"] == "fail"
    assert "blank" in result["message"].lower()


@pytest.mark.parametrize("damage", ["non-png", "truncated", "bad-crc", "hidden", "animated"])
def test_broken_or_transparent_reference_cannot_pass(tmp_path, damage):
    baseline = tmp_path / "baseline.png"
    _baseline(baseline)
    if damage == "non-png":
        baseline.write_bytes(b"not a PNG")
    elif damage == "truncated":
        baseline.write_bytes(baseline.read_bytes()[:-1])
    elif damage == "bad-crc":
        data = bytearray(baseline.read_bytes())
        data[-13] ^= 1
        baseline.write_bytes(data)
    elif damage == "hidden":
        with Image.open(baseline) as source:
            hidden = source.convert("RGBA")
        hidden.putalpha(0)
        hidden.save(baseline)
    else:
        with Image.open(baseline) as source:
            first = source.copy()
        first.save(baseline, save_all=True, append_images=[Image.new("RGB", first.size)])
    before = baseline.read_bytes()
    result = _compare(tmp_path)
    assert result["status"] == "fail" and "baseline" in result["message"]
    assert baseline.read_bytes() == before


@pytest.mark.parametrize(
    "raw,width,height", [(FRAME[:-1], 2, 2), (FRAME + b"\0", 2, 2), (b"", 0, 2), (FRAME, -2, -2), (FRAME, 2.0, 2)]
)
def test_invalid_frames_refused_before_writes(tmp_path, raw, width, height):
    with pytest.raises(ValueError, match="RGB565"):
        compare_frame(raw, width, height, output=tmp_path, key=KEY, baseline=tmp_path / "base.png")
    assert not list(tmp_path.iterdir())


@pytest.mark.parametrize("crop", [(-1, 0, 2, 2), (0, 1, 2, 1), (0, 0, 3, 2), (0, 0, 1.5, 2)])
def test_invalid_crop_cannot_create_padded_or_empty_evidence(tmp_path, crop):
    with pytest.raises(ValueError, match="crop"):
        _compare(tmp_path, crop=crop)
    assert not list(tmp_path.iterdir())


@pytest.mark.parametrize("key", ["", "../escape", "sub/../escape", "/absolute", r"C:\escape", r"..\escape"])
def test_report_paths_must_stay_in_output(tmp_path, key):
    with pytest.raises(ValueError, match="key"):
        compare_frame(FRAME, 2, 2, output=tmp_path / "report", key=key, baseline=tmp_path / "base.png")
    assert not list(tmp_path.iterdir())


def test_new_capture_cannot_be_its_own_missing_baseline(tmp_path):
    with pytest.raises(ValueError, match="baseline"):
        compare_frame(FRAME, 2, 2, output=tmp_path, key=KEY, baseline=tmp_path / KEY / "actual.png")
    assert not list(tmp_path.iterdir())


@pytest.mark.parametrize("alias", ["actual.png", "expected.png", "diff.png", "layout.png"])
def test_report_cannot_overwrite_baseline_even_via_hardlink(tmp_path, alias):
    baseline = tmp_path / "baseline.png"
    _baseline(baseline, list(reversed(COLORS)))
    before = baseline.read_bytes()
    folder = tmp_path / "report" / KEY
    folder.mkdir(parents=True)
    os.link(baseline, folder / alias)
    with pytest.raises(ValueError, match="baseline"):
        _compare(tmp_path)
    assert baseline.read_bytes() == before
    assert list(folder.iterdir()) == [folder / alias]


@pytest.fixture
def layout_capture(tmp_path):
    raw = pack("<4H", 0xF800, 0x07E0, 0x001F, 0xFFFF) * (64 * 40 // 4)
    baseline = tmp_path / "baseline.png"
    _baseline(baseline, COLORS * (56 * 32 // 4), (56, 32))
    image = compare_frame(raw, 64, 40, output=tmp_path, key=KEY, baseline=baseline, crop=(4, 3, 60, 35))
    assert image["status"] == "pass"
    return image


@pytest.mark.parametrize(
    "boxes",
    [
        [],
        [[0, 0, 56, 32]] * 2,  # Same measurement repeated, touching each edge.
        [[-5, 2, 0, 10], [1, 1, 20, 0]],
        [[0, 0, 20, 8], [0, 6, 20, 8]],  # Two pixels of line spacing.
        [[0, 0, 20, 16], [0, 13, 20, 16]],  # Three pixels but less than a quarter.
        [[0, 0, 20, 12], [18, 0, 20, 12]],  # Narrow vertical sliver.
    ],
)
def test_layout_skips_empty_duplicate_and_minor_intersections(tmp_path, layout_capture, boxes):
    before = layout_capture.copy()
    annotate_layout(tmp_path, layout_capture, boxes)
    assert layout_capture == before
    assert not (tmp_path / KEY / "layout.png").exists()


def test_layout_marks_intersection_at_quarter_of_shorter_box_once(tmp_path, layout_capture):
    image = layout_capture
    actual = tmp_path / image["actual"]
    before = actual.read_bytes()
    annotate_layout(tmp_path, image, [[4, 2, 24, 20], [15, 19, 28, 12], [15, 19, 28, 12]])
    assert image["status"] == "pass" and actual.read_bytes() == before
    assert image["layout"] == f"{KEY}/layout.png"
    assert all(s in image["layoutMessage"] for s in ("Advisory", "present", "overlap (pink) × 1", "ink"))
    with Image.open(actual) as original, Image.open(tmp_path / image["layout"]) as overlay:
        assert original.size == overlay.size == (56, 32)
        assert original.getpixel((15, 19)) != overlay.getpixel((15, 19))
        assert original.getpixel((15, 22)) == overlay.getpixel((15, 22))


def test_layout_marks_clipping_at_crop_edges_including_offscreen_text(tmp_path, layout_capture):
    image = layout_capture
    annotate_layout(
        tmp_path,
        image,
        [[-3, 2, 12, 9], [52, 3, 10, 7], [11, -2, 5, 12], [15, 28, 5, 5], [60, 24, 20, 15], [-3, 2, 12, 9]],
    )
    assert image["status"] == "pass"
    assert "clipping (amber) × 5" in image["layoutMessage"] and "overlap (pink) × 0" in image["layoutMessage"]
    with Image.open(tmp_path / image["actual"]) as original, Image.open(tmp_path / image["layout"]) as overlay:
        for pixel in ((0, 2), (55, 3), (11, 0), (15, 31), (55, 24)):
            assert original.getpixel(pixel) != overlay.getpixel(pixel)
