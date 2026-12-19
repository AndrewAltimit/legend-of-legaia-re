// ot-soft - draw one of a state's ordering-table records with PCSX-Redux's own
// software GPU (`src/gpu/soft/soft.cc`, compiled from a local checkout by
// build.sh; nothing of it is copied here).
//
//   ot-soft RAM.bin VRAM.bin RECORD OUT [keep]
//
// RAM.bin is main RAM (0x80000000..0x80200000), VRAM.bin the raw 1 MiB VRAM
// (`pcsxr-state extract` / `pcsxr-state vram`). The record's DR_ENV sets the
// draw area, offset and texpage; its table is walked far bucket first and
// every packet is handed to the emulator's routines as its GP0 decoder hands
// them (`polyExec`, `rectExec`, `lineExec` in `src/gpu/soft/gpu.cc`). The draw
// area is cleared to black first unless `keep` is given.
//
// Writes OUT.fb (the 320 x 224 draw area, 640 wide on a hi-res one, BGR555 LE), OUT.own / OUT.prev
// (int32 per pixel: the packet that last changed it and the one before, -1
// for none), OUT.cnt (how many packets changed it) and OUT.pk (one line per
// packet: index, bucket, command, corners `x,y,u,v,colour`, CLUT, page).
//
// SOFT_DITHER=0|1|2 is the emulator's Dither setting (default 1, the capture
// configuration's); SOFT_REVERSE=1 draws each bucket's packets in the opposite
// order; SOFT_STOP=N draws only the packets before index N. SOFT_TOUCH=FILE
// lists every pixel each packet changes: packet, x, y, the halfword before and
// after.
//
// The output is a picture of retail's frame: keep it out of the repository.
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>
#include <string>
#include <algorithm>
#include "gpu/soft/soft.h"
using namespace PCSX;
using namespace PCSX::GPU;

struct R : SoftGPU::SoftRenderer {};

static std::vector<uint8_t> ram;
static uint32_t u32(uint32_t a) { uint32_t v; memcpy(&v, &ram[(a - 0x80000000u) & 0x1FFFFF], 4); return v; }
static int s11(uint32_t v) { return signExtend<int, 11>(int(v & 0x7ff)); }

