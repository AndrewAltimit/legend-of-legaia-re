//! The play page's **enhanced lighting** - the browser twin of the native
//! window's `I` / `F8` lighting, fed from the same engine-side source of
//! truth (`legaia_render_kernels::scene_lighting`).
//!
//! # This is NOT retail
//!
//! Retail field rendering has no light source; the faithful render is the
//! baked `texel * colour / 128` shading, and with the enhancement off the
//! page's shaders return it untouched. Everything here is presentation.
//!
//! # What is shared, what is per host
//!
//! * The derivation rules - which prims glow ([`scene_lighting`]'s blend +
//!   curated rules), how samples cluster into lights, the nearest-to-player
//!   pick, the glow sprites - are the one kernel both hosts call.
//! * The mood a frame is lit under is [`TimeOfDay::mood`] over the persisted
//!   [`OptionsState::lighting_time_of_day`] on both hosts.
//! * The input draw list is each host's own scene assembly: here the
//!   `.MAP` placement + terrain draws of [`crate::play::FieldRender`] (the
//!   shared `field_env` resolution) and the MAN actor catalog
//!   ([`crate::field_actors`]), instanced through the same
//!   [`scene_lighting::placement_model`] / live-anchor kernels.
//!
//! The point lights' shadow maps are GPU work over each host's own draw
//! list: the page renders them in `site/js/webgl-tmd.js`
//! (`_renderLightShadows`) from the light positions this packet carries (see
//! `docs/tooling/host-drift.md`).
//!
//! [`OptionsState::lighting_time_of_day`]: legaia_engine_menus::options::OptionsState::lighting_time_of_day

use crate::runtime::LegaiaRuntime;
use legaia_engine_mode::mode::SceneMode;
use legaia_render_kernels::scene_lighting::{self as sl, PropLights, ScenePointLight, TimeOfDay};
use wasm_bindgen::prelude::*;

/// The scene's derived lights, built once per scene entry.
#[derive(Default)]
pub(crate) struct SceneLightCache {
    /// The scene the cache was derived for.
    pub scene: String,
    /// The actors' live models the prop sets were derived under
    /// (`FieldActors::live_models`).
    pub models: Vec<i32>,
    /// The static (`.MAP` placement + terrain) lights, world space.
    pub statics: Vec<ScenePointLight>,
    /// The MAN actor props' light sets at their spawn anchors.
    pub props: Vec<PropLights>,
}

/// A mesh's emitter samples by `(res_tmd, clip)`, object space.
pub(crate) type MeshEmitters = std::collections::HashMap<(usize, u8), Vec<sl::EmitterSample>>;

/// Tag a built env mesh's emissive prims (TSB bit 13, the native window's
/// env-mesh rule; the shaders read them only while enhanced lighting is on)
/// and collect its emitter samples.
pub(crate) fn tagged_emitters(
    rtmd: &legaia_engine_scene::scene_resources::ResolvedTmd,
    mesh: &mut legaia_tmd::mesh::VramMesh,
    flat: &[u8],
    vram: &psx_tim::Vram,
) -> Vec<sl::EmitterSample> {
    let hit = sl::tag_emissive_hybrid(&rtmd.raw, mesh, flat, vram);
    let mut em = sl::hybrid_mesh_emitters(
        &mesh.positions,
        &mesh.cba_tsb,
        &mesh.colors,
        flat,
        &mesh.indices,
        Some((vram, &mesh.uvs)),
    );
    if let Some(h) = hit {
        em.push(sl::curated_mesh_sample(&h));
    }
    em
}

impl LegaiaRuntime {
    fn scene_name(&self) -> String {
        self.scene_host
            .host()
            .and_then(|h| h.scene.as_ref())
            .map(|s| s.name.clone())
            .unwrap_or_default()
    }

