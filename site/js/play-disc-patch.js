/* play-disc-patch.js - a disc patch or a translation played over the player's
 * disc, with nothing written anywhere: the play page's twin of the launcher's
 * dropped patch (crates/engine-shell/src/launcher/patch.rs).
 *
 * Classic script (no `import` / `export` - see docs/tooling/site-shell.md).
 * Defines `window.LegaiaDiscPatch` = { read, apply, looksLikePatch, write }.
 *
 *   read(name, bytes)     the patch as { kind, description, ... }, or throws
 *                         with a player-facing reason. `kind` is `ppf` (PPF
 *                         1.0, 2.0 and 3.0, what
 *                         `legaia_disc_patch::ppf::parse_ppf` reads), `xdelta`
 *                         or `language` (a language pack's .yaml).
 *   apply(blob, patch, progress)  { blob, note }: the patched image, the
 *                         changed parts stitched between untouched slices of
 *                         `blob`, so the image stays disk-backed and
 *                         `LegaiaPlayDisc` reads it in parts as it reads the
 *                         disc itself. Throws when the patch is for another
 *                         disc. `xdelta` and `language` run in the module
 *                         `LegaiaWasm.loadParty` fetches (crates/web-party);
 *                         `progress` hears percentages from them.
 *   looksLikePatch(name, head)  a patch by its name or its first bytes.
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
  const WRONG_DISC = 'the patch was made for a different disc image';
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
    const version = { PPF10: 1, PPF20: 2, PPF30: 3 }[magic];
    if (!version) throw new Error('it is not a PPF patch');
    if (b.length < 0x3C) throw new Error('the patch is cut short');
    const description = ascii(b, 6, 0x38).replace(/[\s\0]+$/, '');
    const undo = version === 3 && b[0x3A] !== 0;
    const end = version === 1 ? b.length : findDiz(b);
    /* 1.0 has no more header; 2.0 has the image's size and always a
     * validation block; 3.0 flags. */
    let pos = version === 1 ? 0x38 : 0x3C;
    let blockCheck = null;
    if (version === 2 || (version === 3 && b[0x39] !== 0)) {
      if (pos + BLOCK_CHECK_LEN > end) throw new Error('the patch is cut short');
      blockCheck = b.subarray(pos, pos + BLOCK_CHECK_LEN);
      pos += BLOCK_CHECK_LEN;
    }
    const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
    const records = [];
    while (pos < end) {
      const at = version === 3 ? 8 : 4;
      if (pos + at + 1 > end) throw new Error('the patch is cut short');
      const offset = dv.getUint32(pos, true) + (at === 8 ? dv.getUint32(pos + 4, true) * 4294967296 : 0);
      const len = b[pos + at];
      pos += at + 1;
      if (pos + len * (undo ? 2 : 1) > end) throw new Error('the patch is cut short');
      records.push({ offset, bytes: b.subarray(pos, pos + len) });
      pos += len * (undo ? 2 : 1);
    }
    return { kind: 'ppf', description, blockCheck, records };
  }

  function readBlob(blob, start, end) {
    return blob.slice(start, end).arrayBuffer().then((ab) => new Uint8Array(ab));
  }

  async function applyPpf(blob, patch) {
    const size = blob.size;
    if (patch.blockCheck) {
      const head = await readBlob(blob, BLOCK_CHECK_OFFSET, BLOCK_CHECK_OFFSET + BLOCK_CHECK_LEN);
      const want = patch.blockCheck;
      let same = head.length === want.length;
      for (let i = 0; same && i < want.length; i++) same = head[i] === want[i];
      if (!same) throw new Error(WRONG_DISC);
    }
    /* The touched sectors, grouped into runs of neighbours. */
    const touched = new Set();
    for (const r of patch.records) {
      if (!r.bytes.length) continue;
      if (r.offset + r.bytes.length > size) {
        throw new Error(WRONG_DISC);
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

  const starts = (b, magic) => !!b && b.length >= magic.length && magic.every((m, i) => b[i] === m);
  const isPpf = (b) => starts(b, [0x50, 0x50, 0x46]);
  const isXdelta = (b) => starts(b, [0xD6, 0xC3, 0xC4]);

  function looksLikePatch(name, head) {
    return isPpf(head) || isXdelta(head) || /\.(ppf|xdelta3?|vcdiff|ya?ml)$/i.test(name || '');
  }

  function read(name, bytes) {
    if (isPpf(bytes)) return parse(bytes);
    if (isXdelta(bytes)) return { kind: 'xdelta', description: '', bytes };
    if (/\.ya?ml$/i.test(name)) {
      const yaml = new TextDecoder().decode(bytes);
      if (!/^format:\s*['"]?legaia-text-pack/m.test(yaml)) throw new Error('it is not a Legend of Legaia language pack');
      return { kind: 'language', description: '', yaml };
    }
    throw new Error('it is not a PPF or xdelta patch');
  }

  /* An .xdelta, window by window: a window that comes out as the original has
   * it at the same place stays a slice of the disc. */
  async function applyXdelta(blob, patch, progress) {
    const mod = await window.LegaiaWasm.loadParty();
    const dec = new mod.XdeltaPatch(patch.bytes);
    try {
      const parts = [];
      let at = 0;
      for (let w = dec.next_window(); w; w = dec.next_window()) {
        const [pos, len] = w;
        if (pos + len > blob.size) throw new Error(WRONG_DISC);
        const source = await readBlob(blob, pos, pos + len);
        const built = dec.decode(source);
        const same = pos === at && len === built.length && source.every((v, i) => v === built[i]);
        /* A Blob part holds the bytes outside this page's memory. */
        parts.push(same ? blob.slice(at, at + len) : new Blob([built]));
        at += built.length;
        progress(Math.min(99, Math.floor(at * 100 / blob.size)));
      }
      return { blob: new Blob(parts), note: '' };
    } catch (e) {
      const from = dec.made_from();
      const why = e && e.message ? e.message : String(e);
      throw new Error(from && /different disc/.test(why) ? `it was made for "${from}", not for this disc` : why);
    } finally {
      dec.free();
    }
  }

  const PART = RAW * 256;
  async function applyLanguage(blob, patch, progress) {
    const mod = await window.LegaiaWasm.loadParty();
    progress(5);
    let done;
    try {
      done = new mod.TranslatedDisc(new Uint8Array(await blob.arrayBuffer()), patch.yaml);
    } catch (e) {
      if (e instanceof RangeError || e instanceof WebAssembly.RuntimeError) {
        throw new Error('this device does not have enough free memory to translate the disc in the browser');
      }
      throw e;
    }
    try {
      const parts = [];
      for (let at = 0; at < blob.size; at += PART) {
        const end = Math.min(blob.size, at + PART);
        const changed = done.changed(at, await readBlob(blob, at, end));
        parts.push(changed ? new Blob([changed]) : blob.slice(at, end));
        progress(Math.min(99, 50 + Math.floor(end * 50 / blob.size)));
      }
      const kept = done.lines_kept();
      return {
        blob: new Blob(parts),
        note: `In ${done.language()}.${kept ? ` ${kept} lines did not fit and stay in English.` : ''}`,
      };
    } finally {
      done.free();
    }
  }

  async function apply(blob, patch, progress) {
    const said = progress || (() => {});
    if (patch.kind === 'xdelta') return applyXdelta(blob, patch, said);
    if (patch.kind === 'language') return applyLanguage(blob, patch, said);
    return { blob: await applyPpf(blob, patch), note: '' };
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

  window.LegaiaDiscPatch = { read, apply, looksLikePatch, write };
}());
