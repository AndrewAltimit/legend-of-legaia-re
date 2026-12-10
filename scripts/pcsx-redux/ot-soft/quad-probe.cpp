// quad-probe: which texel PCSX-Redux's software GPU samples at each pixel of
// one textured quad.
//
//   quad-probe SEMI x0 y0 u0 v0  x1 y1 u1 v1  x2 y2 u2 v2  x3 y3 u3 v3
//
// Corners in packet order, as a POLY_GT4 carries them. The quad is drawn with
// `drawPoly4TGEx4` (the 4-bit CLUT path, the split into two halves the capture
// uses) on a synthetic page whose texels encode their own coordinates, four
// times over: the low and high nibble of `u`, then of `v`. SEMI 1 draws it
// semi-transparent (mode 1). Prints `x y u v` per pixel the quad fills. Built
// beside ot-soft by build.sh; the page and CLUT are synthetic, no disc bytes.
//
// FLAT=1 draws it as a POLY_FT4 instead: `drawPoly4TEx4`, the walk of the
// quad's outline (`setupSectionsFlatTextured4`) and not two triangles, under
// the neutral colour 128. A flat quad's texels can differ from a Gouraud one's
// with the same corners wherever its corners do not lie on one UV plane.
#include <cstdio>
#include <cstdlib>
#include <vector>

#include "gpu/soft/soft.h"

using namespace PCSX;
using namespace PCSX::GPU;
struct R : SoftGPU::SoftRenderer {};

int main(int argc, char **argv) {
    if (argc < 18) {
        fprintf(stderr, "usage: quad-probe SEMI x0 y0 u0 v0 x1 y1 u1 v1 x2 y2 u2 v2 x3 y3 u3 v3\n");
        return 1;
    }
    int semi = atoi(argv[1]);
    int x[4], y[4], u[4], v[4];
    for (int k = 0; k < 4; k++) {
        x[k] = atoi(argv[2 + 4 * k]);
        y[k] = atoi(argv[3 + 4 * k]);
        u[k] = atoi(argv[4 + 4 * k]);
        v[k] = atoi(argv[5 + 4 * k]);
    }
    static int res[4][512 * 256];
    for (int pass = 0; pass < 4; pass++) {
        std::vector<uint16_t> vram(1024 * 512, 0);
        // The page at (512, 256), 4-bit: a texel's index is one nibble of its own u or v.
        for (int t = 0; t < 256; t++)
            for (int s = 0; s < 256; s++) {
                int val = pass == 0 ? (s & 15) : pass == 1 ? (s >> 4) : pass == 2 ? (t & 15) : (t >> 4);
                vram[(256 + t) * 1024 + 512 + s / 4] |= val << ((s & 3) * 4);
            }
        // The CLUT at (0, 500): index i is red i + 1, opaque.
        for (int i = 0; i < 16; i++) vram[500 * 1024 + i] = 0x8000 | (i + 1);
        R r;
        r.m_vram = (uint8_t *)vram.data();
        r.m_vram16 = vram.data();
        r.resetRenderer();
        r.m_useDither = 0;
        r.m_statusRet = 0;
        r.m_softDisplay.DrawOffset = {0, 0};
        r.m_textureWindow = {0, 256, 0, 256};
        DrawingAreaStart a(0xE3000000);
        r.drawingAreaStart(&a);
        DrawingAreaEnd b(0xE4000000 | (255 << 10) | 511);
        r.drawingAreaEnd(&b);
        DrawingOffset o(0xE5000000);
        r.drawingOffset(&o);
        TPage tp(8 | (1 << 4) | (1 << 5));
        r.texturePage(&tp);
        r.m_drawSemiTrans = semi;
        r.m_x0 = x[0]; r.m_y0 = y[0]; r.m_x1 = x[1]; r.m_y1 = y[1];
        r.m_x2 = x[2]; r.m_y2 = y[2]; r.m_x3 = x[3]; r.m_y3 = y[3];
        if (r.checkCoord4()) {
            printf("rejected\n");
            return 0;
        }
        r.applyOffset4();
        // gpu.cc's argument order for a quad: corners 0 1 3 2.
        r.m_m1 = r.m_m2 = r.m_m3 = 128;
        if (getenv("FLAT"))
            r.drawPoly4TEx4(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1],
                            u[3], v[3], u[2], v[2], 0, 500);
        else r.drawPoly4TGEx4(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1],
                         u[3], v[3], u[2], v[2], 0, 500, 0x808080, 0x808080, 0x808080, 0x808080);
        for (int yy = 0; yy < 256; yy++)
            for (int xx = 0; xx < 512; xx++) {
                uint16_t w = vram[yy * 1024 + xx];
                res[pass][yy * 512 + xx] = (w & 31) ? (w & 31) - 1 : -1;
            }
    }
    for (int yy = 0; yy < 256; yy++)
        for (int xx = 0; xx < 512; xx++) {
            int i = yy * 512 + xx;
            if (res[0][i] >= 0) printf("%d %d %d %d\n", xx, yy, res[0][i] | (res[1][i] << 4), res[2][i] | (res[3][i] << 4));
        }
}
