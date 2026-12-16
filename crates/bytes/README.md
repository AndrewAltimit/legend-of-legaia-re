# psx-bytes

Checked little-endian byte readers shared across the Legaia parser crates.

Every format parser in the workspace reads unaligned little-endian scalars out
of raw disc buffers. This crate holds the bounds-checked form of that read
(`buf.get(at..at + N)?.try_into().unwrap()`) in one place, so that each parser
does not need its own `read_u32_le` / `read_u16_le` helper.

## Scope

Free functions returning `Option<T>`: `None` when the requested window falls
outside the buffer, as with `.get(range)?`. They are safe on untrusted disc
bytes and do not panic on a short or malformed buffer.

| Function | Reads |
|---|---|
| `u8_at`  | one byte |
| `u16_le` / `i16_le` | little-endian 16-bit |
| `u24_le` | little-endian unsigned 24-bit, widened to `u32` |
| `u32_le` / `i32_le` | little-endian 32-bit |

C-string / VA-resolved readers stay crate-local: their semantics vary per
format (max-length handling, `ExeMap` VA translation), so they are intentionally
out of scope here.

## Pipeline

Leaf crate with no dependencies of its own. Depended on by the format crates
above the leaf codecs (`legaia-container-formats`, `legaia-scene-formats`,
`legaia-actor-formats`, `legaia-game-tables`, `legaia-overlay-images`,
`legaia-disc-audit`) and by the engine and patcher crates that read raw disc
buffers (`legaia-engine-battle`, `legaia-engine-mode`, `legaia-parity`,
`legaia-party-swap`, `legaia-patcher`) and the `asset` tool, wherever a
raw little-endian read is needed. Other
parser crates still carry their own private helpers; each is a candidate to
fold in here.
