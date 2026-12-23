#!/usr/bin/env python3
"""Validate a gpui-canvas scene/presentation JSON file (stdlib only)."""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

VALID_TYPES = {"rect", "diamond", "ellipse", "freehand", "arrow", "text", "frame"}
VALID_FILL_STYLES = {"hachure", "solid", "cross_hatch"}
VALID_STROKE_STYLES = {"solid", "dashed", "dotted"}
VALID_FONTS = {"hand", "sans", "mono"}
HEX_RE = re.compile(r"^#[0-9a-fA-F]{6}$")


def is_num(v: object) -> bool:
    return isinstance(v, (int, float)) and not isinstance(v, bool)


def check_vec2(obj: object, label: str, errors: list[str]) -> bool:
    if not isinstance(obj, dict) or not is_num(obj.get("x")) or not is_num(obj.get("y")):
        errors.append(f"{label}: expected {{x, y}} numbers")
        return False
    return True


def check_rect(obj: object, label: str, errors: list[str]) -> bool:
    if not isinstance(obj, dict):
        errors.append(f"{label}: expected rect object")
        return False
    for k in ("x", "y", "w", "h"):
        if not is_num(obj.get(k)):
            errors.append(f"{label}.{k}: expected number")
            return False
    return True


def validate_scene(path: Path) -> tuple[list[str], list[str], dict]:
    errors: list[str] = []
    warnings: list[str] = []
    stats = {"elements": 0, "slides": [], "by_type": {}}

    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except Exception as exc:
        return [f"invalid JSON: {exc}"], warnings, stats

    if not isinstance(data, dict):
        return ["root must be a JSON object"], warnings, stats

    if data.get("version") != 1:
        errors.append(f"version must be 1 (got {data.get('version')!r})")

    vp = data.get("viewport")
    if vp is not None:
        if not isinstance(vp, dict):
            errors.append("viewport must be an object")
        else:
            check_vec2(vp.get("offset"), "viewport.offset", errors)
            z = vp.get("zoom")
            if not is_num(z) or z < 0.1 or z > 8.0:
                errors.append(f"viewport.zoom must be in [0.1, 8.0] (got {z!r})")

    elements = data.get("elements")
    if not isinstance(elements, list):
        errors.append("elements must be a list")
        return errors, warnings, stats

    seen_ids: set[int] = set()
    max_id = 0
    slides: list[tuple[int, str, dict]] = []

    for i, el in enumerate(elements):
        prefix = f"elements[{i}]"
        if not isinstance(el, dict):
            errors.append(f"{prefix}: must be an object")
            continue

        eid = el.get("id")
        if not isinstance(eid, int) or isinstance(eid, bool) or eid <= 0:
            errors.append(f"{prefix}.id: must be a positive integer")
        elif eid in seen_ids:
            errors.append(f"{prefix}.id: duplicate id {eid}")
        else:
            seen_ids.add(eid)
            max_id = max(max_id, eid)

        gid = el.get("group_id")
        if gid is not None:
            if not isinstance(gid, int) or isinstance(gid, bool) or gid <= 0:
                errors.append(f"{prefix}.group_id: must be null or positive integer")
            else:
                max_id = max(max_id, gid)

        kind = el.get("kind")
        if not isinstance(kind, dict):
            errors.append(f"{prefix}.kind: must be an object")
        else:
            ktype = kind.get("type")
            if ktype not in VALID_TYPES:
                errors.append(f"{prefix}.kind.type: unknown type {ktype!r}")
            else:
                stats["by_type"][ktype] = stats["by_type"].get(ktype, 0) + 1
                if ktype in ("rect", "diamond", "ellipse"):
                    check_rect(kind.get("rect"), f"{prefix}.kind.rect", errors)
                elif ktype == "frame":
                    if check_rect(kind.get("rect"), f"{prefix}.kind.rect", errors):
                        title = kind.get("title", "")
                        if not isinstance(title, str):
                            errors.append(f"{prefix}.kind.title: must be a string")
                        elif isinstance(eid, int):
                            slides.append((eid, title, kind["rect"]))
                elif ktype == "freehand":
                    pts = kind.get("points")
                    if not isinstance(pts, list) or not pts:
                        errors.append(f"{prefix}.kind.points: must be non-empty list")
                    else:
                        for j, p in enumerate(pts):
                            check_vec2(p, f"{prefix}.kind.points[{j}]", errors)
                elif ktype == "arrow":
                    check_vec2(kind.get("start"), f"{prefix}.kind.start", errors)
                    check_vec2(kind.get("end"), f"{prefix}.kind.end", errors)
                    for bfield in ("arrow_start", "arrowhead"):
                        if bfield in kind and not isinstance(kind[bfield], bool):
                            errors.append(f"{prefix}.kind.{bfield}: must be boolean")
                elif ktype == "text":
                    check_vec2(kind.get("position"), f"{prefix}.kind.position", errors)
                    if not isinstance(kind.get("content"), str):
                        errors.append(f"{prefix}.kind.content: must be a string")
                    fs = kind.get("font_size", 20.0)
                    if not is_num(fs) or fs < 6.0 or fs > 200.0:
                        errors.append(f"{prefix}.kind.font_size: must be in [6, 200]")

        style = el.get("style")
        if not isinstance(style, dict):
            errors.append(f"{prefix}.style: must be an object")
        else:
            sc = style.get("stroke_color")
            if not isinstance(sc, str) or not HEX_RE.match(sc):
                errors.append(f"{prefix}.style.stroke_color: expected #rrggbb hex (got {sc!r})")
            sw = style.get("stroke_width")
            if not is_num(sw) or sw <= 0.0:
                errors.append(f"{prefix}.style.stroke_width: must be positive number")
            if not isinstance(style.get("filled"), bool):
                errors.append(f"{prefix}.style.filled: must be boolean")
            if "fill_style" in style and style["fill_style"] not in VALID_FILL_STYLES:
                errors.append(f"{prefix}.style.fill_style: invalid {style['fill_style']!r}")
            if "stroke_style" in style and style["stroke_style"] not in VALID_STROKE_STYLES:
                errors.append(f"{prefix}.style.stroke_style: invalid {style['stroke_style']!r}")
            if "font_family" in style and style["font_family"] not in VALID_FONTS:
                errors.append(f"{prefix}.style.font_family: invalid {style['font_family']!r}")
            op = style.get("opacity", 1.0)
            if not is_num(op) or op < 0.1 or op > 1.0:
                errors.append(f"{prefix}.style.opacity: must be in [0.1, 1.0]")

    next_id = data.get("next_id")
    if next_id is not None:
        if not isinstance(next_id, int) or isinstance(next_id, bool) or next_id <= max_id:
            warnings.append(f"next_id ({next_id!r}) should be > max id ({max_id})")

    slides.sort(key=lambda s: s[0])
    stats["elements"] = len(elements)
    stats["slides"] = [(sid, title) for sid, title, _ in slides]
    return errors, warnings, stats


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: validate_scene.py <path/to/diagram.gcanvas>", file=sys.stderr)
        return 2
    path = Path(sys.argv[1])
    if not path.is_file():
        print(f"ERROR: file not found: {path}", file=sys.stderr)
        return 2

    errors, warnings, stats = validate_scene(path)
    for w in warnings:
        print(f"WARN: {w}")
    if errors:
        for e in errors:
            print(f"ERROR: {e}")
        return 1

    print(f"OK: {path.name} ({stats['elements']} elements: {stats['by_type']})")
    if stats["slides"]:
        print(f"Slides ({len(stats['slides'])}):")
        for i, (sid, title) in enumerate(stats["slides"], 1):
            print(f"  {i}. [id={sid}] {title or '(untitled)'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
