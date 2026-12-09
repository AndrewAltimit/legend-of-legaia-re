// The few PCSX-Redux `core/gpu.h` types `src/gpu/soft/soft.cc` reads, with the
// field decoding of `src/core/gpu.cc` (`TPage`, `TWindow`, the drawing-area,
// offset and mask-bit commands), so the software GPU builds without the rest
// of the emulator. build.sh puts it where soft.h looks for `core/gpu.h`.
#pragma once
#include <stdint.h>
namespace PCSX {
namespace GPU {
template <typename T, unsigned bits>
static constexpr T signExtend(const T value) {
    struct { T value : bits; } t;
    return t.value = value;
}
enum class BlendFunction { HalfBackAndHalfFront, FullBackAndFullFront, FullBackSubFullFront, FullBackAndQuarterFront };
enum class TexDepth { Tex4Bits, Tex8Bits, Tex16Bits };
struct TPage {
    TPage() {}
    TPage(uint32_t value) {
        raw = value;
        tx = value & 0x0f;
        ty = (value >> 4) & 1;
        blendFunction = BlendFunction((value >> 5) & 3);
        auto depth = (value >> 7) & 3;
        texDepth = TexDepth(depth == 3 ? 2 : depth);
        dither = (value >> 9) & 1;
        drawToDisplay = (value >> 10) & 1;
        texDisable = (value >> 11) & 1;
        xflip = (value >> 12) & 1;
        yflip = (value >> 13) & 1;
    }
    uint32_t raw;
    unsigned tx, ty;
    BlendFunction blendFunction;
    TexDepth texDepth;
    bool dither, drawToDisplay, texDisable, xflip, yflip;
};
struct TWindow {
    TWindow() {}
    TWindow(uint32_t value) { x = value & 0x1f; y = (value >> 5) & 0x1f; w = (value >> 10) & 0x1f; h = (value >> 15) & 0x1f; raw = value; }
    unsigned x, y, w, h;
    uint32_t raw;
};
struct DrawingAreaStart { DrawingAreaStart(uint32_t v) { x = v & 0x3ff; y = (v >> 10) & 0x1ff; } unsigned x, y; };
struct DrawingAreaEnd { DrawingAreaEnd(uint32_t v) { x = v & 0x3ff; y = (v >> 10) & 0x1ff; } unsigned x, y; };
struct DrawingOffset { DrawingOffset(uint32_t v) { x = signExtend<int, 11>(v & 0x7ff); y = signExtend<int, 11>((v >> 11) & 0x7ff); } int x, y; };
struct MaskBit { MaskBit(uint32_t v) { set = v & 1; check = (v >> 1) & 1; } bool set, check; };
}  // namespace GPU
}  // namespace PCSX
