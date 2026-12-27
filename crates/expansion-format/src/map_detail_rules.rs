//! The validator's rules for a map's detail layer
//! ([`crate::map_detail`]): decorations, brushes, edge runs, lights,
//! animated materials and fog. Called from the map's own rules
//! ([`crate::map_rules`]).

use crate::map::{MAX_WALL_HEIGHT, MapDef, TileGrid};
use crate::map_detail::{
    BACKDROP_MAX_HEIGHT, CEILING_MAX_HEIGHT, CHAIN_MAX_WIDTH, MAX_DECORATIONS, MaterialFx,
    SURROUND_MAX_REACH, SURROUND_REGION_MAX_DEPTH,
};
use crate::map_rules::{check_light, check_mesh};
use crate::validate::Checker;

/// The palette sizes a glTF texture quantises to.
pub const MODEL_PALETTE_SIZES: [u16; 2] = [16, 256];

pub(crate) fn check_detail(
    m: &MapDef,
    cx: &mut Checker<'_>,
    base: Option<&str>,
    grid: Option<&TileGrid>,
) {
    let on = |t: [u16; 2]| {
        grid.is_none_or(|g| usize::from(t[0]) < g.width && usize::from(t[1]) < g.height)
    };
    for (i, d) in m.decor.iter().enumerate() {
        let at = format!("decor[{i}]");
        check_mesh(cx, &format!("{at}.mesh"), &d.mesh, base);
        if !on(d.tile) {
            cx.error(
                &format!("{at}.tile"),
                format!("tile {:?} is off the map", d.tile),
            );
        }
        check_scale(cx, &format!("{at}.scale"), d.scale);
    }
    check_surround(m, cx);
    check_ceiling(m, cx);
    check_ground_motion(m, cx);
    for (i, s) in m.scatter.iter().enumerate() {
        let at = format!("scatter[{i}]");
        if s.meshes.is_empty() {
            cx.error(&format!("{at}.meshes"), "the brush has no meshes");
        }
        for (k, sm) in s.meshes.iter().enumerate() {
            check_mesh(cx, &format!("{at}.meshes[{k}].mesh"), &sm.mesh, base);
            if let Some([a, b]) = sm.scale {
                check_scale(cx, &format!("{at}.meshes[{k}].scale"), Some(a.min(b)));
            }
        }
        if !(s.density.is_finite() && s.density >= 0.0) {
            cx.error(
                &format!("{at}.density"),
                format!("density {} is not a count", s.density),
            );
        }
        if !on([s.rect[0], s.rect[1]]) || !on([s.rect[2], s.rect[3]]) {
            cx.error(&format!("{at}.rect"), "the rectangle runs off the map");
        }
        check_scale(cx, &format!("{at}.scale"), Some(s.scale[0].min(s.scale[1])));
        if s.jitter > 64 {
            cx.warning(
                &format!("{at}.jitter"),
                "jitter past 64 lets a mesh's origin leave its tile; it draws while its own \
                 tile is in view",
            );
        }
    }
    for (i, e) in m.edges.iter().enumerate() {
        let at = format!("edges[{i}]");
        check_mesh(cx, &format!("{at}.mesh"), &e.mesh, base);
        check_scale(cx, &format!("{at}.scale"), e.scale);
        if e.every == 0 {
            cx.error(&format!("{at}.every"), "`every` counts from 1");
        }
    }
    if grid.is_some() {
        match m.decorations() {
            Ok(d) if d.is_empty() => {}
            Ok(d) if d.len() > MAX_DECORATIONS / 2 => cx.warning(
                "scatter",
                format!(
                    "{} decorations; the limit is {MAX_DECORATIONS}, and every one is baked \
                     when the map loads",
                    d.len()
                ),
            ),
            Ok(_) => {}
            Err(e) => cx.error("decor", format!("{e:#}")),
        }
        if let Ok(d) = m.decorations() {
            let props: std::collections::BTreeSet<[u16; 2]> =
                m.props.iter().map(|p| p.tile).collect();
            let on_props = d.iter().filter(|d| props.contains(&d.tile)).count();
            if on_props > 0 {
                cx.warning(
                    "decor",
                    format!(
                        "{on_props} decorations stand on placed props' tiles and are left out \
                         (a cell draws one record)"
                    ),
                );
            }
        }
    }
    for (i, l) in m.lighting.lamps.iter().enumerate() {
        let at = format!("lighting.lamps[{i}]");
        l.gone.check(cx, &format!("{at}.gone"));
        if !on(l.tile) {
            cx.error(
                &format!("{at}.tile"),
                format!("tile {:?} is off the map", l.tile),
            );
        }
        check_light(
            cx,
            &at,
            l.radius,
            [l.flicker, l.breathe],
            [l.period, l.breathe_period],
        );
    }
    for (i, fx) in m.materials.iter().enumerate() {
        let at = format!("materials[{i}]");
        if fx.period() < 1 {
            cx.error(
                &format!("{at}.period"),
                format!("period {} frames; it must be at least 1", fx.period()),
            );
        }
        match fx {
            MaterialFx::Cycle { start, count, .. }
            | MaterialFx::Hsv { start, count, .. }
            | MaterialFx::Tint { start, count, .. } => {
                if *count == 0 || usize::from(*start) + usize::from(*count) > 256 {
                    cx.error(
                        &format!("{at}.count"),
                        format!(
                            "entries {start}..{} are outside a 256-entry palette",
                            usize::from(*start) + usize::from(*count)
                        ),
                    );
                }
                if matches!(fx, MaterialFx::Cycle { .. }) && *count < 2 {
                    cx.warning(&format!("{at}.count"), "a cycle of one entry never moves");
                }
                if let MaterialFx::Tint {
                    hue, value, color, ..
                } = fx
                {
                    if !hue.is_finite() {
                        cx.error(&format!("{at}.hue"), "the hue turn must be a number");
                    }
                    if !(-255..=255).contains(value) {
                        cx.error(&format!("{at}.value"), "value is outside -255..=255");
                    }
                    if *hue == 0.0 && *value == 0 && *color == [128; 3] {
                        cx.warning(&at, "a tint with no hue, value or colour changes nothing");
                    }
                }
            }
            MaterialFx::Scroll { dx, dy, .. } => {
                if *dx == 0 && *dy == 0 {
                    cx.warning(&at, "a scroll with `dx = dy = 0` never moves");
                }
            }
        }
    }
    for (i, d) in m.decals.iter().enumerate() {
        let at = format!("decals[{i}]");
        if d.tile.is_none() && d.rect.is_none() {
            cx.warning(&at, "a decal with neither `tile` nor `rect` places nothing");
        }
        if let Some(t) = d.tile
            && !on(t)
        {
            cx.error(&format!("{at}.tile"), format!("tile {t:?} is off the map"));
        }
        if let Some(r) = d.rect
            && (!on([r[0], r[1]]) || !on([r[2], r[3]]))
        {
            cx.error(&format!("{at}.rect"), "the rectangle runs off the map");
        }
        if !(3..=16).contains(&d.sides) {
            cx.error(
                &format!("{at}.sides"),
                format!("sides {} is outside 3..=16", d.sides),
            );
        }
        if d.size[0] == 0 || d.size[1] == 0 || d.size[0] > 1024 || d.size[1] > 1024 {
            cx.error(
                &format!("{at}.size"),
                "a decal is 1..=1024 world units a side",
            );
        }
        if !(d.density.is_finite() && (0.0..=8.0).contains(&d.density)) {
            cx.error(
                &format!("{at}.density"),
                format!("density {} is outside 0..=8", d.density),
            );
        }
    }
    if grid.is_some()
        && let Err(e) = m.decals()
    {
        cx.error("decals", format!("{e:#}"));
    }
    for (i, e) in m.emitters.iter().enumerate() {
        let at = format!("emitters[{i}]");
        e.gone.check(cx, &format!("{at}.gone"));
        if !on([e.rect[0], e.rect[1]]) || !on([e.rect[2], e.rect[3]]) {
            cx.error(&format!("{at}.rect"), "the rectangle runs off the map");
        }
        if let Some(c) = e.count
            && c > crate::map_detail::MAX_PARTICLES
        {
            cx.error(
                &format!("{at}.count"),
                format!(
                    "{c} particles; an emitter keeps at most {}",
                    crate::map_detail::MAX_PARTICLES
                ),
            );
        }
        if e.life.is_some_and(|l| l < 1) {
            cx.error(&format!("{at}.life"), "a particle lives at least 1 frame");
        }
    }
    if !(0.0..=1.0).contains(&m.fog.strength) {
        cx.error(
            "fog.strength",
            format!("{} is outside 0..=1", m.fog.strength),
        );
    }
    for (i, f) in m.fog.regions.iter().enumerate() {
        let at = format!("fog.regions[{i}]");
        if !on([f.rect[0], f.rect[1]]) || !on([f.rect[2], f.rect[3]]) {
            cx.error(&format!("{at}.rect"), "the rectangle runs off the map");
        }
    }
}

