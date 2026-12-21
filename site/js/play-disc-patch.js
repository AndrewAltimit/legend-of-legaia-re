/* play-disc-patch.js - a PPF disc patch played over the player's disc, with
 * nothing written anywhere: the play page's twin of the launcher's dropped
 * `.ppf` (crates/engine-shell/src/launcher.rs `apply_disc_patch`).
 *
 * Classic script (no `import` / `export` - see docs/tooling/site-shell.md).
 * Defines `window.LegaiaDiscPatch` = { parse, apply, looksLikePatch }.
 *
 *   parse(bytes)          the PPF 3.0 patch as { description, blockCheck,
 *                         records: [{ offset, bytes }] }, or throws with a
 *                         player-facing reason. Reads what
 *                         `legaia_disc_patch::ppf::parse_ppf3` reads: the
 *                         optional 1024-byte validation block, per-record undo
 *                         data and a trailing FILE_ID.DIZ.
 *   apply(blob, patch)    a Blob of the patched image. Every raw sector a
 *                         record touches is read off `blob`, patched, and
 *                         stitched between untouched slices of `blob`, so the
 *                         image is never copied: the result stays disk-backed
 *                         and `LegaiaPlayDisc` reads it in parts as it reads
 *                         the disc itself. Throws when the patch writes past
 *                         the image or its validation block does not match.
 *   looksLikePatch(name, head)  a `.ppf` name or the PPF magic.
 *   write(original, patched, description)  a PPF 3.0 patch (Uint8Array) of
 *                         every byte that differs between two same-size images,
 *                         in the layout `legaia_disc_patch::ppf::write_ppf3`
 *                         writes: no validation block, no undo data, runs split
 *                         at 255 bytes. It carries only the changed bytes, so it
 *                         is the shareable form of a patched disc. The ROM
 *                         patcher page uses it for its .ppf download.
 */