    /// The mood this frame is lit under
    /// (`legaia_engine_screens::field_frame::lighting_mood`, the native
    /// redraw's answer too).
    pub(crate) fn lighting_mood(&self) -> sl::LightingMood {
        legaia_engine_screens::field_frame::lighting_mood(
            self.scene_host.host(),
            &self.options_state.lighting_time_of_day,
        )
    }

    /// Derive the static + prop light sets once per scene, and the prop sets
    /// again when a script re-binds an actor to another model: the native
    /// window re-derives them on that re-upload, and a stale set left the
    /// page without the lights of props a cutscene re-binds (`uru` `P2[30]`'s
    /// ring of eight, slots 7 to 14).
    fn ensure_scene_lights(&mut self) {
        let name = self.scene_name();
        let models = self
            .scene_host
            .host()
            .map(|h| self.actors.live_models(h))
            .unwrap_or_default();
        if let Some(c) = self.scene_lights.as_mut()
            && c.scene == name
        {
            if c.models == models {
                return;
            }
            c.models = models;
            if let Some(host) = self.scene_host.host() {
                let banks = crate::field_actors::ActorBanks {
                    scene_anm: self.scene_anm.as_ref(),
                    locomotion_anm: self.locomotion_anm.as_ref(),
                };
                c.props = self.actors.prop_light_sets(host, banks);
            }
            return;
        }
        let mut cache = SceneLightCache {
            scene: name,
            models,
            ..Default::default()
        };
        if let (Some(f), Some(res)) = (self.field.as_ref(), self.res()) {
            let mut samples = Vec::new();
            // The upload built most of these meshes already.
            let mut per_mesh = f.emitters.clone();
            for d in f.terrain.iter().chain(&f.placements) {
                let em = per_mesh.entry((d.res_tmd, d.anim_id)).or_insert_with(|| {
                    let Some(rtmd) = res.tmds.get(d.res_tmd) else {
                        return Vec::new();
                    };
                    // A prop its clip poses is lit where its rest pose
                    // draws it, as the native upload takes it.
                    let pose = (d.anim_id != 0)
                        .then(|| self.frame0_bone_offsets(d.anim_id, d.res_tmd))
                        .flatten();
                    let (mut mesh, flat) = match &pose {
                        Some(o) => {
                            legaia_engine_scene::scene_assembly::build_hybrid_env_mesh_posed(
                                rtmd, o,
                            )
                        }
                        None => legaia_engine_scene::scene_assembly::build_hybrid_env_mesh(
                            rtmd, &res.vram,
                        ),
                    };
                    tagged_emitters(rtmd, &mut mesh, &flat, &res.vram)
                });
                if em.is_empty() {
                    continue;
                }
                let model = sl::placement_model(
                    [d.world_x as f32, d.world_y as f32, d.world_z as f32],
                    [d.rot_x, d.rot_y, d.rot_z],
                    1.0,
                );
                samples.extend(sl::transform_samples(em, &model));
            }
            cache.statics = sl::cluster_all_scene_lights(&samples);
        }
        if let Some(host) = self.scene_host.host() {
            let banks = crate::field_actors::ActorBanks {
                scene_anm: self.scene_anm.as_ref(),
                locomotion_anm: self.locomotion_anm.as_ref(),
            };
            cache.props = self.actors.prop_light_sets(host, banks);
        }
        self.scene_lights = Some(cache);
    }
}

