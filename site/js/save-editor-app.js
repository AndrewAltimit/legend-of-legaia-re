/* save-editor-app.js - the in-browser save editor (tooling/save-editor.html).
 *
 * The model is Rust (crates/web-save-editor) in the tool bundle; this file is
 * its page. The exports are stateless, so the page holds the file as loaded
 * plus a list of edits, and recomputes everything from those two after each
 * change:
 *
 *   save_editor_open(bytes, raw_name)       -> JSON: format, export targets,
 *                                              saves with fields + warnings
 *   save_editor_apply(bytes, edits_json)    -> the edited container
 *   save_editor_diff(before, after)         -> JSON: changed fields, restamped
 *                                              checksums, stray byte counts
 *   save_editor_export(bytes, target, blk, raw_name)
 *                                           -> the container in another format
 *   save_editor_item_names(exe, exe_name)   -> JSON: the disc's item names
 *
 * Item names are the game's text, so the site carries none: the page reads
 * the boot executable out of the player's own disc image (DiscInfo.readBootExe,
 * Blob.slice reads only, from a picked file or the site's cached disc in
 * RomCache) and keeps the decoded names in localStorage under NAMES_KEY. A row
 * with no name shows its item number.
 *
 * Nothing is uploaded: the file is read with the File API and the result is
 * handed back through LegaiaUtil.downloadFile. Classic script. */
