//! The play page's smoothed normals over a mesh that holds textured and
//! untextured prims in one stream. The native window draws the two from two
//! meshes and smooths the textured one alone
//! (`legaia_tmd::mesh::compute_smooth_normals`), so an untextured face on a
//! shared corner must leave the textured prims' normals as they are.
//!
//! Runs `site/js/webgl-math.js` under `node`; skips (and passes) without one.

use std::process::Command;

const SCRIPT: &str = r#"
const fs = require('fs'), vm = require('vm');
const ctx = vm.createContext({ window: {} });
vm.runInContext(fs.readFileSync(process.argv[1], 'utf8'), ctx);
vm.runInContext(`
  // A textured floor triangle, and an untextured wall on its edge.
  const pos = new Float32Array([0,0,0, 10,0,0, 0,0,10,  0,0,0, 0,10,0, 10,0,0]);
  const idx = new Uint32Array([0,1,2, 3,4,5]);
  const flat = new Uint8Array(24).map((_, i) => (i === 3 || i === 7 || i === 11) ? 255 : 0);
  out = [Array.from(computeSmoothNormals(pos, idx, flat)), Array.from(computeSmoothNormals(pos, idx))];
`, ctx);
console.log(ctx.out[0].slice(0, 9).map((v) => v + 0).join(','));
console.log(ctx.out[1][2] !== 0);
"#;

#[test]
fn an_untextured_face_bends_no_textured_normal() {
    let js = concat!(env!("CARGO_MANIFEST_DIR"), "/../../site/js/webgl-math.js");
    let Ok(run) = Command::new("node").args(["-e", SCRIPT, js]).output() else {
        eprintln!("[skip] no node");
        return;
    };
    let out = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "{out}{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let mut lines = out.lines();
    assert_eq!(
        lines.next(),
        Some("0,-1,0,0,-1,0,0,-1,0"),
        "the floor's own"
    );
    assert_eq!(lines.next(), Some("true"), "the wall shares its corners");
}
