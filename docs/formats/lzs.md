# Legaia LZS compression

LZS is the compression wrapped around most of the disc's bulk assets: meshes, textures, scene MANs, the monster archive. It is a standard LZSS scheme. The decoder keeps the last 4096 output bytes in a ring buffer, and the stream is a mix of literal bytes and short "copy N bytes from the ring" references, with one flag bit per token saying which is which. The stream has no length and no end marker, so the caller always supplies the decompressed size.

Reverse-engineered byte-for-byte from `FUN_8001A55C`. Implementation: [`crates/lzs/src/lib.rs`](../../crates/lzs/src/lib.rs).

A decode that finishes without error does not show that the input was LZS data ([validating decoded output](#validating-decoded-output)). The ring buffer is zero-initialised, so most random inputs decode to plausible output. Check the decoded bytes for a magic number.

## At a glance

| Property | Value | Confidence |
|---|---|---|
| Ring buffer | 4096 bytes, initialised to zero | Confirmed |
| Initial write position | `0xFEE` (4078) | Confirmed |
| Flag byte | 8 flags, consumed LSB-first; `1` = literal, `0` = back-reference | Confirmed |
| Literal token | 1 byte, copied to the output and the ring | Confirmed |
| Back-reference token | 2 bytes: 12-bit **absolute ring position** + 4-bit `length - 3` | Confirmed |
| Match length | 3..=18 bytes | Confirmed |
| Output length | Supplied by the caller; not in the stream | Confirmed |

The two bytes of a back-reference:

```
        b0                    b1
+-----------------+   +---------+---------+
| position  [7:0] |   | pos     | length  |
|                 |   | [11:8]  |  - 3    |
+-----------------+   +---------+---------+
                        bits 7..4  bits 3..0

position = b0 | ((b1 & 0xF0) << 4)        length = (b1 & 0x0F) + 3
```

The position is an index into the ring, not a distance back from the write cursor.

For example, the invented text `tap tap tap tape` packs into the 8 bytes `2F 74 61 70 20 EE F8 65` (the output of `psx_lzs::compress`):

| Bytes | Flag bits (low first) | Meaning |
|---|---|---|
| `2F` | - | Flag byte, `1 1 1 1 0 1`: four literals, one back-reference, one literal |
| `74 61 70 20` | `1 1 1 1` | `tap` and a space, written at ring positions `0xFEE..0xFF1` |
| `EE F8` | `0` | Copy `8 + 3 = 11` bytes from position `0xFEE`. The copy starts writing at `0xFF2`, so after four bytes it reads its own output |
| `65` | `1` | The final `e`, at `0xFFD` |

## Decode loop

```mermaid
flowchart TD
    A["output full?"] -->|yes| Z["done"]
    A -->|no| B{"flag bits left?"}
    B -->|no| C["read flag byte<br/>control = byte OR 0xFF00"]
    B -->|yes| D{"control bit 0"}
    C --> D
    D -->|"1: literal"| E["read 1 byte"]
    D -->|"0: back-ref"| F["read b0, b1<br/>position, length"]
    E --> G["emit byte<br/>ring[write] = byte<br/>write = (write + 1) AND 0xFFF"]
    F --> H["for n in 0..length:<br/>byte = ring[(position + n) AND 0xFFF]"]
    H --> G
    G --> I["control >>= 1"]
    I --> A
```

```rust
let mut window = [0u8; 4096];
let mut window_pos = 0xFEE;
let mut control = 0u32;

while out.len() < expected_output_size {
    if (control & 0x100) == 0 {
        control = (input[src] as u32) | 0xFF00;
        src += 1;
    }
    if (control & 1) != 0 {
        // LITERAL: copy 1 byte
        let v = input[src]; src += 1;
        out.push(v);
        window[window_pos] = v;
        window_pos = (window_pos + 1) & 0xFFF;
    } else {
        // BACK-REF: 2 bytes encode (12-bit absolute window position, 4-bit length-3)
        let b0 = input[src] as u32;
        let b1 = input[src + 1] as u32;
        src += 2;
        let base = b0 | ((b1 & 0xF0) << 4);
        let len = (b1 & 0x0F) + 3;
        for n in 0..len {
            let v = window[(base + n as u32) as usize & 0xFFF];
            out.push(v);
            window[window_pos] = v;
            window_pos = (window_pos + 1) & 0xFFF;
        }
    }
    control >>= 1;
}
```

The `0xFF00` mask is how the control register knows when to refill. Each shift right moves one of the eight set high bits down. After eight shifts bit 8 is clear, and the test at the top of the loop reads the next flag byte.

A back-reference copies byte by byte and writes each byte to the ring as it goes, so a reference may overlap its own output (the run-length case). The copy stops early if it reaches the expected output size.

## The port's decoder

`decompress_tracked` produces what the loop above produces, without keeping the ring. The output is the ring: with `i` bytes out, the write cursor is `(0xFEE + i) & 0xFFF`, and ring cell `r` contains the latest output byte written at that cursor value, or zero if none has been written there. So a reference at position `p` reads one fixed distance `d` behind the cursor for its whole length:

```
d = ((0xFEE + i - p - 1) & 0xFFF) + 1        1..=4096
byte at output position k = k >= d ? output[k - d] : 0
```

A position equal to the cursor is the `d = 4096` case: the read comes before the write, so it sees the oldest cell. A read from before the start of the output is a zero, which is the ring's initial state, and a reference can begin before the start of the output and end after it.

The ring decoder is kept as test code ([`reference_decoder.rs`](../../crates/lzs/src/reference_decoder.rs)). The two are compared on bytes, `consumed` and error text over synthetic garbage and reference-heavy streams (`crates/lzs/src/tests.rs`), and, disc-gated, over every stream that the byte accounting finds on the disc with each one also truncated and stopped short ([`lzs_decoder_reference_real.rs`](../../crates/disc-audit/tests/lzs_decoder_reference_real.rs)).

## Container format

Some PROT entries contain several independently compressed sections behind a small header. The header is the [asset descriptor](asset-descriptor.md) layout: two `u32` header words, then 8-byte `(size, byte_offset)` pairs, where the size's low 24 bits are the section's decompressed length and its high byte is the asset type.

| Function | Behaviour |
|---|---|
| `parse_container` | Scans the pair table heuristically; stops at a zero size or offset, an offset past the file, or a non-ascending offset |
| `decompress_container` | Decodes every section it finds |
| `decompress_container_strict` | Also rejects a section whose input consumption runs past the next section's offset. Use this one for detection |
| `decompress_tracked` | Decodes one stream and returns the input bytes consumed, which the strict version compares |

## Encoding (re-packing)

The retail game ships only the *decoder*; there is no Sony encoder to reverse. `psx_lzs::compress` is an encoder for re-packing edited assets (the [randomizer / disc patcher](../tooling/randomizer.md) uses it):

- It is an LZSS matcher with one-step lazy matching (defer a match by a byte when the next position yields a strictly longer one). The retail decoder accepts its output byte-for-byte; it is **not** a bit-exact clone of Sony's packer.
- Its correctness criterion is `decompress(compress(x)) == x`, validated by a disc-gated round-trip over the real PROT corpus.
- The lazy step matters for in-place editing. A purely greedy parse overshoots a scene MAN's original footprint by a handful of bytes, and those footprints have no compressed slack; with the lazy step every scene MAN but one fits its exact original span.
- `compress_optimal` is a slower shortest-encoding parse (a dynamic program over the token graph). Its output is never longer than `compress`'s, and it closes the last couple of bytes on the few retail streams whose footprint has zero slack.

A linear-history match at distance `d` maps onto the ring-buffer back-reference position `(0xFEE + i - d) & 0xFFF`, where `i` is the output position. The encoder limits the distance to `4096 - 18`. This keeps every read inside a copy unambiguous, including the run-length case where the copy overlaps its own output (`d < len`), so a plain linear match decodes correctly.

It does real compression rather than emitting literals only, so re-packed streams fit the slack in fixed-size slots like the monster archive's `0x14000`-byte records.

<a id="decompresses-without-error-is-not-a-validity-signal"></a>

## Validating decoded output

The ring buffer initialises to zeros, so most random inputs decode without error to a zero-padded output of plausible length. Always magic-check the *decoded* output before treating an LZS decode as a hit. For containers, `decompress_container_strict` adds the consumed-bytes gate described above.

## Where LZS is consumed

The asset-type dispatcher (`FUN_8001F05C`) calls the LZS path when its `copy_only` flag is zero; see [asset-type dispatch](asset-type.md). The descriptor-pair containers above are read by `FUN_80020224` ([`asset-descriptor.md`](asset-descriptor.md)).

## See also

- [Asset-type dispatch](asset-type.md) - the handler that selects the LZS decode path.
- [Asset descriptor](asset-descriptor.md) - the container header's descriptor pairs.
- [PROT.DAT TOC](prot.md) - the container index whose entries are commonly LZS-compressed.