(function () {
  'use strict';

  var $ = function (id) { return document.getElementById(id); };
  var esc = window.escapeHtml;

  /* The decoded names, in this browser only. NAMES_OFF marks a visitor who
   * chose Forget names: the cached disc is then not read again on its own. */
  var NAMES_KEY = 'legaia-save-editor-item-names';
  var NAMES_OFF = 'legaia-save-editor-item-names-off';

  var state = {
    name: '',        /* the picked file's name */
    rawName: '',     /* the card file name of a raw save, which carries none */
    original: null,  /* Uint8Array as loaded */
    edited: null,    /* original with `edits` applied */
    listing: null,   /* save_editor_open(edited) */
    edits: [],       /* [{ block, field, value }], one per (block, field) */
    block: null,     /* the selected save's block */
    originalListing: null, /* save_editor_open(original) */
    mod: null,
    names: null,     /* save_editor_item_names(...) + { disc: {name, size} } */
  };

  function setStatus(text, kind) {
    var el = $('se-status');
    el.textContent = text;
    el.className = 'se-status' + (kind ? ' is-' + kind : '');
  }

  function errText(err) {
    return err && err.message ? err.message : String(err);
  }

  /* The name a card files a raw save under, out of the name of the file it was
   * exported to (`BESCES-01945PRO-03`); empty when that does not say. */
  function cardName(fileName) {
    var m = /B[A-Z]{5}-\d{5}PRO-\d\d/i.exec(fileName);
    return m ? m[0].toUpperCase() : '';
  }

  function num(n) {
    return Number(n).toLocaleString('en-US');
  }

  /* ---------------- recompute ---------------- */

  /* Apply the edit list to the original and re-read everything. Throws when
   * the model refuses an edit; the caller drops the edit and says why. */
  function recompute() {
    var m = state.mod;
    state.edited = m.save_editor_apply(state.original, JSON.stringify(state.edits));
    state.listing = JSON.parse(m.save_editor_open(state.edited, state.rawName));
  }

  function pickFirst() {
    var first = (state.listing.saves || []).filter(function (s) { return s.legaia; })[0];
    state.block = first ? first.block : null;
  }

  function setEdit(block, field, value) {
    var prev = state.edits.slice();
    state.edits = state.edits.filter(function (e) {
      return !(e.block === block && e.field === field);
    });
    state.edits.push({ block: block, field: field, value: value });
    try {
      recompute();
      return null;
    } catch (err) {
      state.edits = prev;
      recompute();
      return errText(err);
    }
  }

  function currentSave() {
    if (!state.listing) return null;
    var saves = state.listing.saves || [];
    for (var i = 0; i < saves.length; i++) {
      if (saves[i].block === state.block) return saves[i];
    }
    return null;
  }

  function originalValue(block, field) {
    var l = state.originalListing;
    var saves = (l && l.saves) || [];
    for (var i = 0; i < saves.length; i++) {
      if (saves[i].block !== block) continue;
      var fs = saves[i].fields || [];
      for (var j = 0; j < fs.length; j++) if (fs[j].id === field) return fs[j].value;
    }
    return null;
  }

  /* ---------------- item names ---------------- */

  /* Record `n`'s name in the save at `block` (the hero groups' labels). */
  function recordName(block, n) {
    var label = groupLabel(block, 'char' + n);
    return label === 'char' + n ? null : label;
  }

  /* Item `id`'s name from the loaded disc, a hero's weapon under the save's
   * own name for that hero; null without names. */
  function itemName(id, block) {
    var n = state.names;
    if (!n || id === null || id === undefined) return null;
    var pn = n.party_named || [];
    for (var i = 0; i < pn.length; i++) {
      if (pn[i].id !== id) continue;
      var who = recordName(block, pn[i].record);
      if (who) return who + pn[i].rest;
    }
    return (n.names || [])[id] || null;
  }

  function hex2(id) {
    return '0x' + (id < 16 ? '0' : '') + id.toString(16).toUpperCase();
  }

  /* An inventory row's label as HTML: the name and its number with names,
   * the model's "Slot N: item 0xNN" without. */
  function itemLabelHtml(f, block) {
    var name = itemName(f.item, block);
    if (!name) return esc(f.label);
    var slot = String(f.field || f.id).replace(/^item\./, '');
    return esc('Slot ' + slot + ': ' + name) + ' <span class="se-id">' + hex2(f.item) + '</span>';
  }

  /* ---------------- render ---------------- */

  function renderFormat() {
    var l = state.listing;
    var el = $('se-format');
    el.hidden = false;
    el.innerHTML = '<strong>' + esc(state.name) + '</strong>: ' + esc(l.description)
      + (l.signed
        ? '. This file is signed by the console, so it is downloaded as another format below.'
        : '.');
    if (!l.nameless) return;
    /* A card names its saves by release, and the console lists its own only. */
    var listed = l.releases.some(function (r) { return state.rawName.indexOf(r.code) > 0; });
    el.innerHTML += ' <label>This file does not say which release the save is from. Release: <select id="se-release">'
      + (listed ? '' : '<option selected disabled>' + esc(state.rawName) + ', by its file name</option>')
      + l.releases.map(function (r) {
        return '<option value="' + r.code + '"' + (state.rawName.indexOf(r.code) > 0 ? ' selected' : '') + '>' + esc(r.label) + '</option>';
      }).join('') + '</select></label>';
  }

  function renderSaves() {
    var el = $('se-saves');
    var saves = state.listing.saves || [];
    el.hidden = false;
    if (!saves.length) {
      el.innerHTML = '<p>No saves on this card.</p>';
      return;
    }
    el.innerHTML = saves.map(function (s) {
      var pressed = s.block === state.block ? 'true' : 'false';
      if (!s.legaia) {
        return '<button type="button" class="se-save" disabled><b>Block ' + s.block + '</b>'
          + esc(s.product_code || 'unnamed save') + (s.other_release
            ? ' - Legend of Legaia, from a release this page cannot edit</button>'
            : ' - not a Legend of Legaia save</button>');
      }
      var warn = (s.warnings || []).length;
      return '<button type="button" class="se-save" data-block="' + s.block + '" aria-pressed="' + pressed + '">'
        + '<b>Block ' + s.block + (s.location ? ' - ' + esc(s.location) : '') + '</b>'
        + (s.release ? esc(s.release) + ' - ' : '') + esc((s.party || []).join(', ') || 'no party') + (s.play_time ? ' - ' + esc(s.play_time) : '')
        + (warn ? ' - ' + warn + ' warning' + (warn === 1 ? '' : 's') : '')
        + '</button>';
    }).join('');
  }

  function renderWarnings(save) {
    var el = $('se-warnings');
    var ws = (save && save.warnings) || [];
    el.hidden = !ws.length;
    el.innerHTML = ws.map(function (w, i) {
      return '<div class="se-warn"><p>' + esc(w.message) + '</p>'
        + (w.fix === null || w.fix === undefined ? ''
          : '<button type="button" class="btn btn-primary" data-fix="' + i + '">Fix</button>')
        + '</div>';
    }).join('');
  }

  function fieldHtml(save, f, warned) {
    var changed = originalValue(save.block, f.id) !== f.value;
    var cls = 'se-field' + (changed ? ' is-changed' : '') + (warned[f.id] ? ' is-warn' : '');
    var label = '<span>' + (f.item !== null && f.item !== undefined ? itemLabelHtml(f, save.block) : esc(f.label)) + '</span>';
    if (!f.editable) {
      return '<div class="' + cls + '">' + label + '<span class="se-ro">' + num(f.value) + '</span></div>';
    }
    return '<label class="' + cls + '">' + label
      + '<input type="number" inputmode="numeric" step="1" min="' + f.min + '" max="' + f.max + '"'
      + ' value="' + f.value + '" data-field="' + esc(f.id) + '">'
      + '<span class="se-err" hidden></span></label>';
  }

  function renderFields(save) {
    var el = $('se-fields');
    if (!save) {
      el.hidden = true;
      el.innerHTML = '';
      return;
    }
    var warned = {};
    (save.warnings || []).forEach(function (w) { warned[w.field] = true; });
    el.hidden = false;
    el.innerHTML = (save.groups || []).map(function (g) {
      var fs = (save.fields || []).filter(function (f) { return f.group === g.id; });
      if (!fs.length) return '';
      var hint = g.id === 'items' && !state.names
        ? '<p class="se-note se-hint">Listed by item number: load item names from your disc above to see them by name.</p>'
        : '';
      return '<fieldset class="se-group"><legend>' + esc(g.label) + '</legend>' + hint + '<div class="se-grid">'
        + fs.map(function (f) { return fieldHtml(save, f, warned); }).join('')
        + '</div></fieldset>';
    }).join('');
  }

  function renderDiff() {
    var d = JSON.parse(state.mod.save_editor_diff(state.original, state.edited));
    var changes = d.changes || [];
    var html = changes.length
      ? '<ul class="se-diff-list">' + changes.map(function (c) {
        return '<li>Block ' + c.block + ': '
          + (c.item !== null && c.item !== undefined ? itemLabelHtml(c, c.block) : esc(c.label))
          + (c.group && c.group.indexOf('char') === 0 ? ' (' + esc(groupLabel(c.block, c.group)) + ')' : '')
          + ' ' + num(c.before) + ' &rarr; ' + num(c.after) + '</li>';
      }).join('') + '</ul>'
      : '<p>No values changed.</p>';
    if ((d.checksum_restamped || []).length) {
      html += '<p class="se-note">Checksum updated for block ' + d.checksum_restamped.join(', ') + '.</p>';
    }
    if (d.preview_bytes) {
      html += '<p class="se-note">The load screen preview was updated to match ('
        + d.preview_bytes + ' byte' + (d.preview_bytes === 1 ? '' : 's') + ').</p>';
    }
    html += d.other_bytes
      ? '<p class="se-status is-bad">' + d.other_bytes + ' other bytes changed - this should not happen; please report it.</p>'
      : '<p class="se-note">No other bytes changed.</p>';
    $('se-diff').innerHTML = html;
  }

  function groupLabel(block, group) {
    var saves = (state.listing && state.listing.saves) || [];
    for (var i = 0; i < saves.length; i++) {
      if (saves[i].block !== block) continue;
      var gs = saves[i].groups || [];
      for (var j = 0; j < gs.length; j++) if (gs[j].id === group) return gs[j].label;
    }
    return group;
  }

  function renderTargets() {
    var sel = $('se-target');
    var l = state.listing;
    var keep = sel.value;
    sel.innerHTML = (l.targets || []).map(function (t) {
      var same = t.label === l.format;
      return '<option value="' + esc(t.label) + '">' + esc(t.description)
        + (same ? ' (same as opened)' : '') + '</option>';
    }).join('');
    var want = keep || (l.signed ? 'mcr' : l.format);
    sel.value = want;
    renderTargetNote();
  }

  function selectedTarget() {
    var l = state.listing;
    var v = $('se-target').value;
    var ts = (l && l.targets) || [];
    for (var i = 0; i < ts.length; i++) if (ts[i].label === v) return ts[i];
    return null;
  }

  function renderTargetNote() {
    var t = selectedTarget();
    var note = '';
    if (t && t.one_save) {
      note = 'A single-save file holds one save: the download keeps block ' + state.block + ' only.';
    } else if (t && !t.card && state.listing.card === false && t.label !== state.listing.format) {
      note = 'The save is converted; its contents are unchanged.';
    } else if (t && t.card && !state.listing.card) {
      note = 'The save is placed on a fresh, otherwise empty card, in block 1.';
    }
    $('se-target-note').textContent = note;
  }

  function render() {
    renderFormat();
    renderSaves();
    renderNames(lastMeta);
    var save = currentSave();
    renderWarnings(save);
    renderFields(save);
    $('se-out').hidden = false;
    renderTargets();
    renderDiff();
  }

  /* ---------------- names from the disc ---------------- */

  function storeGet(key) {
    try { return window.localStorage.getItem(key); } catch (e) { return null; }
  }
  function storeSet(key, value) {
    try {
      if (value === null) window.localStorage.removeItem(key);
      else window.localStorage.setItem(key, value);
    } catch (e) { /* storage refused: names last this visit only */ }
  }

  function loadStoredNames() {
    var raw = storeGet(NAMES_KEY);
    if (!raw) return null;
    try {
      var n = JSON.parse(raw);
      return n && n.names && n.names.length ? n : null;
    } catch (e) { return null; }
  }

  function setNamesStatus(text, kind) {
    var el = $('se-names-status');
    el.textContent = text;
    el.className = 'se-note' + (kind ? ' se-status is-' + kind : '');
  }

  var lastMeta = null;   /* the cached disc renderNames was last told of */
  function renderNames(cachedMeta) {
    lastMeta = cachedMeta;
    var n = state.names;
    var cachedBtn = $('se-names-cached');
    var save = currentSave();
    var differs = !!(n && save && save.exe && save.exe !== n.exe);
    if (n) {
      setNamesStatus(n.named + ' item names from ' + (n.disc && n.disc.name ? n.disc.name : 'your disc')
        + ' (' + n.exe + '), kept in this browser only.'
        + (differs ? ' This save is from another release (' + save.release + '): the names are the ones this disc uses.' : ''),
        differs ? '' : 'good');
    } else {
      setNamesStatus('Without your disc, items are listed by number. The names are read from your own disc image in this tab; nothing is uploaded.');
    }
    $('se-names-forget').hidden = !n;
    var offerCached = !!(cachedMeta && cachedMeta.name)
      && !(n && n.disc && n.disc.name === cachedMeta.name && n.disc.size === cachedMeta.size);
    cachedBtn.hidden = !offerCached;
    if (offerCached) cachedBtn.textContent = 'Read names from the cached disc (' + cachedMeta.name + ')';
  }

  function cachedMeta() {
    if (!window.RomCache || !window.RomCache.meta) return Promise.resolve(null);
    return window.RomCache.meta().catch(function () { return null; });
  }

  /* Read the item names out of `source` ({name, size, blob} or a File). */
  var namesBusy = null;
  function namesFrom(source) {
    var key = source.name + '|' + source.size;
    if (namesBusy === key) return Promise.resolve();
    namesBusy = key;
    setNamesStatus('Reading the item names from ' + source.name + '...');
    var reader = window.DiscInfo.readerFor(source.blob ? source : { name: source.name, size: source.size, blob: source });
    return Promise.all([window.DiscInfo.readBootExe(reader), window.LegaiaWasm.load()]).then(function (r) {
      var exe = r[0];
      var n = JSON.parse(r[1].save_editor_item_names(exe.bytes, exe.name));
      n.disc = { name: source.name, size: source.size };
      state.names = n;
      storeSet(NAMES_KEY, JSON.stringify(n));
      storeSet(NAMES_OFF, null);
      return cachedMeta().then(function (m) {
        renderNames(m);
        if (state.listing) render();
      });
    }).catch(function (err) {
      return cachedMeta().then(function (m) {
        renderNames(m);
        setNamesStatus('Could not read item names from ' + source.name + ': ' + errText(err)
          + (state.names ? ' The names already loaded are kept.' : ''), 'bad');
      });
    }).then(function () { namesBusy = null; });
  }

  function namesFromCache() {
    if (!window.RomCache || !window.RomCache.get) return Promise.resolve();
    return window.RomCache.get().then(function (rec) {
      if (rec && rec.blob) return namesFrom(rec);
    });
  }

  /* Names on arrival: the stored ones at once, then - unless the visitor chose
   * Forget names - the site's cached disc when it is not the disc the stored
   * names came from (a swapped or newly patched disc). */
  function initNames() {
    state.names = loadStoredNames();
    cachedMeta().then(function (m) {
      renderNames(m);
      if (!m || !m.name || storeGet(NAMES_OFF)) return;
      var n = state.names;
      if (n && n.disc && n.disc.name === m.name && n.disc.size === m.size) return;
      return namesFromCache();
    });
    window.addEventListener('legaia-disc-cache', function (e) {
      var m = e.detail;
      if (!m || storeGet(NAMES_OFF)) { renderNames(m); return; }
      var n = state.names;
      if (n && n.disc && n.disc.name === m.name && n.disc.size === m.size) { renderNames(m); return; }
      namesFromCache();
    });
  }

  function forgetNames() {
    state.names = null;
    storeSet(NAMES_KEY, null);
    storeSet(NAMES_OFF, '1');
    cachedMeta().then(function (m) {
      renderNames(m);
      if (state.listing) render();
    });
  }

  /* ---------------- events ---------------- */

  function openFile(file) {
    setStatus('Reading ' + file.name + '...');
    Promise.all([file.arrayBuffer(), window.LegaiaWasm.load()]).then(function (r) {
      state.mod = r[1];
      state.name = file.name;
      state.rawName = cardName(file.name) || 'BASCUS-94254PRO-00';
      state.original = new Uint8Array(r[0]);
      state.edits = [];
      state.originalListing = JSON.parse(state.mod.save_editor_open(state.original, state.rawName));
      recompute();
      pickFirst();
      $('se-target').value = '';
      render();
      var n = (state.listing.saves || []).filter(function (s) { return s.legaia; }).length;
      setStatus(n
        ? 'Opened ' + file.name + ': ' + n + ' Legend of Legaia save' + (n === 1 ? '' : 's') + '.'
        : 'No Legend of Legaia save in ' + file.name + '.', n ? 'good' : 'bad');
    }).catch(function (err) {
      state.original = null;
      ['se-format', 'se-saves', 'se-warnings', 'se-fields', 'se-out'].forEach(function (id) { $(id).hidden = true; });
      setStatus('Could not open that file: ' + errText(err), 'bad');
    });
  }

  function onFieldChange(input) {
    var field = input.getAttribute('data-field');
    var err = input.parentNode.querySelector('.se-err');
    var v = input.value.trim();
    if (!/^-?\d+$/.test(v)) {
      err.hidden = false;
      err.textContent = 'Enter a whole number.';
      return;
    }
    var problem = setEdit(state.block, field, parseInt(v, 10));
    if (problem) {
      err.hidden = false;
      err.textContent = problem;
      return;
    }
    render();
    setStatus('Edited. Check the changes below, then download.', 'good');
  }

  function onFix(index) {
    var save = currentSave();
    var w = save && save.warnings[index];
    if (!w) return;
    var problem = setEdit(state.block, w.field, w.fix);
    if (problem) {
      setStatus('That fix could not be applied: ' + problem, 'bad');
      return;
    }
    render();
    setStatus('Fixed. Check the changes below, then download.', 'good');
  }

  function outName(target) {
    var stem = state.name.replace(/\.[^.]+$/, '') || 'save';
    var ext = (state.name.match(/\.([^.]+)$/) || [])[1];
    if (target !== state.listing.format || !ext) ext = target === 'raw' ? 'bin' : target;
    return stem + '-edited.' + ext;
  }

  function download() {
    var t = selectedTarget();
    if (!t || !state.edited) return;
    try {
      var out = state.mod.save_editor_export(state.edited, t.label, state.block || 1, state.rawName);
      var name = outName(t.label);
      window.LegaiaUtil.downloadFile(out, name);
      setStatus('Downloaded ' + name + '.', 'good');
    } catch (err) {
      setStatus('Could not write that format: ' + errText(err), 'bad');
    }
  }

  function wire() {
    $('se-file').addEventListener('change', function (e) {
      var f = e.target.files && e.target.files[0];
      if (f) openFile(f);
    });
    $('se-saves').addEventListener('click', function (e) {
      var b = e.target.closest('[data-block]');
      if (!b) return;
      state.block = parseInt(b.getAttribute('data-block'), 10);
      render();
    });
    $('se-format').addEventListener('change', function (e) {
      if (e.target.id !== 'se-release') return;
      state.rawName = (e.target.value.indexOf('SCUS') === 0 ? 'BA' : 'BE') + e.target.value + 'PRO-00';
      recompute();
      if (!state.block) pickFirst();
      render();
    });
    $('se-warnings').addEventListener('click', function (e) {
      var b = e.target.closest('[data-fix]');
      if (b) onFix(parseInt(b.getAttribute('data-fix'), 10));
    });
    $('se-fields').addEventListener('change', function (e) {
      if (e.target.matches('input[data-field]')) onFieldChange(e.target);
    });
    $('se-target').addEventListener('change', renderTargetNote);
    $('se-names-file').addEventListener('change', function (e) {
      var f = e.target.files && e.target.files[0];
      e.target.value = '';
      if (!f) return;
      /* Names first; then the disc joins the site's cache, as a pick on any
         disc page does, so the next page needs no pick either. */
      namesFrom(f).then(function () {
        if (state.names && state.names.disc.name === f.name && window.RomCache && window.RomCache.put) {
          return window.RomCache.put(f).catch(function () { /* quota: names still kept */ });
        }
      });
    });
    $('se-names-cached').addEventListener('click', function () { namesFromCache(); });
    $('se-names-forget').addEventListener('click', forgetNames);
    initNames();
    $('se-download').addEventListener('click', download);
    $('se-reset').addEventListener('click', function () {
      if (!state.original) return;
      state.edits = [];
      recompute();
      render();
      setStatus('All changes undone.', 'good');
    });
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', wire);
  else wire();
})();