/// Living ground ([`crate::ground_motion`]): characters the legend names,
/// a wave that moves, and rungs enough on the ladder for every phase step.
fn check_ground_motion(m: &MapDef, cx: &mut Checker<'_>) {
    use crate::ground_motion::{
        GroundMotionKind, MAX_GROUND_MOTION_AMPLITUDE, MAX_GROUND_MOTION_PHASES,
    };
    if m.ground_motion.is_empty() {
        return;
    }
    if m.terrain.is_some() {
        cx.error(
            "ground_motion",
            "a terrain floors on its heightfield, not the tier ladder ground motion moves",
        );
        return;
    }
    if m.floor_heights.is_empty() {
        cx.error(
            "ground_motion",
            "ground motion needs the map's own `floor_heights`: its rungs rest at those heights",
        );
        return;
    }
    let mut claimed = String::new();
    for (i, d) in m.ground_motion.iter().enumerate() {
        let at = format!("ground_motion[{i}]");
        if d.chars.is_empty() {
            cx.error(
                &format!("{at}.chars"),
                "the motion names no legend character",
            );
        }
        for c in d.chars.chars() {
            if m.style(c).is_none() {
                cx.error(
                    &format!("{at}.chars"),
                    format!("{c:?} is not a legend character"),
                );
            } else if claimed.contains(c) {
                cx.warning(
                    &format!("{at}.chars"),
                    format!("{c:?} moves with an earlier motion; this one leaves it"),
                );
            }
        }
        claimed.push_str(&d.chars);
        if d.amplitude == 0 {
            cx.warning(&format!("{at}.amplitude"), "an amplitude of 0 never moves");
        } else if d.amplitude.unsigned_abs() > MAX_GROUND_MOTION_AMPLITUDE.unsigned_abs() {
            cx.error(
                &format!("{at}.amplitude"),
                format!(
                    "amplitude {} is past {MAX_GROUND_MOTION_AMPLITUDE} world units",
                    d.amplitude
                ),
            );
        } else if d.amplitude.unsigned_abs() > 24
            && d.chars
                .chars()
                .filter_map(|c| m.style(c))
                .any(|s| s.walls.mask() != 0xF)
        {
            cx.warning(
                &format!("{at}.amplitude"),
                format!(
                    "the party walks this floor and rides a {}-unit swing; props on it stay put",
                    d.amplitude
                ),
            );
        }
        if d.period < 2 {
            cx.error(
                &format!("{at}.period"),
                format!("period {} frames; a cycle is at least 2", d.period),
            );
        }
        if d.kind != GroundMotionKind::Breathe {
            if !(1..=MAX_GROUND_MOTION_PHASES).contains(&d.phases) {
                cx.error(
                    &format!("{at}.phases"),
                    format!(
                        "phases {} is outside 1..={MAX_GROUND_MOTION_PHASES}",
                        d.phases
                    ),
                );
            }
            if !(d.wavelength.is_finite() && d.wavelength > 0.0) {
                cx.error(
                    &format!("{at}.wavelength"),
                    format!("wavelength {} is not a length in tiles", d.wavelength),
                );
            }
        }
    }
    let plan = m.ground_motion_plan();
    if plan.short > 0 {
        cx.error(
            "ground_motion",
            format!(
                "the motions need {} ladder rungs more than the map's {} tiers leave free; \
                 fewer phases or fewer tiers under the moving characters",
                plan.short,
                crate::map::FLOOR_TIERS
            ),
        );
    }
}

