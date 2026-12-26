//! The scene shaders built once per picture mode.
//!
//! The mesh shaders hold three pictures behind one uniform (`psx_params.z`):
//! the clean one every player starts with, the console's (PSX mode), and the
//! PCSX-Redux walk PSX mode can be scored with. One frame draws one of them,
//! and the last is most of the code. A driver compiles all of it for every
//! pipeline (five to eight seconds each from nothing on a desktop NVIDIA one)
//! and the graphics card then steps round it on every vertex and pixel.
//!
//! So a pipeline of the scene passes is declared once per [`Look`], over a
//! source with that look's `psx_params.z` written in as a constant
//! ([`look_source`]), and a frame draws with the look it is in
//! ([`Renderer::look`]). The instrument keeps the source as written.

use super::*;

/// Which picture a frame of the scene passes is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Look {
    /// PSX mode off: `psx_params.z` and `.w` are `0`.
    Clean,
    /// PSX mode: `psx_params.z` is `1`, or `2` on the native target.
    Console,
    /// PSX mode under [`PsxTexelRule::PcsxRedux`]: `psx_params.z` is `3`.
    Instrument,
}

impl Look {
    pub(crate) const ALL: [Look; 3] = [Look::Clean, Look::Console, Look::Instrument];

    /// The look of a frame whose `psx_params.z` is `snap`.
    pub(crate) fn of_snap(snap: f32) -> Look {
        match snap {
            z if z > 2.5 => Look::Instrument,
            z if z >= 0.5 => Look::Console,
            _ => Look::Clean,
        }
    }

    pub(crate) fn from_u8(n: u8) -> Look {
        Look::ALL[usize::from(n).min(2)]
    }
}

/// One thing per [`Look`].
pub(crate) struct PerLook<T>([T; 3]);

impl<T> PerLook<T> {
    /// `declare` run for each look, its pipelines marked as that look's.
    pub(super) fn declare(
        pipes: &mut Pipes,
        mut declare: impl FnMut(&mut Pipes, Look) -> T,
    ) -> Self {
        let all = Look::ALL.map(|look| {
            pipes.set_look(Some(look));
            declare(pipes, look)
        });
        pipes.set_look(None);
        PerLook(all)
    }
}

impl<T> PerLook<T> {
    pub(crate) fn get(&self, look: Look) -> &T {
        &self.0[look as usize]
    }
}

/// `src` as `look` alone runs it: the reads of `psx_params.z` (and, in the
/// clean picture, of what only the other two set) replaced by their constants,
/// so the compiler drops the rest.
///
/// `LEGAIA_DIAG_SHADER_LOOKS=0` keeps every source whole: the other side of a
/// comparison of pictures, build times or frame times.
pub(crate) fn look_source(src: String, look: Look) -> String {
    if std::env::var_os("LEGAIA_DIAG_SHADER_LOOKS").is_some_and(|v| v == "0") {
        return src;
    }
    match look {
        Look::Clean => src
            .replace("u.psx_params.z", "0.0")
            .replace("u.psx_params.w", "0.0")
            // The vertex stage hands no corners over (`prim_corner_stage`).
            .replace("in.prim_n", "0u"),
        // Both of the console's values, told apart by the uniform still.
        Look::Console => src.replace("u.psx_params.z", "select(1.0, 2.0, u.psx_params.z > 1.5)"),
        Look::Instrument => src,
    }
}

impl Renderer {
    /// The look the frame's scene passes draw in.
    pub(super) fn look(&self) -> Look {
        Look::of_snap(self.psx_snap_params().0)
    }

    /// Have the warm-up build the current look's pipelines ahead of the
    /// others' ([`pipes::PipeKeeper::prefer`]).
    pub(super) fn prefer_look(&self) {
        self.pipe_keeper.prefer(self.look());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources() -> Vec<(&'static str, String)> {
        vec![
            (
                "scene vram mesh",
                compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
            ),
            (
                "scene colour mesh",
                compose_scene_lit_shader(COLOR_MESH_SHADER_SRC),
            ),
            ("ssao prepass (vram)", ssao::prepass_vram_source()),
            ("ssao prepass (colour)", ssao::prepass_color_source()),
            ("stage key (vram)", stage_links::key_vram_source()),
            ("stage key (colour)", stage_links::key_color_source()),
            ("stage effect", stage_links::fx_source()),
        ]
    }

    #[test]
    fn every_look_of_every_scene_source_validates() {
        use wgpu::naga;
        for (label, src) in sources() {
            for look in Look::ALL {
                let s = look_source(src.clone(), look);
                let module = naga::front::wgsl::parse_str(&s)
                    .unwrap_or_else(|e| panic!("{label} {look:?}: {}", e.emit_to_string(&s)));
                naga::valid::Validator::new(
                    naga::valid::ValidationFlags::all(),
                    naga::valid::Capabilities::all(),
                )
                .validate(&module)
                .unwrap_or_else(|e| panic!("{label} {look:?}: {e:?}"));
            }
        }
    }

    /// A source reads the mode only through the names [`look_source`] knows:
    /// a swizzle or an alias of `psx_params` would leave a look half built.
    #[test]
    fn the_mode_is_read_through_its_own_lanes_only() {
        for (label, src) in sources() {
            for (at, _) in src.match_indices("u.psx_params") {
                let rest = &src[at + "u.psx_params".len()..];
                let lane: String = rest[1..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                assert!(
                    rest.starts_with('.') && ["x", "y", "z", "w", "xy"].contains(&lane.as_str()),
                    "{label}: u.psx_params{}",
                    &rest[..rest.len().min(12)]
                );
            }
        }
    }

    /// Every platform builds the shaders per look. The Android build once
    /// shared the whole source: an Adreno 830's compiler gives that vertex
    /// stage back with corners' colours lost, a fight's shadows first.
    #[test]
    fn no_platform_leaves_the_looks_out() {
        for (file, src) in [
            ("look.rs", include_str!("look.rs")),
            ("stage_links.rs", include_str!("stage_links.rs")),
            ("ssao.rs", include_str!("ssao.rs")),
            ("construct/scene.rs", include_str!("construct/scene.rs")),
        ] {
            let shipped = src.split("#[cfg(test)]").next().unwrap_or(src);
            assert!(!shipped.contains("target_os"), "{file} asks the platform");
        }
    }

    /// The clean picture is built with none of the mode's reads left, so the
    /// compiler can drop what only the other two run.
    #[test]
    fn the_clean_look_reads_no_mode() {
        for (label, src) in sources() {
            let s = look_source(src, Look::Clean);
            for lane in ["u.psx_params.z", "u.psx_params.w", "in.prim_n"] {
                assert!(!s.contains(lane), "{label}: {lane}");
            }
        }
    }

    #[test]
    fn a_frame_s_look_follows_its_snap_word() {
        assert_eq!(Look::of_snap(0.0), Look::Clean);
        assert_eq!(Look::of_snap(1.0), Look::Console);
        assert_eq!(Look::of_snap(2.0), Look::Console);
        assert_eq!(Look::of_snap(3.0), Look::Instrument);
        for l in Look::ALL {
            assert_eq!(Look::from_u8(l as u8), l);
        }
    }
}