int main(int argc, char **argv) {
    if (argc < 5) {
        fprintf(stderr, "usage: ot-soft RAM.bin VRAM.bin RECORD OUT [keep]\n");
        return 1;
    }
    ram.resize(0x200000);
    std::vector<uint16_t> vram(1024 * 512);
    FILE *f = fopen(argv[1], "rb");
    if (!f || fread(ram.data(), 1, 0x200000, f) != 0x200000) { fprintf(stderr, "short RAM image\n"); return 1; }
    fclose(f);
    f = fopen(argv[2], "rb");
    if (!f || fread(vram.data(), 2, 1024 * 512, f) != 1024 * 512) { fprintf(stderr, "short VRAM image\n"); return 1; }
    fclose(f);
    int record = atoi(argv[3]);
    std::string out = argv[4];
    R r;
    r.m_vram = (uint8_t *)vram.data();
    r.m_vram16 = vram.data();
    r.resetRenderer();
    r.m_useDither = getenv("SOFT_DITHER") ? atoi(getenv("SOFT_DITHER")) : 1;
    r.m_statusRet = 0;
    r.m_softDisplay.DrawOffset = {0, 0};
    r.m_textureWindow = {0, 256, 0, 256};
    const uint32_t DB = 0x8007BF30, STRIDE = 0x74;
    uint32_t base = DB + record * STRIDE;
    FILE *pk = fopen((out + ".pk").c_str(), "w");
    // DR_ENV at +0x1C
    for (int k = 1; k < 16; k++) {
        uint32_t w = u32(base + 0x1C + 4 * k);
        uint32_t c = w >> 24;
        if (c == 0xE1) { TPage t(w & 0xFFFFFF); r.texturePage(&t); }
        else if (c == 0xE2) { TWindow t(w & 0xFFFFFF); r.twindow(&t); }
        else if (c == 0xE3) { DrawingAreaStart t(w); r.drawingAreaStart(&t); }
        else if (c == 0xE4) { DrawingAreaEnd t(w); r.drawingAreaEnd(&t); }
        else if (c == 0xE5) { DrawingOffset t(w); r.drawingOffset(&t); }
        else if (c == 0xE6) { MaskBit t(w); r.maskBit(&t); }
        fprintf(pk, "drenv %08x\n", w);
    }
    int ax = r.m_drawX, ay = r.m_drawY;
    // The draw area's width: 320, or 640 for a hi-res display (the slot machine).
    int W = (r.m_drawW - r.m_drawX + 1) >= 640 ? 640 : 320, H = 224;
    if (argc < 6) {
        for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) vram[(ay + y) * 1024 + ax + x] = 0;
    }
    fprintf(pk, "area %d %d %d %d off %d %d\n", r.m_drawX, r.m_drawY, r.m_drawW, r.m_drawH, r.m_softDisplay.DrawOffset.x, r.m_softDisplay.DrawOffset.y);
    std::vector<int32_t> own(W * H, -1), cnt(W * H, 0), prev(W * H, -1);
    std::vector<uint16_t> snap(W * H);
    auto take = [&]() { for (int y = 0; y < H; y++) memcpy(&snap[y * W], &vram[(ay + y) * 1024 + ax], W * 2); };
    FILE *touch = getenv("SOFT_TOUCH") ? fopen(getenv("SOFT_TOUCH"), "w") : nullptr;
    auto mark = [&](int idx) { for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) if (vram[(ay + y) * 1024 + ax + x] != snap[y * W + x]) { prev[y * W + x] = own[y * W + x]; own[y * W + x] = idx; cnt[y * W + x]++; if (touch) fprintf(touch, "%d %d %d %04x %04x\n", idx, x, y, snap[y * W + x], vram[(ay + y) * 1024 + ax + x]); } };
    uint32_t a1 = u32(base + 0x70), a2 = u32(DB + (1 - record) * STRIDE + 0x70);
    int buckets = (abs(int(a1 - a2)) >= 0x4000) ? 4096 : 2048;
    uint32_t ot = a1;
    uint32_t a = ot + (buckets - 1) * 4;
    int bucket = buckets - 1;
    int idx = 0;
    bool reverse = getenv("SOFT_REVERSE") != nullptr;
    std::vector<std::pair<uint32_t, int>> nodes;
    for (int it = 0; it < 400000; it++) {
        if (a >= ot && a < ot + buckets * 4) bucket = (a - ot) / 4;
        nodes.push_back({a, bucket});
        uint32_t tag = u32(a);
        if ((tag & 0xFFFFFF) == 0xFFFFFF) break;
        a = (tag & 0xFFFFFF) | 0x80000000u;
    }
    if (reverse) {
        // within each bucket, the packets in the opposite order
        size_t i = 0;
        while (i < nodes.size()) {
            size_t j = i + 1;
            while (j < nodes.size() && nodes[j].second == nodes[i].second) j++;
            std::reverse(nodes.begin() + i + 1, nodes.begin() + j);
            i = j;
        }
    }
    for (auto &nd : nodes) {
        a = nd.first; bucket = nd.second;
        uint32_t tag = u32(a);
        uint32_t p = a + 4, end = a + 4 + (tag >> 24) * 4;
        while (p < end) {
            uint32_t c = u32(p);
            uint32_t cmd = c >> 24;
            if (getenv("SOFT_STOP") && idx >= atoi(getenv("SOFT_STOP"))) { p = end; continue; }
            if (cmd >= 0x20 && cmd < 0x40) {
                bool gour = cmd & 0x10, quad = cmd & 8, tex = cmd & 4, semi = cmd & 2, raw = cmd & 1;
                int n = quad ? 4 : 3;
                int x[4], y[4], u[4] = {0}, v[4] = {0};
                uint32_t col[4];
                uint32_t clut = 0, tpw = 0;
                uint32_t q = p + 4;
                col[0] = c & 0xFFFFFF;
                for (int k = 0; k < n; k++) {
                    if (gour && k > 0) { col[k] = u32(q) & 0xFFFFFF; q += 4; } else if (k > 0) col[k] = col[0];
                    uint32_t w = u32(q); q += 4;
                    x[k] = s11(w & 0xFFFF); y[k] = s11(w >> 16);
                    if (tex) {
                        uint32_t t = u32(q); q += 4;
                        u[k] = t & 0xFF; v[k] = (t >> 8) & 0xFF;
                        if (k == 0) clut = t >> 16;
                        if (k == 1) tpw = (t >> 16) & 0x9FF;
                    }
                }
                if (tex && raw) for (int k = 0; k < n; k++) col[k] = 0x808080;
                fprintf(pk, "%d b%d c%02x n%d", idx, bucket, cmd, n);
                for (int k = 0; k < n; k++) fprintf(pk, " %d,%d,%d,%d,%06x", x[k], y[k], u[k], v[k], col[k]);
                fprintf(pk, " clut%04x tp%03x\n", clut, tpw);
                take();
                r.m_x0 = x[0]; r.m_y0 = y[0]; r.m_x1 = x[1]; r.m_y1 = y[1]; r.m_x2 = x[2]; r.m_y2 = y[2];
                bool skip;
                if (quad) { r.m_x3 = x[3]; r.m_y3 = y[3]; skip = r.checkCoord4(); if (!skip) r.applyOffset4(); }
                else { skip = r.checkCoord3(); if (!skip) r.applyOffset3(); }
                if (!skip) {
                    r.m_drawSemiTrans = semi;
                    if (tex && !raw) { r.m_m1 = col[0] & 0xff; r.m_m2 = (col[0] >> 8) & 0xff; r.m_m3 = (col[0] >> 16) & 0xff; }
                    else if (tex) { r.m_m1 = r.m_m2 = r.m_m3 = 128; }
                    else { r.m_m1 = col[0] & 0xff; r.m_m2 = (col[0] >> 8) & 0xff; r.m_m3 = (col[0] >> 16) & 0xff; }
                    int cx = (clut & 0x3f) * 16, cy = (clut >> 6) & 0x1ff;
                    if (tex) {
                        TPage tp(tpw);
                        if (r.m_ditherMode) { tp.dither = true; tp.raw |= 0x200; }
                        r.texturePage(&tp);
                    }
                    if (!gour) {
                        if (tex) {
                            if (quad) {
                                switch (r.m_globalTextTP) {
                                    case TexDepth::Tex4Bits: r.drawPoly4TEx4(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[3], v[3], u[2], v[2], cx, cy); break;
                                    case TexDepth::Tex8Bits: r.drawPoly4TEx8(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[3], v[3], u[2], v[2], cx, cy); break;
                                    case TexDepth::Tex16Bits: r.drawPoly4TD(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[3], v[3], u[2], v[2]); break;
                                }
                            } else {
                                switch (r.m_globalTextTP) {
                                    case TexDepth::Tex4Bits: r.drawPoly3TEx4(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[2], v[2], cx, cy); break;
                                    case TexDepth::Tex8Bits: r.drawPoly3TEx8(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[2], v[2], cx, cy); break;
                                    case TexDepth::Tex16Bits: r.drawPoly3TD(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[2], v[2]); break;
                                }
                            }
                        } else {
                            if (quad) r.drawPolyFlat4(col[0]); else r.drawPolyFlat3(col[0]);
                        }
                    } else {
                        if (tex) {
                            if (quad) {
                                switch (r.m_globalTextTP) {
                                    case TexDepth::Tex4Bits: r.drawPoly4TGEx4(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[3], v[3], u[2], v[2], cx, cy, col[0], col[1], col[2], col[3]); break;
                                    case TexDepth::Tex8Bits: r.drawPoly4TGEx8(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[3], v[3], u[2], v[2], cx, cy, col[0], col[1], col[2], col[3]); break;
                                    case TexDepth::Tex16Bits: r.drawPoly4TGD(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x3, r.m_y3, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[3], v[3], u[2], v[2], col[0], col[1], col[2], col[3]); break;
                                }
                            } else {
                                switch (r.m_globalTextTP) {
                                    case TexDepth::Tex4Bits: r.drawPoly3TGEx4(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[2], v[2], cx, cy, col[0], col[1], col[2]); break;
                                    case TexDepth::Tex8Bits: r.drawPoly3TGEx8(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[2], v[2], cx, cy, col[0], col[1], col[2]); break;
                                    case TexDepth::Tex16Bits: r.drawPoly3TGD(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, u[0], v[0], u[1], v[1], u[2], v[2], col[0], col[1], col[2]); break;
                                }
                            }
                        } else {
                            if (quad) r.drawPolyShade4(col[0], col[1], col[2], col[3]); else r.drawPolyShade3(col[0], col[1], col[2]);
                        }
                    }
                }
                mark(idx++);
                p = q;
            } else if (cmd >= 0x60 && cmd < 0x80) {
                bool tex = cmd & 4, semi = cmd & 2, raw = cmd & 1;
                int size = (cmd >> 3) & 3;
                uint32_t w0 = u32(p + 4);
                int x = s11(w0 & 0xFFFF), y = s11(w0 >> 16);
                uint32_t q = p + 8, clut = 0;
                int uu = 0, vv = 0, w, h;
                if (tex) { uint32_t t = u32(q); q += 4; uu = t & 0xff; vv = (t >> 8) & 0xff; clut = t >> 16; }
                if (size == 0) { uint32_t t = u32(q); q += 4; w = t & 0xffff; h = t >> 16; }
                else w = h = (size == 1 ? 1 : size == 2 ? 8 : 16);
                fprintf(pk, "%d b%d c%02x rect %d,%d %dx%d uv %d,%d clut%04x col%06x\n", idx, bucket, cmd, x, y, w, h, uu, vv, clut, c & 0xffffff);
                take();
                r.m_drawSemiTrans = semi;
                if (tex && !raw) { r.m_m1 = c & 0xff; r.m_m2 = (c >> 8) & 0xff; r.m_m3 = (c >> 16) & 0xff; }
                else { r.m_m1 = r.m_m2 = r.m_m3 = 128; }
                r.m_x0 = x; r.m_y0 = y;
                r.m_x1 = r.m_x2 = r.m_x0 + w + r.m_softDisplay.DrawOffset.x;
                r.m_x0 = r.m_x3 = r.m_x0 + r.m_softDisplay.DrawOffset.x;
                r.m_y2 = r.m_y3 = r.m_y0 + h + r.m_softDisplay.DrawOffset.y;
                r.m_y0 = r.m_y1 = r.m_y0 + r.m_softDisplay.DrawOffset.y;
                if (tex) {
                    int16_t tx0 = uu, tx3 = uu, tx1 = uu + w, tx2 = uu + w, ty0 = vv, ty1 = vv, ty2 = vv + h, ty3 = vv + h;
                    int cx = (clut & 0x3f) * 16, cy = (clut >> 6) & 0x1ff;
                    switch (r.m_globalTextTP) {
                        case TexDepth::Tex4Bits: r.drawPoly4TEx4_S(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, r.m_x3, r.m_y3, tx0, ty0, tx1, ty1, tx2, ty2, tx3, ty3, cx, cy); break;
                        case TexDepth::Tex8Bits: r.drawPoly4TEx8_S(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, r.m_x3, r.m_y3, tx0, ty0, tx1, ty1, tx2, ty2, tx3, ty3, cx, cy); break;
                        case TexDepth::Tex16Bits: r.drawPoly4TD_S(r.m_x0, r.m_y0, r.m_x1, r.m_y1, r.m_x2, r.m_y2, r.m_x3, r.m_y3, tx0, ty0, tx1, ty1, tx2, ty2, tx3, ty3); break;
                    }
                } else {
                    uint32_t cc = c & 0xffffff;
                    uint16_t c16 = ((cc >> 3) & 0x1f) | (((cc >> 11) & 0x1f) << 5) | (((cc >> 19) & 0x1f) << 10);
                    r.fillSoftwareAreaTrans(r.m_x0, r.m_y0, r.m_x2, r.m_y2, c16);
                }
                mark(idx++);
                p = q;
            } else if (cmd >= 0x40 && cmd < 0x60) {
                // lines
                bool gour = cmd & 0x10, poly = cmd & 8, semi = cmd & 2;
                std::vector<int> lx, ly; std::vector<uint32_t> lc;
                uint32_t q = p + 4; lc.push_back(c & 0xffffff);
                uint32_t w = u32(q); q += 4; lx.push_back(s11(w & 0xffff)); ly.push_back(s11(w >> 16));
                while (q < end) {
                    uint32_t val = u32(q);
                    if (poly && (val & 0xF000F000) == 0x50005000) { q += 4; break; }
                    if (gour) { lc.push_back(val & 0xffffff); q += 4; val = u32(q); } else lc.push_back(lc[0]);
                    q += 4; lx.push_back(s11(val & 0xffff)); ly.push_back(s11(val >> 16));
                    if (!poly) break;
                }
                fprintf(pk, "%d b%d c%02x line n%zu", idx, bucket, cmd, lx.size());
                for (size_t i = 0; i < lx.size(); i++) fprintf(pk, " %d,%d,%06x", lx[i], ly[i], lc[i]);
                fprintf(pk, "\n");
                take();
                r.m_drawSemiTrans = semi;
                for (size_t i = 1; i < lx.size(); i++) {
                    r.m_x0 = lx[i - 1]; r.m_y0 = ly[i - 1]; r.m_x1 = lx[i]; r.m_y1 = ly[i];
                    r.applyOffset2();
                    if (gour) r.drawSoftwareLineShade(lc[i - 1], lc[i]); else r.drawSoftwareLineFlat(lc[i - 1]);
                }
                mark(idx++);
                p = q;
            } else if (cmd == 0xE1) { TPage t(c & 0xFFFFFF); r.texturePage(&t); p += 4; }
            else if (cmd == 0xE2) { TWindow t(c & 0xFFFFFF); r.twindow(&t); p += 4; }
            else if (cmd == 0xE3) { DrawingAreaStart t(c); r.drawingAreaStart(&t); p += 4; }
            else if (cmd == 0xE4) { DrawingAreaEnd t(c); r.drawingAreaEnd(&t); p += 4; }
            else if (cmd == 0xE5) { DrawingOffset t(c); r.drawingOffset(&t); p += 4; }
            else if (cmd == 0xE6) { MaskBit t(c); r.maskBit(&t); p += 4; }
            else if (cmd == 0x02) {
                uint32_t xy = u32(p + 4), wh = u32(p + 8);
                fprintf(pk, "%d b%d fill %08x %08x %08x\n", idx, bucket, c, xy, wh);
                take();
                int sX = xy & 0x3ff, sY = (xy >> 16) & 0x1ff, sW = wh & 0x3ff, sH = (wh >> 16) & 0x1ff;
                sW = (sW + 15) & ~15; if (sH >= 1023) sH = 1024; if (sW >= 1023) sW = 1024;
                uint32_t cc = c & 0xffffff;
                uint16_t c16 = ((cc >> 3) & 0x1f) | (((cc >> 11) & 0x1f) << 5) | (((cc >> 19) & 0x1f) << 10);
                r.fillSoftwareArea(sX, sY, sX + sW, sY + sH, c16);
                mark(idx++);
                p += 12;
            } else p += 4;
        }
    }
    fclose(pk);
    std::vector<uint16_t> fb(W * H);
    for (int y = 0; y < H; y++) memcpy(&fb[y * W], &vram[(ay + y) * 1024 + ax], W * 2);
    f = fopen((out + ".fb").c_str(), "wb"); fwrite(fb.data(), 2, W * H, f); fclose(f);
    f = fopen((out + ".own").c_str(), "wb"); fwrite(own.data(), 4, W * H, f); fclose(f);
    f = fopen((out + ".cnt").c_str(), "wb"); fwrite(cnt.data(), 4, W * H, f); fclose(f);
    f = fopen((out + ".prev").c_str(), "wb"); fwrite(prev.data(), 4, W * H, f); fclose(f);
    printf("record %d area %d,%d packets %d\n", record, ax, ay, idx);
    return 0;
}