/// A surround: a drop at all, within reach of the field grid's margin, and
/// not on a terrain, which draws its own skirt.
fn check_surround(m: &MapDef, cx: &mut Checker<'_>) {
    let Some(s) = &m.surround else {
        return;
    };
    if s.depth == 0 || s.depth > MAX_WALL_HEIGHT * 4 {
        cx.error(
            "surround.depth",
            format!("depth {} is not in 1..={}", s.depth, MAX_WALL_HEIGHT * 4),
        );
    }
    if s.reach > SURROUND_MAX_REACH {
        cx.error(
            "surround.reach",
            format!("reach {} is past {SURROUND_MAX_REACH}", s.reach),
        );
    }
    if let Some(b) = &s.backdrop {
        if b.height == 0 || b.height > BACKDROP_MAX_HEIGHT {
            cx.error(
                "surround.backdrop.height",
                format!("height {} is not in 1..={BACKDROP_MAX_HEIGHT}", b.height),
            );
        }
        if b.distance == 0 || b.distance > s.reach {
            cx.error(
                "surround.backdrop.distance",
                format!(
                    "distance {} is not in 1..={} (the surround's reach)",
                    b.distance, s.reach
                ),
            );
        }
        if b.tile >= 64 {
            cx.error(
                "surround.backdrop.tile",
                format!("atlas cell {} is past 63", b.tile),
            );
        }
        if let Some(c) = b
            .sides
            .chars()
            .find(|c| !"nesw".contains(c.to_ascii_lowercase()))
        {
            cx.error(
                "surround.backdrop.sides",
                format!("{c:?} is not one of n, e, s, w"),
            );
        } else if b.sides.is_empty() {
            cx.warning(
                "surround.backdrop.sides",
                "no side named: the backdrop is not drawn",
            );
        }
    }
    for (i, r) in s.regions.iter().enumerate() {
        let at = format!("surround.regions[{i}]");
        if r.depth == 0 || r.depth > SURROUND_REGION_MAX_DEPTH {
            cx.error(
                &format!("{at}.depth"),
                format!(
                    "depth {} is not in 1..={SURROUND_REGION_MAX_DEPTH}",
                    r.depth
                ),
            );
        }
        for (what, cell) in [("ground", r.ground), ("side", r.side)] {
            if let Some(c) = cell
                && c.tile >= 64
            {
                cx.error(
                    &format!("{at}.{what}.tile"),
                    format!("atlas cell {} is past 63", c.tile),
                );
            }
        }
        let size = m.tiles.rows.len();
        let width = m
            .tiles
            .rows
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(0);
        if usize::from(r.rect[0].max(r.rect[2])) >= width
            || usize::from(r.rect[1].max(r.rect[3])) >= size
        {
            cx.error(&format!("{at}.rect"), "the rectangle runs off the map");
        }
        if let Ok(grid) = m.tile_grid() {
            let (c0, c1) = (r.rect[0].min(r.rect[2]), r.rect[0].max(r.rect[2]));
            let (r0, r1) = (r.rect[1].min(r.rect[3]), r.rect[1].max(r.rect[3]));
            let any_void = (r0..=r1).any(|row| {
                (c0..=c1).any(|col| {
                    grid.get(usize::from(col), usize::from(row))
                        .is_some_and(|t| t.void)
                })
            });
            if !any_void {
                cx.warning(
                    &format!("{at}.rect"),
                    "no void tile inside the rectangle: the region draws nothing",
                );
            }
        }
    }
    if m.terrain.is_some() {
        cx.warning(
            "surround",
            "a terrain draws its own skirt past the map's edges; the surround is not drawn",
        );
    }
}

