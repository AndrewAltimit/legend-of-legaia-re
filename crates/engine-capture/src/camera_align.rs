//! The battle camera's tween at the capture instant, in its environment
//! form (`LEGAIA_BATTLE_CAM_ALIGN`).

/// `RetailBattle::cam_tween` as the image child's `LEGAIA_BATTLE_CAM_ALIGN`:
/// eighteen comma-separated numbers, the live pose then the endpoints, each
/// `pitch, yaw, tr.x, tr.y, tr.z, focus.x, focus.y, focus.z, roll` (the roll
/// global `0x8007B794`, which only PROT 0928's sweep stores).
pub fn cam_align_to_env(
    tween: &(
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_camera::projection::BattleCamPose,
    ),
) -> String {
    [tween.0, tween.1]
        .iter()
        .flat_map(|p| {
            [p.pitch, p.yaw]
                .into_iter()
                .chain(p.tr)
                .chain(p.focus)
                .chain([p.roll])
                .collect::<Vec<_>>()
        })
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Parse [`cam_align_to_env`]'s string back; `None` on any malformed field.
pub fn cam_align_from_env(
    v: &str,
) -> Option<(
    legaia_engine_camera::projection::BattleCamPose,
    legaia_engine_camera::projection::BattleCamPose,
)> {
    use legaia_engine_camera::projection::BattleCamPose;
    let n: Vec<f32> = v
        .split(',')
        .map(|f| f.trim().parse().ok())
        .collect::<Option<_>>()?;
    // Nine fields a pose with its roll, eight without (no roll).
    let w = match n.len() {
        18 => 9,
        16 => 8,
        _ => return None,
    };
    let pose = |o: usize| BattleCamPose {
        pitch: n[o],
        yaw: n[o + 1],
        tr: [n[o + 2], n[o + 3], n[o + 4]],
        focus: [n[o + 5], n[o + 6], n[o + 7]],
        roll: if w == 9 { n[o + 8] } else { 0.0 },
    };
    Some((pose(0), pose(w)))
}

/// One pose as nine comma-separated numbers (`pitch, yaw, tr.x, tr.y,
/// tr.z, focus.x, focus.y, focus.z, roll`) - the gate-tick framing a
/// display-lag retake carries (`LEGAIA_BATTLE_CAM_GATE_TARGET`).
pub fn cam_pose_to_env(p: &legaia_engine_camera::projection::BattleCamPose) -> String {
    [p.pitch, p.yaw]
        .into_iter()
        .chain(p.tr)
        .chain(p.focus)
        .chain([p.roll])
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// Parse [`cam_pose_to_env`]'s string back; `None` on any malformed field.
/// The ninth field, the roll, is optional (an eight-field pose stands on no
/// roll).
pub fn cam_pose_from_env(v: &str) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    let n: Vec<f32> = v
        .split(',')
        .map(|f| f.trim().parse().ok())
        .collect::<Option<_>>()?;
    matches!(n.len(), 8 | 9).then(|| legaia_engine_camera::projection::BattleCamPose {
        pitch: n[0],
        yaw: n[1],
        tr: [n[2], n[3], n[4]],
        focus: [n[5], n[6], n[7]],
        roll: n.get(8).copied().unwrap_or(0.0),
    })
}

#[cfg(test)]
mod tests;

/// Largest gate residual (12-bit angle units) at which an angle's forward
/// replay is trusted to pick its walk-back root ([`pick_displayed_roots`]).
pub const ROOT_PICK_GATE_TOLERANCE: f32 = 8.0;
/// Farthest the forward replay may land from the nearer of the two roots
/// for its word to count: a replay that walked other passes names neither.
pub const ROOT_PICK_LANDING_TOLERANCE: f32 = 4.0;

/// Pick, for the pitch and the yaw, between the displayed pose's two exact
/// walk-back roots (`low`, the walk's own, and `high`, the oldest pass's
/// upper root: `legaia-parity`'s `displayed_cam_live_alt`) the one the
/// engine's own forward replay of the same passes lands on: the pose the
/// replay stood on that many passes before its gate (`own_back`), carried by
/// the gap between retail's RAM pose and the replay's at the gate
/// (`ram - own_gate`). An angle takes `high` only where that gate gap is
/// within [`ROOT_PICK_GATE_TOLERANCE`], the carried pose lands within
/// [`ROOT_PICK_LANDING_TOLERANCE`] of one root and at least a unit nearer
/// `high` than `low`. The eye and the focus keep `low`: their roots part by
/// a unit or two, and picked on the replay they read lower on two of the
/// magic-band stills that carry a second root and higher on none. A harness
/// seat.
pub fn pick_displayed_roots(
    low: legaia_engine_camera::projection::BattleCamPose,
    high: legaia_engine_camera::projection::BattleCamPose,
    own_back: legaia_engine_camera::projection::BattleCamPose,
    own_gate: legaia_engine_camera::projection::BattleCamPose,
    ram: legaia_engine_camera::projection::BattleCamPose,
) -> legaia_engine_camera::projection::BattleCamPose {
    let diff = |a: f32, b: f32| (a - b + 2048.0).rem_euclid(4096.0) - 2048.0;
    let pick = |l: f32, h: f32, b: f32, g: f32, r: f32| {
        if diff(l, h) == 0.0 {
            return l;
        }
        let residual = diff(r, g);
        if residual.abs() > ROOT_PICK_GATE_TOLERANCE {
            return l;
        }
        let fwd = b + residual;
        let (dl, dh) = (diff(l, fwd).abs(), diff(h, fwd).abs());
        if dl.min(dh) <= ROOT_PICK_LANDING_TOLERANCE && dh + 1.0 < dl {
            h
        } else {
            l
        }
    };
    let mut out = low;
    out.pitch = pick(
        low.pitch,
        high.pitch,
        own_back.pitch,
        own_gate.pitch,
        ram.pitch,
    );
    out.yaw = pick(low.yaw, high.yaw, own_back.yaw, own_gate.yaw, ram.yaw);
    out
}

/// Of a walk-in capture's displayed-pose candidates (one per style arm 0 may
/// have rolled, `legaia-parity`'s `walk_entry_poses`), the one nearest the
/// replay's own pose on the same tick, by its pitch and yaw. The styles part
/// those by a half turn or `0x80` of pitch, so the replay, which set out from
/// retail's cast start, names the style even where it lands a few units off.
/// `None` for no candidates. A harness seat.
pub fn pick_walk_entry(
    candidates: &[legaia_engine_camera::projection::BattleCamPose],
    own: legaia_engine_camera::projection::BattleCamPose,
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    let diff = |a: f32, b: f32| ((a - b + 2048.0).rem_euclid(4096.0) - 2048.0).abs();
    candidates.iter().copied().min_by(|a, b| {
        let d = |p: &legaia_engine_camera::projection::BattleCamPose| {
            diff(p.pitch, own.pitch) + diff(p.yaw, own.yaw)
        };
        d(a).total_cmp(&d(b))
    })
}

#[cfg(test)]
mod root_pick_tests {
    use super::*;
    use legaia_engine_camera::projection::BattleCamPose;

    fn pose(pitch: f32, yaw: f32, try_: f32, trz: f32, fz: f32) -> BattleCamPose {
        BattleCamPose {
            pitch,
            yaw,
            tr: [0.0, try_, trz],
            focus: [488.0, 0.0, fz],
            roll: 0.0,
        }
    }

    /// `battle_rugi_caruban_2_fire_breath_mid_cast`: the roots are yaw
    /// `3562` / `3565`, pitch `22` / `19` (the eye and focus keep the walk's
    /// own); the replay's gate stood at `(57, 3498)` against the RAM's `(55,
    /// 3493)` and two passes back at `(24, 3570)`. Only the yaw takes the
    /// upper root.
    #[test]
    fn each_angle_takes_the_root_its_forward_replay_lands_on() {
        let low = pose(22.0, 3562.0, 1191.0, 5246.0, 473.0);
        let high = pose(19.0, 3565.0, 1194.0, 5243.0, 470.0);
        let back = pose(24.0, 3570.0, 1186.0, 5266.0, 484.0);
        let gate = pose(57.0, 3498.0, 1063.0, 5926.0, 511.0);
        let ram = pose(55.0, 3493.0, 1065.0, 5921.0, 506.0);
        let p = pick_displayed_roots(low, high, back, gate, ram);
        assert_eq!(p, pose(22.0, 3565.0, 1191.0, 5246.0, 473.0));
        // A replay far off retail's gate keeps the walk's own root, and so
        // does one that lands on neither root (`battle_jou_orb_v3_grand_beam`:
        // yaw roots `47` / `44`, the replay carried to `68`).
        let far = pose(57.0, 3400.0, 1063.0, 5926.0, 511.0);
        assert_eq!(pick_displayed_roots(low, high, back, far, ram).yaw, 3562.0);
        let astray = pose(24.0, 3590.0, 1186.0, 5266.0, 484.0);
        assert_eq!(
            pick_displayed_roots(low, high, astray, gate, ram).yaw,
            3562.0
        );
    }

    /// `battle_tunnelc_xain_bloody_horns_2_mid_cast`: the replay stood on
    /// pitch `16`, yaw `3095`, and of the four styles' walk backs the tilted
    /// even one (`12`, `3105`) is nearest; the plain even one (`40`, `3105`)
    /// parts on the pitch, the odd ones by a half turn.
    #[test]
    fn a_walk_entry_takes_the_style_its_replay_lands_nearest() {
        let c = [
            pose(40.0, 3105.0, 1198.0, 5030.0, 154.0),
            pose(40.0, 2688.0, 1198.0, 5030.0, 154.0),
            pose(12.0, 3105.0, 1250.0, 5030.0, 154.0),
            pose(12.0, 2688.0, 1250.0, 5030.0, 154.0),
        ];
        let own = pose(16.0, 3095.0, 1242.0, 5030.0, 140.0);
        assert_eq!(pick_walk_entry(&c, own), Some(c[2]));
        assert_eq!(pick_walk_entry(&[], own), None);
    }
}

/// `LEGAIA_BATTLE_CAM_OPEN_WORDS`: the eye and focus words of a displayed pose
/// the RAM leaves a few values, `component:v|v|v` joined with `,` (the tween
/// table's order, `3..=5` the eye trio and `6..=8` the focus, stored negated).
pub fn open_words_to_env(words: &[(usize, Vec<i32>)]) -> String {
    words
        .iter()
        .map(|(k, v)| {
            let v: Vec<String> = v.iter().map(i32::to_string).collect();
            format!("{k}:{}", v.join("|"))
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// The inverse of [`open_words_to_env`]; malformed entries are skipped.
pub fn open_words_from_env(v: &str) -> Vec<(usize, Vec<i32>)> {
    v.split(',')
        .filter_map(|e| {
            let (k, v) = e.trim().split_once(':')?;
            let k = k.parse().ok().filter(|k| (3..9).contains(k))?;
            Some((k, v.split('|').filter_map(|t| t.parse().ok()).collect()))
        })
        .collect()
}

/// `shown` with each open word on the value the replay's own walk held last
/// before it landed on the shot's endpoint `end`, where the RAM admits it.
/// Both walks close on one endpoint from the same framings at the same steps,
/// so their last steps agree where their clocks do not
/// (`battle_balden_devil_pump_multi_cutter_mid_cast`'s focus z, `511..=513`:
/// the replay's walk reads `.., 516, 513, 510`, and the screen stood on `513`).
pub fn pick_open_words(
    mut shown: legaia_engine_camera::projection::BattleCamPose,
    end: legaia_engine_camera::projection::BattleCamPose,
    history: &[legaia_engine_camera::projection::BattleCamPose],
    open: &[(usize, Vec<i32>)],
) -> legaia_engine_camera::projection::BattleCamPose {
    let word = |p: &legaia_engine_camera::projection::BattleCamPose, k: usize| -> i32 {
        if k < 6 {
            p.tr[k - 3] as i32
        } else {
            -p.focus[k - 6] as i32
        }
    };
    for (k, values) in open {
        let Some(v) = history
            .iter()
            .rev()
            .map(|p| word(p, *k))
            .find(|&v| v != word(&end, *k))
            .filter(|v| values.contains(v))
        else {
            continue;
        };
        if *k < 6 {
            shown.tr[k - 3] = v as f32;
        } else {
            shown.focus[k - 6] = -v as f32;
        }
    }
    shown
}

#[cfg(test)]
mod open_word_tests {
    use super::*;
    use legaia_engine_camera::projection::BattleCamPose;

    fn pose(fz: f32) -> BattleCamPose {
        BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            tr: [0.0; 3],
            focus: [0.0, 0.0, fz],
            roll: 0.0,
        }
    }

    #[test]
    fn the_replays_last_step_names_an_open_word() {
        let open = vec![(8, vec![511, 512, 513])];
        assert_eq!(open_words_from_env(&open_words_to_env(&open)), open);
        let walk = [pose(-516.0), pose(-513.0), pose(-510.0), pose(-510.0)];
        let p = pick_open_words(pose(-511.0), pose(-510.0), &walk, &open);
        assert_eq!(p.focus[2], -513.0);
        // A replay whose last step is not one the RAM admits names nothing.
        let walk = [pose(-518.0), pose(-510.0)];
        let p = pick_open_words(pose(-511.0), pose(-510.0), &walk, &open);
        assert_eq!(p.focus[2], -511.0);
    }
}