#[wasm_bindgen]
impl LegaiaRuntime {
    /// Turn enhanced lighting on / off (the native window's `I`), persisted
    /// with the other options.
    pub fn set_enhanced_lighting(&mut self, on: bool) {
        if self.options_state.enhanced_lighting != on {
            self.options_state.enhanced_lighting = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether enhanced lighting is on - the persisted option the page's
    /// checkbox reflects on load.
    pub fn enhanced_lighting(&self) -> bool {
        self.options_state.enhanced_lighting
    }

    /// Turn the enhanced point lights' shadows on / off (the page's "Lamp
    /// shadows" box, `Y` on both hosts), persisted with the other options
    /// (`OptionsState::light_shadows`, the value the native window's
    /// renderer reads).
    pub fn set_light_shadows(&mut self, on: bool) {
        if self.options_state.light_shadows != on {
            self.options_state.light_shadows = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether lamp shadows are on - the persisted option the page's box
    /// reflects.
    pub fn light_shadows(&self) -> bool {
        self.options_state.light_shadows
    }

    /// Turn the camera-occlusion fade on / off (the page's "See-through
    /// walls" box, `F4` on both hosts), persisted with the other options
    /// (`OptionsState::occlusion_fade`).
    pub fn set_occlusion_fade(&mut self, on: bool) {
        if self.options_state.occlusion_fade != on {
            self.options_state.occlusion_fade = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether the camera-occlusion fade is on - the persisted option the
    /// page's box reflects.
    pub fn occlusion_fade(&self) -> bool {
        self.options_state.occlusion_fade
    }

    /// Turn *Pixel-exact scaling* on / off (`OptionsState::integer_scale`,
    /// the window's launcher row and `F12` panel row, persisted with the
    /// other options). Presentation only: the page then sizes a clean
    /// picture to the largest whole multiple of `320 x 240` device pixels
    /// its layout offers, as it always does under PSX rasterisation
    /// (`fitPixelExact` in `play.html`).
    pub fn set_integer_scale(&mut self, on: bool) {
        if self.options_state.integer_scale != on {
            self.options_state.integer_scale = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether *Pixel-exact scaling* is on - the persisted option the page's
    /// box reflects.
    pub fn integer_scale(&self) -> bool {
        self.options_state.integer_scale
    }

    // --- lane L ---
    /// Turn bloom on / off (the page's "Bloom" box, `F10` on both hosts),
    /// persisted with the other options (`OptionsState::bloom`).
    pub fn set_bloom(&mut self, on: bool) {
        if self.options_state.bloom != on {
            self.options_state.bloom = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether bloom is on - the persisted option the page's box reflects.
    pub fn bloom(&self) -> bool {
        self.options_state.bloom
    }

    /// Set the 3D scene's texture filter by its label (`nearest`, `bilinear`,
    /// `xbr` - the page's *Texture filter* select, `--texture-filter` on the
    /// native window), persisted with the other options
    /// (`OptionsState::texture_filter`). An unknown label is ignored.
    pub fn set_texture_filter(&mut self, label: &str) {
        if let Some(f) = legaia_engine_camera::texture_filter::TextureFilter::from_label(label)
            && self.options_state.texture_filter != f
        {
            self.options_state.texture_filter = f;
            self.persist_and_apply_options();
        }
    }

    /// The persisted texture filter's label - what the page's select shows.
    pub fn texture_filter(&self) -> String {
        self.options_state.texture_filter.label().to_string()
    }

    /// The texture filter's shader code for the page's `u_tex_filter`
    /// (`TextureFilter::shader_code`: 0 nearest, 1 bilinear, 2 xBR). The view
    /// forces 0 under PSX rasterisation, as the native renderer does.
    pub fn texture_filter_code(&self) -> u32 {
        self.options_state.texture_filter.shader_code()
    }

    // --- lane Q ---
    /// The Visual enhancements panel's **Reset to defaults**: every
    /// presentation knob back at its shipped default
    /// (`OptionsState::reset_visual_enhancements`), persisted. The page
    /// releases Retail-faithful first, so the reset lands on the player's
    /// own settings rather than under a session pin.
    pub fn reset_visual_options(&mut self) {
        self.options_state.reset_visual_enhancements();
        self.persist_and_apply_options();
    }

    /// This frame's bloom response `[threshold, knee, intensity]`
    /// (`legaia_render_kernels::bloom::BloomParams::for_frame`): enhanced
    /// lighting's mood while it is on, daylight's otherwise - the value the
    /// native renderer derives from its staged mood.
    pub fn play_bloom_params(&self) -> Vec<f32> {
        legaia_render_kernels::bloom::BloomParams::for_frame(
            &self.lighting_mood(),
            self.options_state.enhanced_lighting,
        )
        .page_triple()
        .to_vec()
    }

    /// Set the time of day (`auto` / `day` / `dusk` / `night` - the native
    /// window's `F8` cycle), persisted. Returns the name now in effect (an
    /// unknown name reads as `auto`).
    pub fn set_lighting_time_of_day(&mut self, name: &str) -> String {
        let t = TimeOfDay::from_name(name).unwrap_or_default();
        self.options_state.lighting_time_of_day = t.name().to_string();
        self.persist_and_apply_options();
        t.name().to_string()
    }

    /// The persisted time-of-day name.
    pub fn lighting_time_of_day(&self) -> String {
        TimeOfDay::from_name(&self.options_state.lighting_time_of_day)
            .unwrap_or_default()
            .name()
            .to_string()
    }

    /// One frame of enhanced lighting for the page, against the camera basis
    /// it draws with (`right` / `up`, retail Y-down frame). Layout (`f32`):
    ///
    /// * `[0..12]` - the mood's three shader words
    ///   ([`sl::LightingMood::uniforms`], enable = 1);
    /// * `[12..16]` - [`sl::LightingMood::window_word`] (the window glow);
    /// * `[16..]` - [`sl::frame_packet`]: the picked lights (nearest the
    ///   player, mood lamp strength folded in) and the glow-sprite quads.
    ///
    /// Lights and glow only on a field frame (not the world map), as the
    /// native window stages them; any other frame carries the mood alone.
    #[allow(clippy::too_many_arguments)] // two 3-vectors and the page's debug-camera switch, flat for wasm-bindgen
    pub fn play_lighting_frame(
        &mut self,
        rx: f32,
        ry: f32,
        rz: f32,
        ux: f32,
        uy: f32,
        uz: f32,
        debug_camera: bool,
    ) -> Vec<f32> {
        let mood = self.lighting_mood();
        let mut out: Vec<f32> = mood.uniforms(true).iter().flatten().copied().collect();
        out.extend_from_slice(&mood.window_word());
        // Which lights, and whether any at all: the shared
        // `field_frame::field_scene_lights` the native window asks, with
        // this page's screen term (a menu-overlay screen with the field
        // faded out draws no field, so it lights none).
        if self
            .scene_host
            .host()
            .is_some_and(|h| h.world.mode == SceneMode::Field)
        {
            self.ensure_scene_lights();
        }
        let screen_owned = self.menu.covers_field();
        let picked = match (self.scene_host.host(), self.scene_lights.as_ref()) {
            (Some(host), Some(cache)) => legaia_engine_screens::field_frame::field_scene_lights(
                host,
                screen_owned,
                &cache.statics,
                &cache.props,
            ),
            _ => None,
        };
        let Some((picked, _focus)) = picked else {
            out.extend_from_slice(&[0.0, 0.0]);
            return out;
        };
        let glowing = legaia_engine_screens::field_frame::field_glow_lights(
            self.field_view_cells_now(debug_camera).as_ref(),
            &picked,
        );
        out.extend(sl::frame_packet(
            &picked,
            &glowing,
            &mood,
            [rx, ry, rz],
            [ux, uy, uz],
        ));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The packet layout the page parses: sixteen mood words, then the two
    /// counts. A host with no scene answers the mood and zero lights.
    #[test]
    fn frame_layout_without_a_scene() {
        let mut rt = LegaiaRuntime::new();
        let f = rt.play_lighting_frame(1.0, 0.0, 0.0, 0.0, -1.0, 0.0, false);
        assert_eq!(f.len(), 18);
        assert_eq!(f[3], 1.0, "enable word");
        assert_eq!(&f[16..], &[0.0, 0.0]);
    }
}