/// A ceiling: a height in range, real atlas cells, a chain with a width,
/// and something for it to do.
fn check_ceiling(m: &MapDef, cx: &mut Checker<'_>) {
    let Some(c) = &m.ceiling else {
        return;
    };
    if c.height == 0 || c.height > CEILING_MAX_HEIGHT {
        cx.error(
            "ceiling.height",
            format!("height {} is not in 1..={CEILING_MAX_HEIGHT}", c.height),
        );
    }
    if let Some(cell) = &c.cell
        && cell.tile >= 64
    {
        cx.error(
            "ceiling.cell.tile",
            format!("atlas cell {} is past 63", cell.tile),
        );
    }
    if let Some(ch) = &c.chain {
        if ch.tile >= 64 {
            cx.error(
                "ceiling.chain.tile",
                format!("atlas cell {} is past 63", ch.tile),
            );
        }
        if ch.width == 0 || ch.width > CHAIN_MAX_WIDTH {
            cx.error(
                "ceiling.chain.width",
                format!("width {} is not in 1..={CHAIN_MAX_WIDTH}", ch.width),
            );
        }
        if !m.props.iter().any(|p| p.hangs) && !m.decor.iter().any(|d| d.hangs) {
            cx.warning(
                "ceiling.chain",
                "no prop or decoration is marked `hangs`: no chain is drawn",
            );
        }
        for (i, id) in ch.items.iter().enumerate() {
            let hung = m.props.iter().any(|p| p.hangs && p.id == *id)
                || m.decor.iter().any(|d| d.hangs && d.id == *id);
            if !hung {
                cx.error(
                    &format!("ceiling.chain.items[{i}]"),
                    format!("{id:?} names no prop or decoration marked `hangs`"),
                );
            }
        }
    }
    if c.cell.is_none() && c.chain.is_none() {
        cx.warning(
            "ceiling",
            "neither `cell` nor `chain`: the ceiling draws nothing",
        );
    }
}

