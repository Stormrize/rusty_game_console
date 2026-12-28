#!/usr/bin/env python3
"""Check the ABI of a compiled game module before copying it to the SD card.

The firmware expects a module that exports `init`, `update`, `render` and
`memory`, and imports host functions from the `env` module only. This script
parses just enough of the WASM binary format to verify that, so a broken build
fails loudly instead of producing a game the console cannot load.
"""

from __future__ import annotations

import sys
from pathlib import Path

REQUIRED_EXPORTS = {"init", "update", "render", "memory"}
ALLOWED_IMPORT_MODULE = "env"


def read_leb128(data: bytes, pos: int) -> tuple[int, int]:
    result = 0
    shift = 0
    while True:
        byte = data[pos]
        pos += 1
        result |= (byte & 0x7F) << shift
        if not byte & 0x80:
            return result, pos
        shift += 7


def iter_sections(data: bytes):
    if data[:4] != b"\0asm":
        raise ValueError("not a WASM module")
    pos = 8  # magic + version
    while pos < len(data):
        section_id = data[pos]
        pos += 1
        size, pos = read_leb128(data, pos)
        yield section_id, data[pos : pos + size]
        pos += size


def read_name(data: bytes, pos: int) -> tuple[str, int]:
    length, pos = read_leb128(data, pos)
    return data[pos : pos + length].decode("utf-8"), pos + length


def parse_imports(payload: bytes) -> set[tuple[str, str]]:
    count, pos = read_leb128(payload, 0)
    imports: set[tuple[str, str]] = set()
    for _ in range(count):
        module, pos = read_name(payload, pos)
        field, pos = read_name(payload, pos)
        kind = payload[pos]
        pos += 1
        imports.add((module, field))

        if kind == 0:  # function
            _, pos = read_leb128(payload, pos)
        elif kind in (1, 2):  # table / memory
            flags, pos = read_leb128(payload, pos)
            _, pos = read_leb128(payload, pos)
            if flags & 1:
                _, pos = read_leb128(payload, pos)
        elif kind == 3:  # global
            pos += 2
        else:
            raise ValueError(f"unknown import kind {kind}")
    return imports


def parse_exports(payload: bytes) -> set[str]:
    count, pos = read_leb128(payload, 0)
    exports: set[str] = set()
    for _ in range(count):
        name, pos = read_name(payload, pos)
        pos += 1  # kind
        _, pos = read_leb128(payload, pos)  # index
        exports.add(name)
    return exports


def check(path: Path) -> bool:
    exports: set[str] = set()
    imports: set[tuple[str, str]] = set()
    for section_id, payload in iter_sections(path.read_bytes()):
        if section_id == 2:  # import
            imports |= parse_imports(payload)
        elif section_id == 7:  # export
            exports |= parse_exports(payload)

    missing = REQUIRED_EXPORTS - exports
    bad_modules = {module for module, _ in imports} - {ALLOWED_IMPORT_MODULE}

    if missing:
        print(f"  ✗ {path.name}: missing exports: {', '.join(sorted(missing))}")
        return False
    if bad_modules:
        print(
            f"  ✗ {path.name}: imports from unexpected module(s): "
            f"{', '.join(sorted(bad_modules))}"
        )
        return False

    host_calls = sorted({f"{module}.{field}" for module, field in imports})
    print(f"  ✓ {path.name}: ABI ok ({len(host_calls)} host imports)")
    return True


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: check_wasm.py <module.wasm> [...]", file=sys.stderr)
        return 2

    ok = True
    for argument in sys.argv[1:]:
        try:
            ok &= check(Path(argument))
        except (OSError, ValueError, IndexError) as error:
            print(f"  ✗ {argument}: {error}")
            ok = False
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