(function () {
  'use strict';

  const RAW = 2352;
  const BLOCK_CHECK_OFFSET = 0x9320, BLOCK_CHECK_LEN = 1024;
  const DIZ = 'BEGIN_FILE_ID.DIZ';

  function ascii(b, start, end) {
    let s = '';
    for (let i = start; i < end; i++) s += String.fromCharCode(b[i]);
    return s;
  }

  function findDiz(b) {
    /* '@' then the tag; scanning from the end, where it sits. */
    for (let i = b.length - DIZ.length - 1; i >= 0x3C; i--) {
      if (b[i] === 0x40 && ascii(b, i + 1, i + 1 + DIZ.length) === DIZ) return i;
    }
    return b.length;
  }

  function parse(b) {
    if (!(b instanceof Uint8Array)) b = new Uint8Array(b);
    const magic = ascii(b, 0, 5);
    if (magic === 'PPF10' || magic === 'PPF20') {
      throw new Error(`this is an older PPF ${magic[3]} patch; only PPF 3.0 is supported`);
    }
    if (magic !== 'PPF30') throw new Error('this file is not a PPF disc patch');
    if (b.length < 0x3C) throw new Error('the patch is too short');
    if (b[5] !== 0x02) throw new Error('unsupported PPF encoding');
    const description = ascii(b, 6, 0x38).replace(/[\s\0]+$/, '');
    const undo = b[0x3A] !== 0;
    const end = findDiz(b);
    let pos = 0x3C;
    let blockCheck = null;
    if (b[0x39] !== 0) {
      if (pos + BLOCK_CHECK_LEN > end) throw new Error('the patch\'s validation block is truncated');
      blockCheck = b.subarray(pos, pos + BLOCK_CHECK_LEN);
      pos += BLOCK_CHECK_LEN;
    }
    const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
    const records = [];
    while (pos < end) {
      if (pos + 9 > end) throw new Error('the patch is truncated');
      const lo = dv.getUint32(pos, true), hi = dv.getUint32(pos + 4, true);
      const offset = hi * 4294967296 + lo;
      const len = b[pos + 8];
      pos += 9;
      if (pos + len * (undo ? 2 : 1) > end) throw new Error('the patch is truncated');
      records.push({ offset, bytes: b.subarray(pos, pos + len) });
      pos += len * (undo ? 2 : 1);
    }
    return { description, blockCheck, records };
  }

  function readBlob(blob, start, end) {
    return blob.slice(start, end).arrayBuffer().then((ab) => new Uint8Array(ab));
  }

  async function apply(blob, patch) {
    const size = blob.size;
    if (patch.blockCheck) {
      const head = await readBlob(blob, BLOCK_CHECK_OFFSET, BLOCK_CHECK_OFFSET + BLOCK_CHECK_LEN);
      const want = patch.blockCheck;
      let same = head.length === want.length;
      for (let i = 0; same && i < want.length; i++) same = head[i] === want[i];
      if (!same) throw new Error('the patch was made for a different disc image (its validation block does not match)');
    }
    /* The touched sectors, grouped into runs of neighbours. */
    const touched = new Set();
    for (const r of patch.records) {
      if (!r.bytes.length) continue;
      if (r.offset + r.bytes.length > size) {
        throw new Error('the patch writes past the end of this disc image: it was made for a different disc');
      }
      for (let s = Math.floor(r.offset / RAW); s <= Math.floor((r.offset + r.bytes.length - 1) / RAW); s++) touched.add(s);
    }
    const sectors = [...touched].sort((a, b) => a - b);
    const runs = [];
    for (const s of sectors) {
      const last = runs[runs.length - 1];
      if (last && last.end === s) last.end = s + 1;
      else runs.push({ start: s, end: s + 1, bytes: null });
    }
    for (const run of runs) {
      run.bytes = await readBlob(blob, run.start * RAW, Math.min(size, run.end * RAW));
    }
    /* Records in file order, so a later one wins where two overlap. */

    const runOf = (off) => {
      const s = Math.floor(off / RAW);
      let lo = 0, hi = runs.length - 1;
      while (lo <= hi) {
        const mid = (lo + hi) >> 1;
        if (runs[mid].end <= s) lo = mid + 1;
        else if (runs[mid].start > s) hi = mid - 1;
        else return runs[mid];
      }
      return null;
    };
    for (const r of patch.records) {
      for (let i = 0; i < r.bytes.length;) {
        const off = r.offset + i;
        const run = runOf(off);
        const at = off - run.start * RAW;
        const n = Math.min(r.bytes.length - i, run.bytes.length - at);
        run.bytes.set(r.bytes.subarray(i, i + n), at);
        i += n;
      }
    }
    const parts = [];
    let cursor = 0;
    for (const run of runs) {
      const start = run.start * RAW;
      if (start > cursor) parts.push(blob.slice(cursor, start));
      parts.push(run.bytes);
      cursor = start + run.bytes.length;
    }
    if (cursor < size) parts.push(blob.slice(cursor, size));
    return new Blob(parts);
  }

  function looksLikePatch(name, head) {
    if (/\.ppf$/i.test(name || '')) return true;
    return !!(head && head.length >= 3 && head[0] === 0x50 && head[1] === 0x50 && head[2] === 0x46);
  }

  function write(original, patched, description) {
    if (original.length !== patched.length) throw new Error('the two images differ in size');
    const chunks = [];
    const head = new Uint8Array(0x3C);
    head.set([0x50, 0x50, 0x46, 0x33, 0x30, 0x02]);   /* "PPF30", encoding 2 */
    head.fill(0x20, 6, 0x38);
    const desc = String(description || '').slice(0, 50);
    for (let i = 0; i < desc.length; i++) head[6 + i] = desc.charCodeAt(i) & 0x7F;
    chunks.push(head);
    const n = original.length;
    for (let i = 0; i < n;) {
      if (original[i] === patched[i]) { i++; continue; }
      let end = i;
      while (end < n && original[end] !== patched[end]) end++;
      for (let off = i; off < end; off += 255) {
        const len = Math.min(255, end - off);
        const rec = new Uint8Array(9 + len);
        const dv = new DataView(rec.buffer);
        dv.setUint32(0, off % 4294967296, true);
        dv.setUint32(4, Math.floor(off / 4294967296), true);
        rec[8] = len;
        rec.set(patched.subarray(off, off + len), 9);
        chunks.push(rec);
      }
      i = end;
    }
    let total = 0;
    for (const c of chunks) total += c.length;
    const out = new Uint8Array(total);
    let at = 0;
    for (const c of chunks) { out.set(c, at); at += c.length; }
    return out;
  }

  window.LegaiaDiscPatch = { parse, apply, looksLikePatch, write };
}());