fn check_scale(cx: &mut Checker<'_>, at: &str, scale: Option<f32>) {
    if let Some(s) = scale
        && !(s.is_finite() && s > 0.0)
    {
        cx.error(at, format!("scale {s} is not positive"));
    }
}

/// A glTF model asset: carried by the pack, `.glb` with the binary glTF
/// header or `.gltf` JSON, quantised to a palette size the renderer has.
pub(crate) fn check_model_asset(cx: &mut Checker<'_>, at: &str, asset: &str, colors: Option<u16>) {
    let field = format!("{at}.asset");
    let Some(bytes) = cx.pack().assets.get(asset).cloned() else {
        cx.error(&field, format!("the pack carries no `assets/{asset}`"));
        return;
    };
    let lower = asset.to_ascii_lowercase();
    if lower.ends_with(".glb") {
        let ok = bytes.len() >= 12
            && &bytes[..4] == b"glTF"
            && u32::from_le_bytes(bytes[4..8].try_into().expect("4 bytes")) == 2;
        if !ok {
            cx.error(&field, "not a glTF 2.0 binary (`glTF` header, version 2)");
        }
    } else if lower.ends_with(".gltf") {
        if bytes.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
            cx.error(&field, "not glTF JSON");
        }
    } else {
        cx.error(&field, "a model asset is a `.glb` or `.gltf` file");
    }
    if let Some(c) = colors
        && !MODEL_PALETTE_SIZES.contains(&c)
    {
        cx.error(
            &format!("{at}.colors"),
            format!("colors {c}: a model texture quantises to 16 or 256 colours"),
        );
    }
}
