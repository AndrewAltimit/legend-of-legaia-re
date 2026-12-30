//! The photosensitivity guard over the ambient CLUT-cell cyclers
//! (`clut_cell_fx::SoftenedCell` inside `World::step_ambient_fx`, gated by
//! `World::toggles.reduce_flashing`).
//!
//! koin3's dance-floor records full-swing their cells' `v_add`
//! `-256 <-> 0` on consecutive game ticks - a 15 Hz bright/black strobe.
//! With the guard ON (the default) the *written* brightness follows the
//! simulated one's running mean instead of jumping; with it OFF the written
//! texels are the retail-exact ones. Hue passes through either way.

use super::*;

const RECT: (u16, u16, u16, u16) = (0x20, 0x1FB, 16, 1);

fn strobe_fx(v_add: i16) -> legaia_engine_field::clut_cell_fx::ClutCellFx {
    legaia_engine_field::clut_cell_fx::ClutCellFx {
        rect: RECT,
        h_add: 0,
        s_add: 0,
        v_add,
        mode: 0,
        white: 0,
    }
}

fn part_with(
    fx: legaia_engine_field::clut_cell_fx::ClutCellFx,
) -> crate::world::ambient::AmbientPart {
    crate::world::ambient::AmbientPart {
        record_off: 0,
        model_sel: 0x4000,
        reserved: 0,
        buf: Vec::new(),
        state: Default::default(),
        // Finished part holding a live cell_fx: `step_ambient_fx` still
        // applies it (the `!finished || cell_fx` filter), and with no
        // banked ticks the tick/retire walk never runs, so the test owns
        // the target values.
        finished: true,
        cell_fx: Some(fx),
        scroll_fx: Vec::new(),
        cycler: Default::default(),
        prev_morph_weights: Default::default(),
        last_vm_ops: 0,
        last_vm_cycles: 0,
        vm_entered: false,
        last_image_moves: 0,
        scroll_fired: false,
        behind_walk: false,
    }
}

/// Seed a recognisable capture row so `apply_hsv_cell` output is non-trivial.
fn seeded_vram() -> psx_tim::Vram {
    let mut vram = psx_tim::Vram::new();
    // Mid-brightness distinct texels on the strobe row.
    let row: Vec<u8> = (0..16u16)
        .flat_map(|i| (0x3DEFu16 | (i & 1) << 15).to_le_bytes())
        .collect();
    vram.write_block(RECT.0, RECT.1, RECT.2, RECT.3, &row);
    vram
}

fn row_at(vram: &psx_tim::Vram) -> Vec<u16> {
    (0..16)
        .map(|i| vram.as_u16()[RECT.1 as usize * 1024 + RECT.0 as usize + i])
        .collect()
}

#[test]
fn guard_on_writes_the_limited_texels() {
    let mut w = World::new();
    assert!(w.toggles.reduce_flashing, "guard must default ON");
    let mut vram = seeded_vram();
    w.ambient.fx.push(part_with(strobe_fx(-256)));
    // No banked ticks: apply-only (the part survives; the walk never runs).
    assert!(w.step_ambient_fx(&mut vram));
    // First application snapped to the target.
    let src = w.ambient.cell_captures[&RECT].clone();
    let expect = legaia_engine_field::clut_cell_fx::apply_hsv_cell(&src, &strobe_fx(-256));
    assert_eq!(row_at(&vram), expect);
    // The next write, a tick later on the strobe's other phase, is neither
    // phase's own.
    w.ambient.fx[0].cell_fx = Some(strobe_fx(0));
    w.ambient.ticked_ahead = 1;
    assert!(w.step_ambient_fx(&mut vram));
    assert_ne!(row_at(&vram), expect);
    assert_ne!(row_at(&vram), src);
}

#[test]
fn guard_off_applies_retail_exact_targets_and_keeps_no_state() {
    let mut w = World::new();
    w.toggles.reduce_flashing = false;
    let mut vram = seeded_vram();
    let pristine = row_at(&vram);
    w.ambient.fx.push(part_with(strobe_fx(-256)));
    assert!(w.step_ambient_fx(&mut vram));
    let src = w.ambient.cell_captures[&RECT].clone();
    assert_eq!(src, pristine);
    assert_eq!(
        row_at(&vram),
        legaia_engine_field::clut_cell_fx::apply_hsv_cell(&src, &strobe_fx(-256))
    );
    // Back to the other strobe phase: applied verbatim (pristine row).
    w.ambient.fx[0].cell_fx = Some(strobe_fx(0));
    assert!(w.step_ambient_fx(&mut vram));
    assert_eq!(row_at(&vram), pristine);
    assert!(
        w.ambient.flash_applied.is_empty(),
        "guard off keeps no state"
    );
}
