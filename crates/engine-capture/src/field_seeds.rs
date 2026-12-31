//! The field-side seeds a capture carries - a scene's placed-object clips,
//! ambient walkers, morph envelopes, fog pool, sprite arms, turning parts, CLUT-cell
//! cyclers, scroller rects, panel widget and camera block - as records with
//! the environment form the image child reads them back from.

use legaia_engine_core::world::SeededVramRect;

/// `retail_scene_grade` as `LEGAIA_SEAT_GRADE`: the op-`0x34` tween's
/// fields as comma-separated integers in [`grade_from_env`]'s order (from,
/// to, delay, duration, hold, clock, kind, blend).
pub fn grade_env(t: &legaia_engine_field::actor_colour_tween::ColourTween) -> String {
    [
        i32::from(t.from.0),
        i32::from(t.from.1),
        i32::from(t.from.2),
        i32::from(t.to.0),
        i32::from(t.to.1),
        i32::from(t.to.2),
        i32::from(t.delay),
        i32::from(t.duration),
        i32::from(t.hold),
        i32::from(t.clock),
        i32::from(t.push_kind),
        i32::from(t.push_blend),
    ]
    .iter()
    .map(|x| x.to_string())
    .collect::<Vec<_>>()
    .join(",")
}

/// Inverse of [`grade_env`].
pub fn grade_from_env(s: &str) -> Option<legaia_engine_field::actor_colour_tween::ColourTween> {
    let v: Vec<i32> = s
        .split(',')
        .map(|t| t.trim().parse().ok())
        .collect::<Option<_>>()?;
    if v.len() != 12 {
        return None;
    }
    let c = |i: usize| (v[i] as u16, v[i + 1] as u16, v[i + 2] as u16);
    Some(legaia_engine_field::actor_colour_tween::ColourTween {
        from: c(0),
        to: c(3),
        delay: v[6] as i16,
        duration: v[7] as i16,
        hold: v[8] as i16,
        clock: v[9] as u16,
        flags: 0,
        push_kind: v[10] as i16,
        push_blend: v[11] as i16,
    })
}

/// `retail_attached_lights` as `LEGAIA_SEAT_LIGHTS`: per light, its
/// integer fields `,`-joined in [`lights_from_env`]'s order with the
/// keyframe script last as hex, lights `;`-joined.
pub fn lights_env(lights: &[legaia_engine_core::world::AttachedLightSeed]) -> String {
    lights
        .iter()
        .map(|l| {
            let v: [i64; 20] = [
                i64::from(l.flat),
                i64::from(l.offset_y),
                i64::from(l.half_extent.0),
                i64::from(l.half_extent.1),
                i64::from(l.color_a),
                i64::from(l.color_b),
                i64::from(l.abr),
                i64::from(l.cursor),
                i64::from(l.frame),
                i64::from(l.from_extent.0),
                i64::from(l.from_extent.1),
                i64::from(l.from_y),
                i64::from(l.from_a[0]),
                i64::from(l.from_a[1]),
                i64::from(l.from_a[2]),
                i64::from(l.from_b[0]),
                i64::from(l.from_b[1]),
                i64::from(l.from_b[2]),
                i64::from(l.rewind),
                l.script.len() as i64,
            ];
            let hex: String = l.script.iter().map(|b| format!("{b:02x}")).collect();
            let mut f: Vec<String> = v.iter().map(|x| x.to_string()).collect();
            f.push(hex);
            f.join(",")
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Inverse of [`lights_env`]; a malformed light is dropped.
pub fn lights_from_env(s: &str) -> Vec<legaia_engine_core::world::AttachedLightSeed> {
    s.split(';')
        .filter_map(|e| {
            let f: Vec<&str> = e.trim().split(',').collect();
            if f.len() != 21 {
                return None;
            }
            let v: Vec<i64> = f[..20]
                .iter()
                .map(|t| t.trim().parse().ok())
                .collect::<Option<_>>()?;
            let hex = f[20].trim();
            let script: Vec<u8> = (0..hex.len() / 2)
                .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
                .collect::<Option<_>>()?;
            if script.len() as i64 != v[19] {
                return None;
            }
            Some(legaia_engine_core::world::AttachedLightSeed {
                flat: v[0] as u16,
                offset_y: v[1] as i16,
                half_extent: (v[2] as i16, v[3] as i16),
                color_a: v[4] as u32,
                color_b: v[5] as u32,
                abr: v[6] as u8,
                script,
                cursor: v[7] as i16,
                frame: v[8] as i16,
                from_extent: (v[9] as i16, v[10] as i16),
                from_y: v[11] as i16,
                from_a: [v[12] as u8, v[13] as u8, v[14] as u8],
                from_b: [v[15] as u8, v[16] as u8, v[17] as u8],
                rewind: v[18] as i16,
            })
        })
        .collect()
}

/// `retail_panel` as `LEGAIA_SEAT_PANEL`: the widget's fields as
/// comma-separated integers in [`panel_from_env`]'s order.
pub fn panel_env(p: &legaia_engine_effects::screen_fx::PanelWidget) -> String {
    let mut v: Vec<i32> = Vec::new();
    v.extend(p.cur.iter().map(|&x| i32::from(x)));
    v.extend(p.target.iter().map(|&x| i32::from(x)));
    v.extend(p.base.iter().map(|&x| i32::from(x)));
    v.extend([
        i32::from(p.t),
        i32::from(p.dur),
        i32::from(p.w0),
        i32::from(p.h0),
        i32::from(p.u),
        i32::from(p.v),
        i32::from(p.texpage),
        i32::from(p.texpage2),
    ]);
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Inverse of [`panel_env`].
pub fn panel_from_env(s: &str) -> Option<legaia_engine_effects::screen_fx::PanelWidget> {
    let v: Vec<i32> = s
        .split(',')
        .map(|t| t.trim().parse().ok())
        .collect::<Option<_>>()?;
    if v.len() != 21 {
        return None;
    }
    let h = |i: usize| v[i] as i16;
    Some(legaia_engine_effects::screen_fx::PanelWidget {
        cur: [h(0), h(1), h(2), h(3), h(4)],
        target: [h(5), h(6), h(7), h(8), h(9)],
        base: [h(10), h(11), h(12)],
        t: h(13),
        dur: h(14),
        w0: h(15),
        h0: h(16),
        u: v[17] as u8,
        v: v[18] as u8,
        texpage: v[19] as u16,
        texpage2: v[20] as u16,
    })
}

/// `retail_scroll_rects` as the bytes of a `LEGAIA_SEAT_VRAM_RECTS` file:
/// per rect `x, y, w, h` (`u16` LE) then its `w * h` texels.
pub fn vram_rects_file(rects: &[SeededVramRect]) -> Vec<u8> {
    let mut out = Vec::new();
    for ((x, y, w, h), texels) in rects {
        for v in [*x, *y, *w, *h].iter().chain(texels) {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

/// Inverse of [`vram_rects_file`]; a truncated tail is dropped.
pub fn vram_rects_from_file(bytes: &[u8]) -> Vec<SeededVramRect> {
    let words: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i + 4 <= words.len() {
        let (x, y, w, h) = (words[i], words[i + 1], words[i + 2], words[i + 3]);
        let n = usize::from(w) * usize::from(h);
        let Some(texels) = words.get(i + 4..i + 4 + n) else {
            break;
        };
        out.push(((x, y, w, h), texels.to_vec()));
        i += 4 + n;
    }
    out
}

/// One drawn field actor's clip words: record `+0x50`, clip id `+0x5C`,
/// cursor `+0x68`, control word `+0x62` and cursor step `+0x6A` - what the
/// anim tick `FUN_800204F8` steps and the draw walker poses from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObjectClipSeed {
    pub record: u16,
    pub clip: u8,
    pub cursor: i16,
    pub flags: u16,
    pub rate: i16,
}

/// `LEGAIA_SEAT_OBJECT_CLIPS`: `record:clip:cursor:flags:rate`, `;`-joined.
pub fn object_clips_env(clips: &[ObjectClipSeed]) -> String {
    clips
        .iter()
        .map(|c| {
            format!(
                "{}:{}:{}:{}:{}",
                c.record, c.clip, c.cursor, c.flags, c.rate
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Inverse of [`object_clips_env`]; a malformed entry is dropped.
pub fn object_clips_from_env(v: &str) -> Vec<ObjectClipSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.split(':').map(str::trim);
            Some(ObjectClipSeed {
                record: f.next()?.parse().ok()?,
                clip: f.next()?.parse().ok()?,
                cursor: f.next()?.parse().ok()?,
                flags: f.next()?.parse().ok()?,
                rate: f.next()?.parse().ok()?,
            })
        })
        .collect()
}

/// `LEGAIA_SEAT_TILTS`: `flat:pitch:roll`, `,`-joined - each placement's
/// X / Z Euler angles (`+0x24` / `+0x28`).
pub fn tilts_env(tilts: &[(u16, i16, i16)]) -> String {
    tilts
        .iter()
        .map(|(f, p, r)| format!("{f}:{p}:{r}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Inverse of [`tilts_env`]; a malformed entry is dropped.
pub fn tilts_from_env(v: &str) -> Vec<(u16, i16, i16)> {
    v.split(',')
        .filter_map(|e| {
            let mut f = e.split(':').map(str::trim);
            Some((
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
            ))
        })
        .collect()
}

/// `LEGAIA_SEAT_LOOKS`: `flat:object:x:y:z`, `,`-joined - each placement's look
/// turn (op `4C 45`): the object it turns and the three angles.
pub fn looks_env(looks: &[(u16, u8, [i16; 3])]) -> String {
    looks
        .iter()
        .map(|(f, o, [x, y, z])| format!("{f}:{o}:{x}:{y}:{z}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Inverse of [`looks_env`]; a malformed entry is dropped.
pub fn looks_from_env(v: &str) -> Vec<(u16, u8, [i16; 3])> {
    v.split(',')
        .filter_map(|e| {
            let mut f = e.split(':').map(str::trim);
            let (flat, object) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?);
            let mut angle = || f.next()?.parse().ok();
            Some((flat, object, [angle()?, angle()?, angle()?]))
        })
        .collect()
}

/// `LEGAIA_SEAT_OBJECT_SCALES`: `flat:scale`, `,`-joined - each field
/// actor's render scale (`+0x72`, `4096` = 1.0).
pub fn scales_env(scales: &[(u16, u16)]) -> String {
    scales
        .iter()
        .map(|(f, s)| format!("{f}:{s}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Inverse of [`scales_env`]; a malformed entry is dropped.
pub fn scales_from_env(v: &str) -> Vec<(u16, u16)> {
    v.split(',')
        .filter_map(|e| {
            let (f, s) = e.split_once(':')?;
            Some((f.trim().parse().ok()?, s.trim().parse().ok()?))
        })
        .collect()
}

/// `LEGAIA_SEAT_TINTS`: `flat:colour:blend`, `,`-joined - each placement's
/// draw tint, the GTE far colour `+0x74` (`0xBBGGRR`) and its `IR0` `+0x78`.
pub fn tints_env(tints: &[(u16, u32, u16)]) -> String {
    tints
        .iter()
        .map(|(f, c, b)| format!("{f}:{c}:{b}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Inverse of [`tints_env`]; a malformed entry is dropped.
pub fn tints_from_env(v: &str) -> Vec<(u16, u32, u16)> {
    v.split(',')
        .filter_map(|e| {
            let mut f = e.split(':').map(str::trim);
            Some((
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
            ))
        })
        .collect()
}

/// One ambient walker's live seat: flat MAN index `+0x50`, `+0x14` /
/// `+0x18`, and the retail-space heading `+0x26`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalkerSeed {
    pub flat: u16,
    pub x: i16,
    pub z: i16,
    pub heading: u16,
}

/// `retail_walkers` as `LEGAIA_SEAT_WALKERS`: `flat:x:z:heading` per
/// walker, `;`-joined, decimal.
pub fn walkers_env(w: &[WalkerSeed]) -> String {
    w.iter()
        .map(|s| format!("{}:{}:{}:{}", s.flat, s.x, s.z, s.heading))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`walkers_env`].
pub fn walkers_from_env(v: &str) -> Vec<WalkerSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            Some(WalkerSeed {
                flat: f.next()?.parse().ok()?,
                x: f.next()?.parse().ok()?,
                z: f.next()?.parse().ok()?,
                heading: f.next()?.parse().ok()?,
            })
        })
        .collect()
}

/// One field actor's live VDF morph envelope (op `0x4B`,
/// `legaia_engine_core::world::npc_morph`): its flat MAN index `+0x50`, the
/// lane weights `+0xA0 + i*2` over its `+0x6C` lanes, the lane-done mask
/// `+0x7C` and the envelope control word `+0x62`. `lanes` is each lane's arm
/// (`+0xB0 + i` sub-entry, `+0xB8` / `+0xC8` ramp rates): a script armed them,
/// so where the record that ran it has ended a card load does not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MorphSeed {
    pub flat: u16,
    pub weights: Vec<u16>,
    /// `(sub-entry, up, down)` per lane; empty leaves the engine's arm alone.
    pub lanes: Vec<(u8, u16, u16)>,
    pub done_mask: u32,
    pub env: u16,
}

/// One `4C D8` morph-weight actor's live envelope, the actor being known by its
/// two rates (`+0x3C` / `+0x3E`): where its ping-pong stands is time since the
/// scene entered, so a seed writes it on the frame it captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MorphWeightSeed {
    pub up_rate: i16,
    pub down_rate: i16,
    pub weight: i16,
    pub descending: bool,
}

/// One floor-ladder oscillator's live words (`FUN_801DA930`'s `+0x50`, `+0x80`,
/// `+0x84`, `+0x88`, `+0x8C`), which `World::seed_floor_ladder` writes over the
/// engine's. Where a rung stands is time since the scene's install ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloorBobSeed {
    pub rung: u16,
    pub pos: i32,
    pub vel: i32,
    pub accel: i32,
    pub target: i32,
}

/// `retail_floor_bobs` as `LEGAIA_SEAT_FLOOR_BOBS`:
/// `rung:pos:vel:accel:target` per oscillator, `;`-joined.
pub fn floor_bobs_env(b: &[FloorBobSeed]) -> String {
    b.iter()
        .map(|s| format!("{}:{}:{}:{}:{}", s.rung, s.pos, s.vel, s.accel, s.target))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`floor_bobs_env`].
pub fn floor_bobs_from_env(v: &str) -> Vec<FloorBobSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.split(':');
            Some(FloorBobSeed {
                rung: f.next()?.parse().ok()?,
                pos: f.next()?.parse().ok()?,
                vel: f.next()?.parse().ok()?,
                accel: f.next()?.parse().ok()?,
                target: f.next()?.parse().ok()?,
            })
        })
        .collect()
}

/// The sixteen rungs of a state's floor ladder as `LEGAIA_SEAT_FLOOR_LADDER`,
/// `:`-joined.
pub fn floor_ladder_env(l: &[i16; 16]) -> String {
    l.map(|r| r.to_string()).join(":")
}

/// Parse [`floor_ladder_env`]; `None` unless it names sixteen rungs.
pub fn floor_ladder_from_env(v: &str) -> Option<[i16; 16]> {
    let rungs: Vec<i16> = v.split(':').filter_map(|e| e.parse().ok()).collect();
    rungs.try_into().ok()
}

/// A state's visible-tile window as `LEGAIA_SEAT_VIEW_WINDOW`, `:`-joined.
pub fn view_window_env(w: &[i8; 4]) -> String {
    w.map(|b| b.to_string()).join(":")
}

/// Parse [`view_window_env`]; `None` unless it names four bytes.
pub fn view_window_from_env(v: &str) -> Option<[i8; 4]> {
    let w: Vec<i8> = v.split(':').filter_map(|e| e.parse().ok()).collect();
    w.try_into().ok()
}

/// A state's latched walk-region box as `LEGAIA_SEAT_REGION_BOX`,
/// `:`-joined.
pub fn region_box_env(b: &[u8; 4]) -> String {
    b.map(|b| b.to_string()).join(":")
}

/// Parse [`region_box_env`]; `None` unless it names four bytes.
pub fn region_box_from_env(v: &str) -> Option<[u8; 4]> {
    let b: Vec<u8> = v.split(':').filter_map(|e| e.parse().ok()).collect();
    b.try_into().ok()
}

/// One actor of the windowed static-object list: its descriptor (`+0x60`) and
/// position. Its height names the rung the ladder held when the sweep
/// (`FUN_801D7B50`) spawned it, which a later `4C 9E` does not move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowActorSeed {
    pub descriptor: u16,
    pub x: i16,
    pub y: i16,
    pub z: i16,
}

/// `retail_window_actors` as `LEGAIA_SEAT_WINDOW_ACTORS`:
/// `descriptor:x:y:z` per actor, `;`-joined.
pub fn window_actors_env(a: &[WindowActorSeed]) -> String {
    a.iter()
        .map(|s| format!("{}:{}:{}:{}", s.descriptor, s.x, s.y, s.z))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`window_actors_env`].
pub fn window_actors_from_env(v: &str) -> Vec<WindowActorSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.split(':');
            Some(WindowActorSeed {
                descriptor: f.next()?.parse().ok()?,
                x: f.next()?.parse().ok()?,
                y: f.next()?.parse().ok()?,
                z: f.next()?.parse().ok()?,
            })
        })
        .collect()
}

/// `retail_morph_weights` as `LEGAIA_SEAT_MORPH_WEIGHTS`:
/// `up:down:weight:descending` per actor, `;`-joined.
pub fn morph_weights_env(m: &[MorphWeightSeed]) -> String {
    m.iter()
        .map(|s| {
            format!(
                "{}:{}:{}:{}",
                s.up_rate,
                s.down_rate,
                s.weight,
                u8::from(s.descending)
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`morph_weights_env`].
pub fn morph_weights_from_env(v: &str) -> Vec<MorphWeightSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.split(':');
            Some(MorphWeightSeed {
                up_rate: f.next()?.parse().ok()?,
                down_rate: f.next()?.parse().ok()?,
                weight: f.next()?.parse().ok()?,
                descending: f.next()? == "1",
            })
        })
        .collect()
}

/// `retail_morphs` as `LEGAIA_SEAT_MORPHS`:
/// `flat:w0/w1/..:done:env` per actor, `;`-joined, numbers in hex.
pub fn morphs_env(m: &[MorphSeed]) -> String {
    m.iter()
        .map(|s| {
            format!(
                "{:x}:{}:{:x}:{:x}:{}",
                s.flat,
                s.weights
                    .iter()
                    .map(|w| format!("{w:x}"))
                    .collect::<Vec<_>>()
                    .join("/"),
                s.done_mask,
                s.env,
                s.lanes
                    .iter()
                    .map(|(i, u, d)| format!("{i:x}.{u:x}.{d:x}"))
                    .collect::<Vec<_>>()
                    .join("/"),
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`morphs_env`]. The lanes field may be missing or empty.
pub fn morphs_from_env(v: &str) -> Vec<MorphSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            let flat = u16::from_str_radix(f.next()?, 16).ok()?;
            let weights = f
                .next()?
                .split('/')
                .map(|w| u16::from_str_radix(w, 16).ok())
                .collect::<Option<Vec<u16>>>()?;
            let done_mask = u32::from_str_radix(f.next()?, 16).ok()?;
            let env = u16::from_str_radix(f.next()?, 16).ok()?;
            let lanes = f
                .next()
                .unwrap_or_default()
                .split('/')
                .filter(|l| !l.is_empty())
                .map(|l| {
                    let mut p = l.split('.');
                    Some((
                        u8::from_str_radix(p.next()?, 16).ok()?,
                        u16::from_str_radix(p.next()?, 16).ok()?,
                        u16::from_str_radix(p.next()?, 16).ok()?,
                    ))
                })
                .collect::<Option<Vec<_>>>()?;
            Some(MorphSeed {
                flat,
                weights,
                lanes,
                done_mask,
                env,
            })
        })
        .collect()
}

/// `retail_fog` as `LEGAIA_SEAT_FOG`: `slot,age,rate,vx,vz,x,z,y,grey` per
/// record, `;`-separated.
pub fn fog_env(fog: &[legaia_engine_field::fog_particles::FogParticle]) -> String {
    fog.iter()
        .map(|p| {
            format!(
                "{},{},{},{},{},{},{},{},{}",
                p.slot, p.age, p.rate, p.vx, p.vz, p.x, p.z, p.y, p.grey
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Inverse of [`fog_env`]; malformed entries are dropped.
pub fn fog_from_env(s: &str) -> Vec<legaia_engine_field::fog_particles::FogParticle> {
    s.split(';')
        .filter_map(|e| {
            let v: Vec<i64> = e.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let [slot, age, rate, vx, vz, x, z, y, grey] = <[i64; 9]>::try_from(v).ok()?;
            Some(legaia_engine_field::fog_particles::FogParticle {
                age: age as u16,
                rate: rate as u16,
                slot: slot as u8,
                alive: true,
                vx: vx as i8,
                vz: vz as i8,
                x: x as i32,
                z: z as i32,
                y: y as i16,
                grey: grey as u8,
            })
        })
        .collect()
}

/// `retail_sprite_arms` as `LEGAIA_SEAT_SPRITE_ARMS`:
/// `record,x,y,z,r24,r26,r28,scale,colour,level,pose` per sheet,
/// `;`-separated, with a twelfth field `b4:b6:b8:ba:c8[:9c]` on a default-arm
/// node that carries its shape (and its column count).
pub fn sprite_arms_env(s: &[legaia_engine_core::world::ambient::SpriteArmSeed]) -> String {
    s.iter()
        .map(|a| {
            let pose: String = a
                .pose
                .iter()
                .flat_map(|e| e.iter().map(|b| format!("{b:02x}")))
                .collect();
            let shape = a.shape.map_or(String::new(), |v| {
                let columns = a.columns.map_or(String::new(), |c| format!(":{c}"));
                format!(",{}:{}:{}:{}:{}{columns}", v[0], v[1], v[2], v[3], v[4])
            });
            let cell = a.cell.map_or(String::new(), |c| {
                format!(",cell:{}:{}:{}:{}", c[0], c[1], c[2], c[3])
            });
            format!(
                "{},{},{},{},{},{},{},{},{},{},{pose}{shape}{cell}",
                a.record_off,
                a.pos[0],
                a.pos[1],
                a.pos[2],
                a.rot[0],
                a.rot[1],
                a.rot[2],
                a.scale,
                a.colour,
                a.level
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Inverse of [`sprite_arms_env`]; malformed entries are dropped.
pub fn sprite_arms_from_env(s: &str) -> Vec<legaia_engine_core::world::ambient::SpriteArmSeed> {
    s.split(';')
        .filter_map(|e| {
            let mut fields: Vec<&str> = e.split(',').collect();
            let cell = match fields.last()?.strip_prefix("cell:") {
                Some(c) => {
                    fields.pop();
                    let v: Vec<i16> = c.split(':').filter_map(|x| x.parse().ok()).collect();
                    Some(<[i16; 4]>::try_from(v).ok()?)
                }
                None => None,
            };
            let (shape, columns) = if fields.len() == 12 {
                let mut v: Vec<i16> = fields
                    .pop()?
                    .split(':')
                    .filter_map(|x| x.trim().parse().ok())
                    .collect();
                let columns = (v.len() == 6).then(|| v.pop()).flatten();
                (
                    Some(<[i16; 5]>::try_from(v).ok()?),
                    columns.map(|c| c as u16),
                )
            } else {
                (None, None)
            };
            let pose_hex = if fields.len() == 11 {
                fields.pop()?
            } else {
                ""
            };
            let v: Vec<i64> = fields
                .iter()
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            let [rec, x, y, z, r0, r1, r2, scale, colour, level] = <[i64; 10]>::try_from(v).ok()?;
            let bytes: Vec<u8> = (0..pose_hex.len() / 2)
                .filter_map(|i| u8::from_str_radix(pose_hex.get(i * 2..i * 2 + 2)?, 16).ok())
                .collect();
            Some(legaia_engine_core::world::ambient::SpriteArmSeed {
                record_off: rec as u32,
                pos: [x as i16, y as i16, z as i16],
                rot: [r0 as i16, r1 as i16, r2 as i16],
                scale: scale as u16,
                colour: colour as u32,
                level: level as u16,
                pose: bytes.as_chunks::<8>().0.to_vec(),
                shape,
                columns,
                cell,
            })
        })
        .collect()
}

/// The dance's displayed marker tiles as `LEGAIA_SEAT_DANCE_MARKERS`:
/// `class:cursor:timer:mesh` per script row a tile stands on, `;`-joined.
pub fn dance_markers_env(rows: &[Option<[i16; 3]>]) -> String {
    rows.iter()
        .enumerate()
        .filter_map(|(class, r)| r.map(|[c, t, m]| format!("{class}:{c}:{t}:{m}")))
        .collect::<Vec<_>>()
        .join(";")
}

/// The dance hall's animated props as `LEGAIA_SEAT_DANCE_PROPS`:
/// `clip:cursor:passes` per clip, `;`-joined - the RAM's cursor and how many
/// passes the displayed frame stands behind it.
pub fn dance_props_env(clips: &[(u8, i16)], passes: u16) -> String {
    clips
        .iter()
        .map(|(clip, cursor)| format!("{clip}:{cursor}:{passes}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`dance_props_env`]: `(clip, cursor, passes)`; malformed entries are
/// dropped.
pub fn dance_props_from_env(v: &str) -> Vec<(u8, i16, u16)> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            Some((
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
            ))
        })
        .collect()
}

/// Parse [`dance_markers_env`]: `(class, [cursor, timer, mesh])`; malformed
/// entries are dropped.
pub fn dance_markers_from_env(v: &str) -> Vec<(usize, [i16; 3])> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            Some((
                f.next()?.parse().ok()?,
                [
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                ],
            ))
        })
        .collect()
}

/// `retail_turning_parts` as `LEGAIA_SEAT_TURNING_PARTS`:
/// `record:r24:r26:r28` per part, `;`-joined, decimal.
pub fn turning_parts_env(s: &[legaia_engine_core::world::ambient::AmbientBankSeed]) -> String {
    s.iter()
        .map(|p| format!("{}:{}:{}:{}", p.record_off, p.rot[0], p.rot[1], p.rot[2]))
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`turning_parts_env`]; malformed entries are dropped.
pub fn turning_parts_from_env(v: &str) -> Vec<legaia_engine_core::world::ambient::AmbientBankSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            Some(legaia_engine_core::world::ambient::AmbientBankSeed {
                record_off: f.next()?.parse().ok()?,
                rot: [
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                ],
            })
        })
        .collect()
}

/// `retail_balloon` as `LEGAIA_SEAT_BALLOON`: `timer:total:link:text`, the
/// text in hex; `none` for a frame that drew no balloon.
pub fn balloon_env(b: Option<&legaia_engine_dialog::text_balloon::TextBalloon>) -> String {
    let Some(b) = b else {
        return "none".into();
    };
    let text: String = b.text.iter().map(|c| format!("{c:02x}")).collect();
    format!("{}:{}:{}:{text}", b.timer, b.total, u8::from(b.parent_link))
}

/// Parse [`balloon_env`]: `Some(None)` for `none`, `None` when malformed.
pub fn balloon_from_env(
    v: &str,
) -> Option<Option<legaia_engine_dialog::text_balloon::TextBalloon>> {
    let v = v.trim();
    if v == "none" {
        return Some(None);
    }
    let mut f = v.split(':');
    let timer: i16 = f.next()?.parse().ok()?;
    let total: i16 = f.next()?.parse().ok()?;
    let link = f.next()? == "1";
    let hex = f.next()?;
    let text = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(hex.get(i * 2..i * 2 + 2)?, 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    let mut b = legaia_engine_dialog::text_balloon::TextBalloon::spawn(&text);
    b.timer = timer;
    b.total = total;
    b.parent_link = link;
    Some(Some(b))
}

/// `retail_cell_fx` as `LEGAIA_SEAT_CLUT_FX`: `x,y,w,h,h,s,v,mode,white`
/// per part, `;`-separated.
pub fn cell_fx_env(fx: &[legaia_engine_field::clut_cell_fx::ClutCellFx]) -> String {
    fx.iter()
        .map(|f| {
            format!(
                "{},{},{},{},{},{},{},{},{}",
                f.rect.0, f.rect.1, f.rect.2, f.rect.3, f.h_add, f.s_add, f.v_add, f.mode, f.white
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Inverse of [`cell_fx_env`]; malformed entries are dropped.
pub fn cell_fx_from_env(s: &str) -> Vec<legaia_engine_field::clut_cell_fx::ClutCellFx> {
    s.split(';')
        .filter_map(|e| {
            let v: Vec<i32> = e.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            let [x, y, w, h, hh, ss, vv, mode, white] = <[i32; 9]>::try_from(v).ok()?;
            Some(legaia_engine_field::clut_cell_fx::ClutCellFx {
                rect: (x as u16, y as u16, w as u16, h as u16),
                h_add: hh as i16,
                s_add: ss as i16,
                v_add: vv as i16,
                mode: mode as i16,
                white: white as i16,
            })
        })
        .collect()
}

/// `LEGAIA_SEAT_CAMERA_BLOCK` for `play-window`: the block's 40 bytes from
/// `CAMERA_BLOCK`, hex.
pub fn camera_block_env(block: &legaia_engine_field::camera_zone::CameraZoneConfig) -> String {
    block
        .to_retail_block()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Inverse of [`camera_block_env`].
pub fn camera_block_from_env(
    s: &str,
) -> Option<legaia_engine_field::camera_zone::CameraZoneConfig> {
    let s = s.trim();
    if s.len() != 0x50 {
        return None;
    }
    let bytes = (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect::<Option<Vec<u8>>>()?;
    legaia_engine_field::camera_zone::CameraZoneConfig::from_retail_block(&bytes)
}

/// The field VM's script-counter slot table (`0x801C6460`, 256 signed
/// halfwords) as `LEGAIA_SEAT_SLOT_TABLE`: `slot:value` for each non-zero
/// slot, `,`-joined, or `-` when every slot reads zero. The child holds the
/// table each tick up to its capture, as the seed holds it through its
/// settle window, so a script timer does not run the warm-up as game time.
pub fn slot_table_env(table: &[i16; 256]) -> String {
    let s = table
        .iter()
        .enumerate()
        .filter(|(_, v)| **v != 0)
        .map(|(i, v)| format!("{i}:{v}"))
        .collect::<Vec<_>>()
        .join(",");
    if s.is_empty() { "-".to_string() } else { s }
}

/// Inverse of [`slot_table_env`]: unnamed slots read zero. `None` on a
/// malformed entry or a slot past the table.
pub fn slot_table_from_env(v: &str) -> Option<[i16; 256]> {
    let mut table = [0i16; 256];
    let v = v.trim();
    if v == "-" {
        return Some(table);
    }
    for e in v.split(',') {
        let (i, x) = e.split_once(':')?;
        let i: usize = i.trim().parse().ok()?;
        *table.get_mut(i)? = x.trim().parse().ok()?;
    }
    Some(table)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod morph_weight_seed_tests {
    use super::*;

    #[test]
    fn morph_weight_seeds_round_trip_the_environment_form() {
        let seeds = vec![
            MorphWeightSeed {
                up_rate: 68,
                down_rate: 68,
                weight: 3960,
                descending: true,
            },
            MorphWeightSeed {
                up_rate: 34,
                down_rate: 40,
                weight: 0,
                descending: false,
            },
        ];
        assert_eq!(morph_weights_from_env(&morph_weights_env(&seeds)), seeds);
        assert!(morph_weights_from_env("").is_empty());
        let bobs = [FloorBobSeed {
            rung: 7,
            pos: -14189736,
            vel: -29669,
            accel: 444,
            target: -14680064,
        }];
        assert_eq!(floor_bobs_from_env(&floor_bobs_env(&bobs)), bobs);
        assert!(floor_bobs_from_env("").is_empty());
        let ladder: [i16; 16] = std::array::from_fn(|k| k as i16 * -64);
        assert_eq!(
            floor_ladder_from_env(&floor_ladder_env(&ladder)),
            Some(ladder)
        );
        assert_eq!(floor_ladder_from_env("1:2"), None);
        let w = [-7, -9, 11, 21];
        assert_eq!(view_window_from_env(&view_window_env(&w)), Some(w));
        assert_eq!(view_window_from_env("1:2:3"), None);
        let window = vec![WindowActorSeed {
            descriptor: 104,
            x: 11712,
            y: -224,
            z: 11072,
        }];
        assert_eq!(window_actors_from_env(&window_actors_env(&window)), window);
        assert!(window_actors_from_env("").is_empty());
    }

    #[test]
    fn attached_light_seeds_round_trip_the_environment_form() {
        let light = legaia_engine_core::world::AttachedLightSeed {
            flat: 9,
            offset_y: -353,
            half_extent: (644, 858),
            color_a: 0xD6C2AB,
            color_b: 0,
            abr: 1,
            script: vec![
                2, 0x78, 0, 0, 3, 0, 4, 0xF0, 0xDC, 0xB4, 0, 0, 0, 0xC2, 1, 1,
            ],
            cursor: 17,
            frame: 80,
            from_extent: (768, 1024),
            from_y: -450,
            from_a: [0xF0, 0xDC, 0xB4],
            from_b: [0, 0, 0],
            rewind: 4,
        };
        let mut player = light.clone();
        player.flat = legaia_engine_core::world::AttachedLightSeed::PLAYER;
        player.script.clear();
        let lights = vec![light, player];
        assert_eq!(lights_from_env(&lights_env(&lights)), lights);
        assert!(lights_from_env("").is_empty());
    }

    #[test]
    fn slot_tables_round_trip_the_environment_form() {
        let mut table = [0i16; 256];
        assert_eq!(slot_table_env(&table), "-");
        assert_eq!(slot_table_from_env("-"), Some(table));
        table[1] = 30;
        table[255] = -100;
        assert_eq!(slot_table_env(&table), "1:30,255:-100");
        assert_eq!(slot_table_from_env(&slot_table_env(&table)), Some(table));
        assert_eq!(slot_table_from_env("256:1"), None);
        assert_eq!(slot_table_from_env("1"), None);
    }
}

#[cfg(test)]
mod tilt_env_tests {
    use super::{tilts_env, tilts_from_env};

    #[test]
    fn tilts_round_trip_through_the_env() {
        let t = vec![(9, 0, 0), (11, 1894, -20)];
        assert_eq!(tilts_env(&t), "9:0:0,11:1894:-20");
        assert_eq!(tilts_from_env(&tilts_env(&t)), t);
        assert_eq!(tilts_from_env("9:0,x:1:2,4:5:6"), vec![(4, 5, 6)]);
    }

    #[test]
    fn looks_round_trip_through_the_env() {
        let l = vec![(9, 2, [0, 0, 0]), (11, 0, [193, -20, 7])];
        assert_eq!(super::looks_env(&l), "9:2:0:0:0,11:0:193:-20:7");
        assert_eq!(super::looks_from_env(&super::looks_env(&l)), l);
        assert_eq!(
            super::looks_from_env("9:2:0:0,4:5:6:7:8"),
            vec![(4, 5, [6, 7, 8])]
        );
    }
}

/// Whole ambient parts (`retail_stashed_whole_parts`) as
/// `LEGAIA_DIAG_RETURN_PARTS`: `record:w0,w1,..` per part, `;`-separated.
pub fn whole_parts_env(s: &[legaia_engine_core::world::ambient::AmbientPartSeed]) -> String {
    let row = |p: &legaia_engine_core::world::ambient::AmbientPartSeed| {
        let words: Vec<String> = p.words.iter().map(u16::to_string).collect();
        format!("{}:{}", p.record_off, words.join(","))
    };
    s.iter().map(row).collect::<Vec<_>>().join(";")
}

/// Parse [`whole_parts_env`]; malformed entries are dropped.
pub fn whole_parts_from_env(v: &str) -> Vec<legaia_engine_core::world::ambient::AmbientPartSeed> {
    v.split(';')
        .filter_map(|e| {
            let (record, words) = e.trim().split_once(':')?;
            Some(legaia_engine_core::world::ambient::AmbientPartSeed {
                record_off: record.parse().ok()?,
                words: words
                    .split(',')
                    .map(|w| w.parse().ok())
                    .collect::<Option<_>>()?,
            })
        })
        .collect()
}

/// Posed parts' blocks (`retail_stashed_whole_parts`) as
/// `LEGAIA_DIAG_RETURN_PART_KEYFRAMES`: `record:cursor:l0,..,l3:f0,..` per
/// part, `;`-separated, twelve words a frame.
pub fn part_keyframes_env(s: &[legaia_engine_core::world::ambient::AmbientKeyframeSeed]) -> String {
    let row = |p: &legaia_engine_core::world::ambient::AmbientKeyframeSeed| {
        let latch: Vec<String> = p.latch.iter().map(u16::to_string).collect();
        let frames: Vec<String> = p.frames.iter().flatten().map(i16::to_string).collect();
        format!(
            "{}:{}:{}:{}",
            p.record_off,
            p.cursor,
            latch.join(","),
            frames.join(",")
        )
    };
    s.iter().map(row).collect::<Vec<_>>().join(";")
}

/// Parse [`part_keyframes_env`]; malformed entries are dropped.
pub fn part_keyframes_from_env(
    v: &str,
) -> Vec<legaia_engine_core::world::ambient::AmbientKeyframeSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            let mut seed = legaia_engine_core::world::ambient::AmbientKeyframeSeed {
                record_off: f.next()?.parse().ok()?,
                cursor: f.next()?.parse().ok()?,
                ..Default::default()
            };
            let latch: Option<Vec<u16>> = f.next()?.split(',').map(|w| w.parse().ok()).collect();
            seed.latch = latch?.try_into().ok()?;
            let words: Option<Vec<i16>> = f.next()?.split(',').map(|w| w.parse().ok()).collect();
            seed.frames = words?.as_chunks().0.to_vec();
            Some(seed)
        })
        .collect()
}

/// Ambient move-VM seeds (`retail_stashed_part_vm`) as
/// `LEGAIA_DIAG_RETURN_PART_VM`: `record:pc:wait:l0:l1:l2:l3:5c:x:y:z` per
/// part, then for a mode-3 cycler `:h:s:v:dh:ds:dv:white:dwhite:gate:mode`,
/// `;`-joined, decimal.
pub fn part_vm_env(s: &[legaia_engine_core::world::ambient::AmbientVmSeed]) -> String {
    s.iter()
        .map(|p| {
            let mut e = format!(
                "{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
                p.record_off,
                p.pc,
                p.wait_timer,
                p.loops[0],
                p.loops[1],
                p.loops[2],
                p.loops[3],
                p.field_5c,
                p.pos[0],
                p.pos[1],
                p.pos[2]
            );
            if let Some(c) = p.cell {
                e += &format!(
                    ":{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
                    c.adds[0],
                    c.adds[1],
                    c.adds[2],
                    c.rates[0],
                    c.rates[1],
                    c.rates[2],
                    c.white[0],
                    c.white[1],
                    c.gate,
                    c.mode
                );
            }
            e
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`part_vm_env`]; malformed entries are dropped.
pub fn part_vm_from_env(v: &str) -> Vec<legaia_engine_core::world::ambient::AmbientVmSeed> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            let mut seed = legaia_engine_core::world::ambient::AmbientVmSeed {
                record_off: f.next()?.parse().ok()?,
                pc: f.next()?.parse().ok()?,
                wait_timer: f.next()?.parse().ok()?,
                loops: [
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                ],
                field_5c: f.next()?.parse().ok()?,
                pos: [
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                    f.next()?.parse().ok()?,
                ],
                cell: None,
                scroll_countdown: None,
            };
            let rest: Vec<&str> = f.collect();
            if !rest.is_empty() {
                let n = |i: usize| rest.get(i).and_then(|w| w.parse::<i16>().ok());
                seed.cell = Some(legaia_engine_core::world::ambient::AmbientCellSeed {
                    adds: [n(0)?, n(1)?, n(2)?],
                    rates: [n(3)?, n(4)?, n(5)?],
                    white: [n(6)?, n(7)?],
                    gate: n(8)?,
                    mode: rest.get(9)?.parse().ok()?,
                });
            }
            Some(seed)
        })
        .collect()
}

/// One placement of a parked field: its stream seat, world X / Z and
/// retail-space heading.
pub type StreamRow = (legaia_engine_core::world::AmbientStreamSeat, i16, i16, u16);

/// Parked placements (`retail_stashed_streams`) as
/// `LEGAIA_DIAG_RETURN_STREAMS`:
/// `flat:selector:pc:cursor:dir:phase:move:anim:x:z:heading` per placement,
/// `;`-joined, decimal, in actor-list order.
pub fn streams_env(rows: &[StreamRow]) -> String {
    rows.iter()
        .map(|(s, x, z, heading)| {
            format!(
                "{}:{}:{}:{}:{}:{}:{}:{}:{x}:{z}:{heading}",
                s.flat,
                s.selector,
                s.pc,
                s.cursor,
                s.wander_dir,
                s.wander_phase,
                s.default_move[0],
                s.default_move[1]
            )
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// Parse [`streams_env`]; malformed entries are dropped.
pub fn streams_from_env(v: &str) -> Vec<StreamRow> {
    v.split(';')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            let seat = legaia_engine_core::world::AmbientStreamSeat {
                flat: f.next()?.parse().ok()?,
                selector: f.next()?.parse().ok()?,
                pc: f.next()?.parse().ok()?,
                cursor: f.next()?.parse().ok()?,
                wander_dir: f.next()?.parse().ok()?,
                wander_phase: f.next()?.parse().ok()?,
                default_move: [f.next()?.parse().ok()?, f.next()?.parse().ok()?],
            };
            Some((
                seat,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
                f.next()?.parse().ok()?,
            ))
        })
        .collect()
}

#[cfg(test)]
mod part_vm_env_tests {
    use super::*;

    #[test]
    fn streams_env_round_trips() {
        let seat = legaia_engine_core::world::AmbientStreamSeat {
            flat: 44,
            selector: 0x462,
            pc: 38,
            cursor: 4,
            wander_dir: 6,
            wander_phase: 3,
            default_move: [0x8C, 0x8C],
        };
        let rows = vec![(seat, 16320, -64, 0xFC00)];
        assert_eq!(streams_from_env(&streams_env(&rows)), rows);
        assert!(streams_from_env("44:1:2").is_empty());
    }
    use legaia_engine_core::world::ambient::{AmbientCellSeed, AmbientVmSeed};

    #[test]
    fn whole_parts_and_keyframes_env_round_trip() {
        use legaia_engine_core::world::ambient::{AmbientKeyframeSeed, AmbientPartSeed};
        let parts = vec![AmbientPartSeed {
            record_off: 0x8014_C000,
            words: vec![0, 1, 0xFFFF],
        }];
        assert_eq!(whole_parts_from_env(&whole_parts_env(&parts)), parts);
        assert!(whole_parts_from_env("7:1,x").is_empty());
        let posed = vec![AmbientKeyframeSeed {
            record_off: 0x8014_C000,
            cursor: -3,
            latch: [1, 2, 3, 0xFFFF],
            frames: vec![[-5; 12], [7; 12]],
        }];
        assert_eq!(part_keyframes_from_env(&part_keyframes_env(&posed)), posed);
        assert!(part_keyframes_from_env("7:1:2,3:4").is_empty());
    }

    #[test]
    fn part_vm_env_round_trips_with_and_without_a_cycler() {
        let seeds = vec![
            AmbientVmSeed {
                record_off: 0x8014_C33E,
                pc: 31,
                wait_timer: 40,
                loops: [1, 2, 3, 4],
                field_5c: -1,
                pos: [10, -20, 30],
                cell: None,
                scroll_countdown: None,
            },
            AmbientVmSeed {
                record_off: 0xCE4,
                pc: 29,
                wait_timer: 56,
                loops: [0; 4],
                field_5c: 0,
                pos: [0; 3],
                cell: Some(AmbientCellSeed {
                    adds: [0, 0, -120],
                    rates: [0, 0, 8],
                    white: [0, 0],
                    gate: 332,
                    mode: 0,
                }),
                scroll_countdown: None,
            },
        ];
        assert_eq!(part_vm_from_env(&part_vm_env(&seeds)), seeds);
    }
}
