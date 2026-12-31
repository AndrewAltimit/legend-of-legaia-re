/* webgl-shaders.js - WebGL2 shader sources + render constants for
 * the WASM viewer's TMD pipeline. Split out of webgl-tmd.js for
 * file modularity; consumed by webgl-tmd.js's TmdRenderer class.
 *
 * Loads as a classic global script - exposes: VRAM_W, VRAM_H,
 * OCEAN_VS_SRC, OCEAN_FS_SRC, VS_SRC, FS_SRC, the DYN_*
 * dynamic-lighting constants and glslFloat.
 * Must be loaded before webgl-tmd.js.
 */

const VRAM_W = 1024;
const VRAM_H = 512;

/* Ocean tile pipeline: 4bpp indexed texture (sampled from a 256×256
 * pixel atlas) + a 16-entry CLUT that gets rewritten every animation
 * frame. This is a runtime port of the retail disc-side asset (located
 * at PROT 0085/0244/0391, slot 0 TIM_LIST, ocean TIM with image at
 * VRAM `(768, 256)` 64×256 4bpp and CLUT at `(0, 506)` 256×1). The
 * 13-frame animation table at a known signature inside slot 0 drives
 * the rolling-wave effect by cycling the first 16 CLUT entries each
 * frame.
 *
 * See `crates/scene-formats/src/ocean.rs` and
 * `docs/subsystems/world-map.md` § "Ocean / coastline source" for the
 * full RE provenance.
 *
 * The plane lives at y=0 and tiles UV across the world extent. The
 * shader does 4bpp index decode + CLUT lookup matching the PSX GPU
 * (low-nibble pixel first; CLUT entry 0 transparent; BGR555 -> linear
 * RGB). When the disc-side assets aren't loaded (no disc supplied yet)
 * we fall back to a solid royal-blue colour. */
const OCEAN_VS_SRC = `#version 300 es
precision highp float;
uniform mat4 u_mvp;
uniform vec2 u_uv_scale;   /* quad extent in texture wraps */
uniform vec2 u_uv_offset;  /* quad centre in texture wraps (world-anchors the pattern) */
in vec3 a_position;
in vec2 a_uv_world;        /* unit-quad XZ in [-0.5, 0.5] */
out vec2 v_uv;
void main() {
  /* a_uv_world matches the quad's XZ; multiply by u_uv_scale to tile
   * across the kingdom extent, then add the quad-centre offset so the
   * pattern is anchored in WORLD space - the quad itself recentres on
   * the camera target every frame, and without the offset the waves
   * would slide with the camera instead of staying put like the
   * terrain-embedded water cells. The fragment shader takes fract()
   * so UVs wrap. */
  v_uv = a_uv_world * u_uv_scale + u_uv_offset;
  gl_Position = u_mvp * vec4(a_position, 1.0);
}
`;
const OCEAN_FS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;

uniform usampler2D u_ocean_tex;   /* R8UI, 128×256: each texel = one byte of 4bpp data (2 pixels) */
uniform usampler2D u_ocean_clut;  /* R16UI, 16×1: 16 BGR555 entries (animated per frame) */
uniform int u_ocean_textured;     /* 0 = solid u_color fallback, 1 = textured pipeline */
uniform vec2 u_ocean_sample_size; /* (w, h) - the logical-pixel region of the texture page that holds ocean data */
uniform vec4 u_color;             /* fallback solid colour (also used where CLUT entry 0 maps to transparent) */
uniform float u_shade;            /* packet-colour modulation of the main program's ground
                                   * water cells, so the backdrop plane matches them exactly
                                   * and the sea reads as one continuous layer. 1.0 = the
                                   * neutral 0x80 word the generated heightfield carries. */
/* The distance haze the main program runs on the ground's water cells
 * (setDistanceHaze), so the backdrop keeps matching them: x = on, y = the
 * walk eye's TRZ, z = SZ per world unit, w = world units per texture wrap
 * (v_uv * w is the fragment's world XZ). u_haze_origin = the walk focus. */
uniform vec4 u_haze;
uniform vec2 u_haze_origin;

in vec2 v_uv;
out vec4 o_color;

/* Retail's ground cue toward far colour 0x100 (saturating at 0xFF):
 * texel * mix(0x80, 0xFF, IR0) / 128. */
vec3 ocean_haze(vec3 c) {
  if (u_haze.x < 0.5) return c;
  float sz = u_haze.y + u_haze.z * length(v_uv * u_haze.w - u_haze_origin);
  float ir0 = clamp((sz - 20480.0) / 32768.0, 0.0, 1.0);
  return mix(c, clamp(c * (255.0 / 128.0), vec3(0.0), vec3(1.0)), ir0);
}

vec3 bgr555_to_rgb(uint c) {
  return vec3(
    float((c >> 0u)  & 0x1Fu) / 31.0,
    float((c >> 5u)  & 0x1Fu) / 31.0,
    float((c >> 10u) & 0x1Fu) / 31.0
  );
}

void main() {
  if (u_ocean_textured == 0) {
    o_color = vec4(ocean_haze(u_color.rgb), u_color.a);
    return;
  }
  /* Wrap UVs into [0, 1) and sample only the top-left region of the
   * texture page that actually contains ocean data. The retail TIM
   * uploads a 256×256 page but only the top-left 96×96 holds the
   * blue-ramp ocean tile; the rest is reserved for other tiles that
   * share the page in 4bpp mode. Sampling the whole page would
   * surface CLUT-entry-0 (transparent) padding in the unused regions.
   *
   * 4bpp packing: each VRAM byte holds 2 pixels, low nibble first.
   * One byte column = 2 logical pixels. */
  vec2 uv = fract(v_uv);
  int px = int(uv.x * u_ocean_sample_size.x);
  int py = int(uv.y * u_ocean_sample_size.y);
  int byte_x = px >> 1;
  int low_nib = px & 1;
  uint b = texelFetch(u_ocean_tex, ivec2(byte_x, py), 0).r;
  uint nibble = (low_nib == 0) ? (b & 0xFu) : ((b >> 4) & 0xFu);
  uint entry = texelFetch(u_ocean_clut, ivec2(int(nibble), 0), 0).r;
  /* PSX CLUT entry 0 = fully transparent. The retail world-map
   * renderer never samples this in the ocean region; if we hit it the
   * texture is mis-sized so we fall back to the kingdom tint colour. */
  if (entry == 0u) {
    o_color = vec4(ocean_haze(u_color.rgb), u_color.a);
    return;
  }
  o_color = vec4(ocean_haze(bgr555_to_rgb(entry) * u_shade), 1.0);
}
`;

/* Camera-occlusion fade (see-through walls) tunables - the GLSL twin of
 * the native renderer's `crates/engine-render/src/occlusion_fade.rs`
 * constants (keep the two in lockstep; the pre-commit host-drift gate
 * pairs them by name): fragments between the camera and the player
 * dissolve to a 4x4-Bayer screen-door inside a circle around the player's
 * projected centre. MIN_KEEP is the pixel-keep floor at the centre;
 * DEPTH_MARGIN is the view-depth clearance (world units) that shields the
 * player mesh, the floor at its feet and bystander NPCs.
 *
 * The radius is authored in WORLD units and projected per frame by
 * occlRadiusPx below, not held as a fraction of the framebuffer. A screen
 * fraction is zoom-invariant by construction, so it cannot serve two
 * framings: tuned at follow distance it collapses to a peephole around the
 * character's head as the camera pushes in, which is the reported defect.
 * 625 world units is about five character heights - an opening roughly ten
 * characters wide. One character height is what the previous 0.12-of-height
 * tuning worked out to at the distance it was made at, and it played too
 * tight: the wall opened around the character but not around what they were
 * walking toward; two heights still read as a keyhole. */
const OCCL_RADIUS_WORLD = 625.0;
const OCCL_FEATHER_FRAC_OF_RADIUS = 0.42;
/* Clamps on the projected radius, as fractions of framebuffer height.
 * Guards against degenerate cameras (1/z diverges as the lens approaches
 * the focus, and vanishes far away), NOT tuning knobs - the upper one is
 * deliberately loose because the tightest play-page zoom already projects
 * to ~1.43 of the height, and a clamp near there would silently cap the
 * close-up hole and bring back the zoom dependence this model removes. */
const OCCL_RADIUS_MIN_FRAC = 0.04;
const OCCL_RADIUS_MAX_FRAC = 2.25;
const OCCL_MIN_KEEP = 0.25;
/* Guards only environment geometry AT the focus depth (floor tier,
 * coplanar decals) - the player / NPC draws are exempted per draw via
 * u_occl_allow, so a wall hugging the character still opens up. Larger
 * values protected such walls as if they were the player ("only the
 * nearest of several stacked occluders fades"). */
const OCCL_DEPTH_MARGIN = 16.0;
/* The share of the circle that opens in a mesh with ground or a roof in it
 * (u_occl_allow == 3): the character and a rim. The wide circle there
 * dissolved a cliff's whole grass top around the lip that hid the character,
 * down to the untextured tiles under it. */
const OCCL_BODY_FRAC = 0.22;

/* Fade-circle radius in framebuffer pixels: OCCL_RADIUS_WORLD projected at
 * the focus's view depth, clamped to the guard band. A world length L
 * perpendicular to the view axis at depth z spans `L * projScaleY / z` in
 * NDC, whose -1..1 covers `h` pixels - hence the halved height. `viewZ` is
 * the focus's clip w; `projScaleY` comes from occlProjScaleY (webgl-math).
 * Degenerate inputs fall back to the floor rather than to a NaN uniform.
 * Rust twin: occlusion_fade::radius_px. */
function occlRadiusPx(viewZ, projScaleY, h) {
  const lo = OCCL_RADIUS_MIN_FRAC * h;
  const hi = OCCL_RADIUS_MAX_FRAC * h;
  if (!(viewZ > 1e-3) || !(projScaleY > 0)) return lo;
  const r = OCCL_RADIUS_WORLD * projScaleY * h / (2 * viewZ);
  return Math.min(Math.max(r, lo), hi);
}

/* Feet-line rule: the fade reaches only fragments above the player's
 * projected feet. A ray from the lens through a fragment below that line
 * meets the player's depth under their feet, so it cannot be hiding them -
 * it is the floor in front of the character, or the foot of the wall that
 * hides them, and with nothing modelled under a floor tile what showed
 * through was a black band from the feet down. The keep ramps in over this
 * fraction of the feet -> body-centre screen span (0.5 = about knee height).
 * Rust twin: occlusion_fade::OCCL_LIFT_FEATHER_FRAC. */
const OCCL_LIFT_FEATHER_FRAC = 0.5;

/* The lift axis: feet -> centre screen vector, scaled so dot(frag - feet,
 * axis) reads 0 on the feet line and 1 at OCCL_LIFT_FEATHER_FRAC of the way
 * up. A degenerate span (camera straight above) returns [0, 0], which the
 * shader reads as "rule off". Rust twin: occlusion_fade::lift_axis. */
function occlLiftAxis(feetPx, centrePx) {
  const ux = centrePx[0] - feetPx[0];
  const uy = centrePx[1] - feetPx[1];
  const len2 = ux * ux + uy * uy;
  if (!(len2 >= 0.25) || !isFinite(len2)) return [0, 0];
  const k = 1 / (len2 * OCCL_LIFT_FEATHER_FRAC);
  return [ux * k, uy * k];
}

/* Enhanced-lighting enhancement (NON-RETAIL) - the page twin of the native
 * renderer's `dyn_light` + `scene_point_gain`. The shading-law constants
 * below are interpolated into FS_SRC and paired by name with their native
 * twins (crates/render-kernels/src/scene_lighting.rs) in
 * scripts/ci/check-ui-host-drift.py. The MOOD (ambient, key light, pool
 * weight, emissive gain) and the picked point lights are not constants on
 * this side at all: the engine hands them over per frame
 * (`play_lighting_frame`), the same values the native window stages. */
const DYN_DIFFUSE = 0.55;
const DYN_MAX_GAIN = 1.3;
const DYN_TOTAL_MAX_GAIN = 1.9;
const DYN_LAMBERT_FALLBACK = 0.6;
const DYN_POOL_CENTER = [0.5, 0.45];
const DYN_POOL_INNER = 0.15;
const DYN_POOL_OUTER = 0.75;
/* Lit windows (scene_lighting::LIT_WINDOWS / shade_window): a prim tagged
 * TSB bit 12 samples a curated window art; its glass texels (blue clearly
 * above red and dominant, or near-black) blend toward a warm lamp colour by
 * the mood's window glow (u_dyn_window, from the engine's lighting packet). */
const DYN_WIN_GLASS_MIN_BLUE = 0.19;
const DYN_WIN_GLASS_BLACK_MAX = 0.1;
const DYN_WIN_RGB = [1.0, 0.72, 0.4];
const DYN_WIN_FLOOR = 0.6;

/* The PSX GPU's signed 4x4 ordered-dither offsets, row-major (row = pixel
 * y & 3) - paired with engine-render's psx_dither::DITHER_MATRIX. */
const PSX_DITHER_MATRIX = [
  -4, 0, -3, 1,
  2, -2, 3, -1,
  -3, 1, -4, 0,
  3, -1, 2, -2,
];

/* A JS number as a GLSL float literal (`1` would be an int constant). */
function glslFloat(x) {
  return Number.isInteger(x) ? x.toFixed(1) : String(x);
}

/* Play-page depth precision. The engine's projection puts the near plane a
 * few units from the eye, so a scene point's normalised depth a + b / w
 * sits within ~1e-3 of 1. WebGL maps that onto [0.5, 1] of a 24-bit
 * fixed-point buffer, and the f32 depth row itself carries a few units of
 * rounding at overworld distances (the walk matrix carries the 6x world
 * scale) - together coarser than the quarter bucket that keeps an overworld
 * fog sheet behind the continent cells of its bucket, so sheets won or lost
 * per cell (polygon-shaped cut-outs in the mountains) and washed over the
 * player. The native renderer keeps the margin with reversed-Z on a float
 * buffer, which WebGL2 cannot select. So the play page's mesh program and
 * its depth-tested screen primitives write log2(w) / LOG_DEPTH_RANGE
 * instead: monotonic in w, so every comparison keeps its order, with a
 * relative step near 1e-6. A continent cell writes its bucket's
 * representative w and a screen corner the w its depth was projected from,
 * so the bucket rule compares exact values. */
const LOG_DEPTH_RANGE = 24.0;
/* The screen primitives' nudge on the PSX native canvas (play-view-frame.js): a
 * corner at the GPU's sample point sits exactly on a row's centre, and which row
 * takes that tie is the window's fill rule. The canvas's drawing buffer runs
 * bottom-up, so its rule hands a flat edge's tie to the row under the GPU's and
 * every sprite draws a row low, its last texel row past the art. A 64th of a stage
 * row up gives a textured primitive's tie back on a real GPU; any more shifts the
 * texels a rotated quad samples (the battle intro's shards). An untextured one
 * takes an eighth: a 64th rounds back onto the tie on SwiftShader's coarser
 * sub-pixel grid, where every flat band (the ending vignettes' letterbox, the
 * slot machine's panels) drew a row low while a real GPU drew it right. The 3D
 * pass on the native target takes its own nudge (PSX_NATIVE_TIE_ROWS). */
const PSX_TIE_NDC_Y = 2 / 240 / 64;
const PSX_TIE_FLAT_NDC_Y = 2 / 240 / 8;
/* The 3D pass's tie nudge on the native 320 x 240 target, in stage rows.
 * The snapped corners sit on the GPU's sample points there, so a flat edge
 * lies exactly on a row of pixel centres and the rasteriser's fill rule
 * decides the row. The window's rule gives a top edge its row and a bottom
 * edge none, as the GPU does; this page's framebuffer runs bottom-up and
 * hands the tie the other way, so every flat edge (a stair tread, a wall's
 * top) drew one row low. A sixteenth of a row up moves the tie off the
 * centre the GPU's way; a 32nd is under a real GPU's sub-pixel grid here and
 * moves nothing. The varyings take the nudge back (psxSampleUv and main), so
 * the texels and the Gouraud colour stay the ones the GPU reads at the
 * pixel. */
const PSX_NATIVE_TIE_ROWS = 0.0625;
/* How far past the GPU's half-texel bias the native target's texel rule reads,
 * in texels: the twin of engine-render's PSX_TEXEL_TIE_BIAS (vram_mesh.rs). A
 * texel boundary on a pixel centre, which the snapped corners and byte UVs make
 * common, otherwise falls a hair either side by each host's float error, and
 * the hosts sampled whole rows a texel apart. */
const PSX_TEXEL_TIE_BIAS = 0.00390625;
/* How far past a vertex's exact stage position the vertex snap reads, in stage
 * pixels: the twin of engine-render's PSX_SNAP_TIE_BIAS (psx_prelude.rs). A
 * corner the engine places on a whole pixel (Thunder Storm's sprite-arm orbs)
 * otherwise floors a pixel short on whichever host's float error lands under
 * it, and this page's baked FX stream drew the orbs a row up. */
const PSX_SNAP_TIE_BIAS = 0.0009765625;

const LOG_DEPTH_GLSL = `
float logDepthOfW(float w) {
  return clamp(log2(max(w, 1.0)) / ${glslFloat(LOG_DEPTH_RANGE)}, 0.0, 1.0);
}
`;

/* Loops with a run-time bound. A driver's compiler unrolls a loop whose count it
 * knows and inlines every call, so eight lights of nine shadow taps, a dozen
 * filter taps or four corners through the GTE's arithmetic were each compiled
 * that many times over, and most of what the scene program took to link was
 * those copies. Where the count is a uniform's or a vertex's, the body is
 * compiled once; `min` with the most it can be says the loop ends. The counts
 * run are the same. */
const VS_SRC = `#version 300 es
precision highp float;
precision highp int;

uniform mat4 u_mvp;
uniform mat4 u_model;   /* per-draw model matrix (identity for single-mesh mode) */
/* PSX mode under a retail camera (engine-render's active_gte_camera): the
 * draw's clip matrix rebuilt with the whole registers retail loads for it
 * (play_gte_draw_matrix, the shared GteDrawCamera::whole_register_matrix),
 * in place of u_mvp * model when u_gte_draw is 1. u_gte_focus / u_gte_eye
 * are the frame's focus and eye words (play_render_gte_camera), w = 1 while
 * the frame draws through them; zero, every corner keeps the f32 floors. */
uniform int u_gte_draw;
uniform mat4 u_gte_mvp;
/* An instanced run under the GTE draw camera (u_gte_draw 2): each instance's
 * whole-register matrix rides u_gte_inst at row gl_InstanceID, texels 0..3
 * its columns and texel 4's x 1 when the instance has registers (0: it keeps
 * u_mvp * model, a placement off the grid). The run draws as one call, as it
 * does off the camera. */
uniform highp sampler2D u_gte_inst;
/* A merged run of field-FX parts (u_gte_draw 3): one mesh of several parts,
 * each u_part_verts vertices long, every part with registers and a model of
 * its own. Vertex v is part v / u_part_verts: its row of u_gte_inst holds the
 * whole-register matrix (texels 0..3, texel 4's x 1 when it has registers, as
 * an instanced run's) and its model (texels 5..8), in place of u_gte_mvp and
 * u_model. The parts draw as one call, in part order. */
uniform int u_part_verts;
uniform vec4 u_gte_focus;
uniform vec4 u_gte_eye;
/* An instanced run of one mesh's placements (renderAssembled's opaque pass):
 * each instance's affine model rides a_inst_m0..3 (the matrix's columns, xyz)
 * and its depth-cue word their w lanes, in place of u_model and u_cue (the
 * fourth lane's mode plus four times its link word, see primMeanW). 2: a draw
 * of many placements' vertices (webgl-tmd-blend-pool.js), whose a_inst_m3 is
 * each vertex's placement: its translation, and its depth lift in place of
 * u_depth_lift; the rest is the uniforms. 0 (the GL default, every other
 * draw) reads the uniforms. */
uniform int u_instanced;
uniform vec4 u_cue;
/* LEGAIA_NO_INSTANCING (TmdRenderer's fallback when the full program will
 * not link): the stage declares fourteen attributes and reads gl_VertexID
 * and gl_InstanceID, which fills the sixteen-attribute minimum exactly on a
 * driver that counts the two built-ins. Should a driver still refuse it,
 * the fallback drops the four instance columns and the instance row with
 * them; their locations read -1, so no instanced run forms and every
 * placement draws on its own. */
#ifdef LEGAIA_NO_INSTANCING
const vec4 a_inst_m0 = vec4(0.0);
const vec4 a_inst_m1 = vec4(0.0);
const vec4 a_inst_m2 = vec4(0.0);
const vec4 a_inst_m3 = vec4(0.0);
#define LEGAIA_INST_ROW 0
#else
in vec4 a_inst_m0;
in vec4 a_inst_m1;
in vec4 a_inst_m2;
in vec4 a_inst_m3;
#define LEGAIA_INST_ROW gl_InstanceID
#endif
/* A coplanar-lifted draw (the play page's _stageDepthLift): how many world
 * units nearer the draw tests at, taken at its origin's view depth (the
 * fraction u_depth_lift / origin w of every point's own depth), drawn where it
 * stands. 0 (every other draw) leaves the depth alone. Twin of
 * engine-scene's coplanar_draws::depth_lifted_camera. */
uniform float u_depth_lift;

/* World-overview distance haze: the kingdom overworld's walk-view depth cue
 * (PROT 0901, docs/subsystems/world-map/ground-texturing.md#ground-texturing) measured from a
 * virtual walk camera seated on u_fog_origin. Retail's cue is
 * IR0 = clamp((SZ - 0x5000) >> 3, 0, 0x1000); the page stands SZ in as
 * u_haze_eye_z + u_haze_scale * (XZ distance from the origin) - the walk
 * eye's TRZ plus the 6x world scale times the pitch's forward cosine, i.e.
 * the depth a point at that distance has ahead of a player standing on the
 * origin. u_fog_enable: 0 off, 1 per-vertex (the continent ground), 2 one
 * IR0 for the whole draw (u_haze_ir0, a decoration's origin - retail cues a
 * decoration by its object's TRZ). Set by setDistanceHaze. */
uniform vec3 u_fog_origin;   /* virtual walk focus (XZ floor plane) */
uniform float u_haze_eye_z;  /* the walk eye's TRZ (eye trio Z) */
uniform float u_haze_scale;  /* 6 * cos(walk pitch): SZ per world unit */
uniform float u_haze_ir0;    /* mode 2: the draw's IR0 / 0x1000 */
uniform int u_fog_enable;    /* 0 off, 1 per-vertex, 2 per-draw */

/* The kingdom overworld's per-vertex screen-Y curvature - the GLSL twin of
 * engine-render's OVERWORLD_CURVE_WGSL. Retail's overworld prim leaves add
 * T[(SZ >> 5) + 1] to every vertex's SY after the RTPT (FUN_800271A8's
 * table at _DAT_8007BB04), evaluated here in closed form: entry i >= 2 is
 * 960 * ((0x2AB980 + 20 k (k + 1)) >> 18) / 2000 at k = 3 (i - 2) / 2,
 * saturated at SY = 1023 (legaia_engine_core::overworld_curvature::
 * curvature_closed_form, pinned against the table). u_curve is the frame's
 * clip.w-to-SZ factor (play_render_curve_scale -> setOverworldCurve);
 * 0.0 - every page but the play page on an overworld - is the identity.
 * u_curve_bias is the table's build offset in screen rows
 * (play_render_curve_bias): the table carries the OFY it was built under
 * less 120 on every entry, 0 from a scene load and -6 once the map display
 * has rebuilt it, and a flat table (u_curve 0) still carries it. Native
 * folds the same constant into its clip matrix (fold_screen_rows). */
uniform float u_curve;
uniform float u_curve_bias;

/* PSX rasterisation (opt-in, NON-default - the GLSL twin of the native
 * renderer's psx_params, Renderer::set_psx_mode / LEGAIA_PSX_RENDER):
 * x, y = framebuffer width and height in pixels (staged on every draw, since
 * the dynamic light's screen pool reads them too), z = vertex snap on,
 * w = 15-bit dither on. All zeros - the GL default - is off, so every draw
 * that never stages it renders exactly as before. Shared by both stages. */
uniform vec4 u_psx;

/* The GTE's register limits and the stage: (sz_per_w, H, the frame's
 * primitive count, the stage's width) - see gteSaturateClip. */
uniform vec4 u_gte_sat;

/* The stage's width in stage pixels (engine-render's psx_stage_w):
 * u_gte_sat.w, the 240-line display at a widened view's ratio
 * (TmdRenderer._stageWidth), or the PSX screen's
 * 320 where that is 0. The snap, the native pixel centre and the corners the fragment
 * stage rebuilds its UVs and colours from all step on this grid; the GTE's
 * own arithmetic stays on the 320-wide screen it projects onto. */
float psxStageW() {
  return u_gte_sat.w > 0.0 ? u_gte_sat.w : 320.0;
}

/* How many stage pixels one unit of clip x / w spans from the screen's
 * centre (engine-render's gte_stage_half_w): 160, or half a widened stage.
 * It reads the eye-space x back as retail's IR1, so SX, the GTE's limits and
 * the polygon-size limit measure what the console measures. */
float gteStageHalfW() {
  return psxStageW() * 0.5;
}

/* An SX back on clip x / w: a 4:3 stage divides by the literal 160, as the
 * shader always did, so a compiler that folds the constant draws the 4:3
 * frame bit for bit as before. */
float gteStageNdcX(float sx) {
  return u_gte_sat.w > 0.0 ? (sx - 160.0) / (u_gte_sat.w * 0.5) : (sx - 160.0) / 160.0;
}

/* Retail's per-primitive near reject - the GLSL twin of engine-render's
 * PRIM_NEAR_WGSL (legaia_render_kernels::prim_near_reject). Every TMD prim
 * handler behind FUN_80043390 drops a primitive whose OTZ (AVSZ3 / AVSZ4 of
 * the corners' saturated SZ, ZSF = 0x555 / 0x400 >> the OT shift) is below
 * the scratch floor 0x1F80037E; there is no near-plane clip on that path.
 * u_prim_near = (enable, sz_per_w, ot_shift, near_otz) from the shared
 * camera_view::prim_near_cut (play_render_prim_near -> setPrimNear); all
 * zeros - the GL default, and every page but the play page - never rejects.
 * a_prim_c0.w is the primitive's corner count (0 = no single owner, never
 * rejected); unbound, the attributes read the generic default (0,0,0,1). */
uniform vec4 u_prim_near;
uniform highp int u_far_slice;
in vec4 a_prim_c0;
in vec3 a_prim_c1;
in vec3 a_prim_c2;
in vec3 a_prim_c3;

int gteMvmva(ivec3 r, ivec3 v);
bool gteWholeRow(vec4 row, vec3 v);

int primSz(mat4 m, vec3 c, float szPerW) {
  /* The depth row of gteEyePoint (engine-render's prim_sz). */
  vec4 row = vec4(m[0].w, m[1].w, m[2].w, m[3].w) * szPerW;
  float t = floor(row.w + 0.015625);
  if (gteWholeRow(row, c)) {
    /* The translation of a register frame is whole: its floor is itself. */
    return clamp(gteMvmva(ivec3(round(row.xyz * 4096.0)), ivec3(round(c))) + int(t), 0, 0xFFFF);
  }
  vec3 r = floor(row.xyz * 4096.0 + 0.0625) / 4096.0;
  return clamp(int(floor(dot(r, c) + 0.015625) + t), 0, 0xFFFF);
}

/* The SXY the GPU receives (prim_near_reject::gte_screen_offset): IR1 / IR2
 * saturate before the divide, SZ to 0..0xFFFF, then the capped divide and
 * SX / SY. The polygon-size limit reads these, not the eye-space projection. */
vec2 primSxy(mat4 m, vec3 c) {
  vec4 cl = m * vec4(c, 1.0);
  float h = u_prim_near.x;
  float s = u_prim_near.y;
  vec2 half_ = vec2(160.0, 120.0);
  vec2 ir = clamp(vec2(cl.x * gteStageHalfW(), -(cl.y - 0.05 * cl.w) * half_.y) * s / h,
                  vec2(-32768.0), vec2(32767.0));
  float d = max(clamp(cl.w * s, 0.0, 65535.0), h * 0.5);
  float sx = clamp(half_.x + h * ir.x / d, -1024.0, 1023.0);
  float sy = clamp(half_.y - 0.05 * half_.y + h * ir.y / d, -1024.0, 1023.0);
  return vec2(sx - half_.x, half_.y - sy);
}

/* The GTE's register limits on one projected corner - the GLSL twin of
 * engine-render's gte_saturate_clip (prim_near_reject::gte_saturated_clip):
 * IR1 / IR2 saturate to -0x8000..0x7FFF, SZ to 0..0xFFFF, the divide at
 * H / SZ = 2 and SX / SY to -0x400..0x3FF, in GTE units (sz_per_w times the
 * eye space; 6 on the field). u_gte_sat = (sz_per_w, H, 0, 0) from the
 * shared camera_frame::gte_saturation (play_render_gte_sat -> setGteSat),
 * applied under PSX mode; all zeros never clamps. Inside the limits the corner
 * lands on the GTE's own pixel: whole eye units, a 16.16 quotient, the screen
 * point floored. w is kept. A corner on or behind the eye (SZ = 0)
 * lands at OF + 2 * IR, the capped divide's real screen point, returned at
 * the cap's depth (w = H / 2 / sz_per_w) so no near-plane clip trims the
 * primitive there; its depth word stays when in range, else the nearest. */
const float GTE_OFY_BIAS = 0.05;
/* How far above its exact value an eye-space coordinate, and a matrix entry in
 * 4096ths, is read before its floor (GTE_FLOAT_SLACK / GTE_MATRIX_SLACK). */
const float GTE_FLOAT_SLACK = 0.015625;
const float GTE_MATRIX_SLACK = 0.0625;
/* The walk-ground mesh's depth-test sink (coplanar_draws::GROUND_SINK), taken
 * back out of a PSX-mode cell: its depth is a bucket. */
const float GROUND_SINK = 0.4;

/* The GTE's H / SZ quotient in 16.16, at most 0x1FFFF - engine-render's
 * gte_quotient: the Newton-Raphson divide off the reciprocal table, a closed
 * form of its index. */
int gteQuotient(int h, int sz) {
  if (h >= sz * 2) return 0x1FFFF;
  int z = 0;
  while (z < 15 && (sz << (z + 1)) < 0x10000) z++;
  uint n = uint(h << z);
  int d = sz << z;
  int i = (d - 0x7FC0) >> 7;
  int t = max((0x40000 / (i + 0x100) + 1) / 2 - 0x101, 0) + 0x101;
  int r = (0x2000080 - d * t) >> 8;
  uint f = uint((0x80 + r * t) >> 8);
  uint lo = f & 0xFFFFu;
  uint part = (n >> 1u) * lo + (((n & 1u) * lo + 0x8000u) >> 1u);
  return min(int(n * (f >> 16u) + (part >> 15u)), 0x1FFFF);
}

/* The eye-space point MAC1..3 hold for a vertex of the draw whose projection
 * over its eye matrix is m, in whole GTE units - the twin of engine-render's
 * gte_eye_point: MulMatrix floors each matrix entry to q3.12, MVMVA the
 * translation, RTPS the sum. A ground cell's emitter loads the eye words and
 * hands over corners relative to the focus, so only its sum is floored. */
/* (r . v) >> 12 over q3.12 entries, the shift flooring the exact sum, whose
 * terms fit 32 bits and whose sum may not: engine-render's gte_mvmva. */
int gteMvmva(ivec3 r, ivec3 v) {
  ivec3 p = r * v;
  ivec3 hi = p >> 12;
  ivec3 lo = p & ivec3(4095);
  return hi.x + hi.y + hi.z + ((lo.x + lo.y + lo.z) >> 12);
}

/* Whether an eye-space row holds whole q3.12 entries and the corner is a
 * whole vertex: engine-render's gte_whole_row. */
bool gteWholeRow(vec4 row, vec3 v) {
  vec3 q = row.xyz * 4096.0;
  return all(lessThan(abs(q - round(q)), vec3(0.03))) && all(lessThan(abs(v - round(v)), vec3(0.002)));
}

/* Whether the row's translation is a whole register too, under a frame that
 * stages the registers themselves: engine-render's gte_whole_registers. */
bool gteWholeRegisters(vec4 row, vec3 v) {
  return u_gte_focus.w >= 0.5 && abs(row.w - round(row.w)) < 0.03 && gteWholeRow(row, v);
}

vec3 gteEyePoint(mat4 m, vec3 v, bool ground) {
  float s = u_gte_sat.x / u_gte_sat.y;
  vec4 rw = vec4(m[0].w, m[1].w, m[2].w, m[3].w);
  vec4 rx = vec4(m[0].x, m[1].x, m[2].x, m[3].x) * (gteStageHalfW() * s);
  vec4 ry = (rw * GTE_OFY_BIAS - vec4(m[0].y, m[1].y, m[2].y, m[3].y)) * (120.0 * s);
  vec4 rz = rw * u_gte_sat.x;
  /* Whole registers (u_gte_mvp): the product in integers, and a ground cell
   * under the frame's focus and eye words - engine-render's gte_eye_point. */
  if (gteWholeRegisters(rx, v) && gteWholeRegisters(ry, v) && gteWholeRegisters(rz, v)) {
    ivec3 c = ivec3(round(v));
    ivec3 tr = ivec3(round(vec3(rx.w, ry.w, rz.w)));
    if (ground) {
      c -= ivec3(u_gte_focus.xyz);
      tr = ivec3(u_gte_eye.xyz);
    }
    return vec3(tr + ivec3(
      gteMvmva(ivec3(round(rx.xyz * 4096.0)), c),
      gteMvmva(ivec3(round(ry.xyz * 4096.0)), c),
      gteMvmva(ivec3(round(rz.xyz * 4096.0)), c)));
  }
  if (ground) {
    vec4 g = vec4(v, 1.0);
    return floor(vec3(dot(rx, g), dot(ry, g), dot(rz, g)) + GTE_FLOAT_SLACK);
  }
  vec3 t = floor(vec3(rx.w, ry.w, rz.w) + GTE_FLOAT_SLACK);
  /* A draw under the camera's own rotation (the battle's ground grid and
   * backdrop): the product in integers, as engine-render's gte_eye_point. */
  if (gteWholeRow(rx, v) && gteWholeRow(ry, v) && gteWholeRow(rz, v)) {
    ivec3 c = ivec3(round(v));
    return t + vec3(ivec3(
      gteMvmva(ivec3(round(rx.xyz * 4096.0)), c),
      gteMvmva(ivec3(round(ry.xyz * 4096.0)), c),
      gteMvmva(ivec3(round(rz.xyz * 4096.0)), c)));
  }
  vec3 r0 = floor(rx.xyz * 4096.0 + GTE_MATRIX_SLACK) / 4096.0;
  vec3 r1 = floor(ry.xyz * 4096.0 + GTE_MATRIX_SLACK) / 4096.0;
  vec3 r2 = floor(rz.xyz * 4096.0 + GTE_MATRIX_SLACK) / 4096.0;
  return floor(vec3(dot(r0, v), dot(r1, v), dot(r2, v)) + GTE_FLOAT_SLACK) + t;
}

/* The SXY of eye point e under the projection distance h, with the GTE's
 * register limits (engine-render's gte_screen_point). */
vec2 gteScreenPoint(vec3 e, float h) {
  vec2 irc = clamp(e.xy, vec2(-32768.0), vec2(32767.0));
  float sz = clamp(e.z, 0.0, 65535.0);
  float d = max(sz, h * 0.5);
  vec2 centre = vec2(160.0, 120.0 - GTE_OFY_BIAS * 120.0);
  vec2 sc = clamp(centre + h * irc / d, vec2(-1024.0), vec2(1023.0));
  /* Inside a limit the product fits 32 bits: (OF << 16 + IR * q) >> 16, one
   * register at a time (engine-render's gte_screen_point). */
  int q = gteQuotient(int(h), int(sz));
  vec2 whole = floor(centre + 0.5) + vec2((ivec2(irc) * q) >> 16);
  if (sc.x > -1024.0 && sc.x < 1023.0) sc.x = whole.x;
  if (sc.y > -1024.0 && sc.y < 1023.0) sc.y = whole.y;
  return clamp(sc, vec2(-1024.0), vec2(1023.0));
}

/* The packet's whole corner in primSxy's frame, what PSX mode's size limit
 * measures (engine-render's packet_sxy). */
vec2 packetSxy(mat4 m, vec3 c) {
  vec2 sc;
  if (u_gte_sat.x > 0.0 && u_gte_sat.y > 0.0) {
    sc = gteScreenPoint(gteEyePoint(m, c, false), u_gte_sat.y);
  } else {
    vec2 a = primSxy(m, c);
    sc = vec2(160.0 + a.x, 120.0 - a.y);
  }
  sc = floor(sc);
  return vec2(sc.x - 160.0, 120.0 - sc.y);
}

/* clip moved to the screen point the GTE writes for eye point e. */
vec4 gteSaturateClip(vec4 clip, vec3 e) {
  float w = clip.w;
  /* Past any vertex's reach: a host's own backdrop (prim_near_reject::GTE_REACH). */
  if (u_gte_sat.x <= 0.0 || u_gte_sat.y <= 0.0 || e.z >= 1048576.0) return clip;
  float d = max(clamp(e.z, 0.0, 65535.0), u_gte_sat.y * 0.5);
  vec2 sc = gteScreenPoint(e, u_gte_sat.y);
  if (w <= 0.0) {
    float wc = d / u_gte_sat.x;
    float z = -1.0;
    if (w < 0.0 && abs(clip.z / w) <= 1.0) z = clip.z / w;
    return vec4(gteStageNdcX(sc.x) * wc, (120.0 - sc.y) / 120.0 * wc, z * wc, wc);
  }
  return vec4(gteStageNdcX(sc.x) * w, (120.0 - sc.y) / 120.0 * w, clip.z, w);
}

/* Whether the GTE garbles this corner's screen point (engine-render's
 * prim_corner_garbled, prim_near_reject::gte_corner_garbled): its divide is
 * capped (SZ under H / 2) or its SX / SY saturates. */
bool primCornerGarbled(mat4 m, vec3 c) {
  vec4 cl = m * vec4(c, 1.0);
  float sz = cl.w * u_prim_near.y;
  if (sz < u_prim_near.x * 0.5) return true;
  vec2 half_ = vec2(160.0, 120.0);
  vec2 off = cl.xy * vec2(gteStageHalfW(), half_.y) * u_prim_near.y / sz;
  float sx = half_.x + off.x;
  float sy = half_.y - off.y;
  return sx < -1024.0 || sx > 1023.0 || sy < -1024.0 || sy > 1023.0;
}

bool spanTooBig(vec2 a, vec2 b, vec2 c) {
  vec2 lo = min(min(a, b), c);
  vec2 hi = max(max(a, b), c);
  return hi.x - lo.x > 1023.0 || hi.y - lo.y > 511.0;
}

/* PCSX-Redux's triangle limit (engine-render's pcsx_tri_rejected): a corner
 * pair past 1024 x 512 counts only from a corner with a negative screen
 * coordinate, read on the packet's own Y-down axes. */
bool pcsxTriRejected(vec2 a0, vec2 a1, vec2 a2) {
  vec2 p0 = vec2(160.0 + a0.x, 120.0 - a0.y);
  vec2 p1 = vec2(160.0 + a1.x, 120.0 - a1.y);
  vec2 p2 = vec2(160.0 + a2.x, 120.0 - a2.y);
  vec2 lim = vec2(1024.0, 512.0);
  for (int k = 0; k < 2; k++) {
    float l = lim[k];
    if (p0[k] < 0.0 && (p1[k] - p0[k] > l || p2[k] - p0[k] > l)) return true;
    if (p1[k] < 0.0 && (p0[k] - p1[k] > l || p2[k] - p1[k] > l)) return true;
    if (p2[k] < 0.0 && (p0[k] - p2[k] > l || p1[k] - p2[k] > l)) return true;
  }
  return false;
}

/* The clean frame's span test on one triangle (clean_half_rejected): past
 * the console's limit and either holding a garbled corner or rejected by
 * PCSX-Redux's limit. */
bool cleanHalfRejected(vec2 a, vec2 b, vec2 c, bool garbled) {
  return spanTooBig(a, b, c) && (garbled || pcsxTriRejected(a, b, c));
}

/* Whether a corner behind the eye may be seated on screen (engine-render's
 * gte_saturate_prim): its primitive has a single owner (c0.w >= 3) and a
 * corner in front of the eye. A welded mesh or a primitive wholly behind
 * the eye keeps the near-plane clip. */
bool primReachesFront(mat4 m) {
  if (a_prim_c0.w < 2.5) return false;
  bool front = (m * vec4(a_prim_c0.xyz, 1.0)).w > 0.0 || (m * vec4(a_prim_c1, 1.0)).w > 0.0
    || (m * vec4(a_prim_c2, 1.0)).w > 0.0;
  if (a_prim_c0.w > 3.5) front = front || (m * vec4(a_prim_c3, 1.0)).w > 0.0;
  return front;
}

/* prim_near_reject::LONG_REACH_SZ. */
const int PRIM_LONG_REACH = 800;
/* prim_near_reject::SKY_REACH_SZ. */
const int PRIM_SKY_REACH = 8192;
/* prim_near_reject::NEAR_BASE_OTZ: a field actor that draws ten buckets nearer
 * (u_near_base) loses the primitives that link in front of the table. */
const int NEAR_BASE_OTZ = 0x28;
uniform highp int u_near_base;
bool primNearRejected(mat4 m, bool clean) {
  if (u_prim_near.x < 0.5 || a_prim_c0.w < 2.5) return false;
  int shift = int(u_prim_near.z);
  int sum = primSz(m, a_prim_c0.xyz, u_prim_near.y) + primSz(m, a_prim_c1, u_prim_near.y)
    + primSz(m, a_prim_c2, u_prim_near.y);
  int zsf = 0x555 >> shift;
  if (a_prim_c0.w > 3.5) {
    sum += primSz(m, a_prim_c3, u_prim_near.y);
    zsf = 0x400 >> shift;
  }
  /* The battle ground grid's emitter runs no OTZ test on a tile
   * (engine-render's draw_far_pinned). */
  int nearFloor = u_near_base != 0 && u_prim_near.y > 5.5 ? NEAR_BASE_OTZ : int(abs(u_prim_near.w));
  if (((zsf * sum) >> 12) < nearFloor && u_far_slice == 0) return true;
  /* The GPU polygon-size limit (prim_near_reject::gpu_span_rejected), armed
   * when the enable lane carries the projection's H. A quad is split
   * [0,1,2] / [1,3,2]; it drops only when both halves would. A clean frame
   * (no PSX snap) skips an oversize half only when it is an artefact the
   * limit keeps off a retail screen (cleanHalfRejected); one that shows more
   * than retail's picture also keeps a long panel that runs far ahead
   * (prim_near_reject::keep_long, LONG_REACH_SZ). */
  if (u_prim_near.x < 1.5) return false;
  vec2 s0 = primSxy(m, a_prim_c0.xyz);
  vec2 s1 = primSxy(m, a_prim_c1);
  vec2 s2 = primSxy(m, a_prim_c2);
  if (clean) {
    /* The sky copies behind the frame (render-kernels sky_fill) and the
     * battle's ground grid (SZ scale 1), whose cell under the lens is cut at
     * the near plane. */
    if ((u_prim_near.w < 0.0 || u_prim_near.y < 1.5) && u_far_slice != 0) return false;
    if (u_prim_near.w < 0.0) {
      int far = max(primSz(m, a_prim_c0.xyz, u_prim_near.y),
        max(primSz(m, a_prim_c1, u_prim_near.y), primSz(m, a_prim_c2, u_prim_near.y)));
      if (a_prim_c0.w > 3.5) far = max(far, primSz(m, a_prim_c3, u_prim_near.y));
      if (far >= (fract(-u_prim_near.w) > 0.25 ? PRIM_SKY_REACH : PRIM_LONG_REACH)) return false;
    }
    bool g0 = primCornerGarbled(m, a_prim_c0.xyz);
    bool g1 = primCornerGarbled(m, a_prim_c1);
    bool g2 = primCornerGarbled(m, a_prim_c2);
    if (!cleanHalfRejected(s0, s1, s2, g0 || g1 || g2)) return false;
    if (a_prim_c0.w > 3.5) {
      bool g3 = primCornerGarbled(m, a_prim_c3);
      return cleanHalfRejected(s1, primSxy(m, a_prim_c3), s2, g1 || g3 || g2);
    }
    return true;
  }
  vec2 q0 = packetSxy(m, a_prim_c0.xyz);
  vec2 q1 = packetSxy(m, a_prim_c1);
  vec2 q2 = packetSxy(m, a_prim_c2);
  if (!spanTooBig(q0, q1, q2)) return false;
  if (a_prim_c0.w > 3.5) return spanTooBig(q1, packetSxy(m, a_prim_c3), q2);
  return true;
}

/* Whether retail's flat-textured quad leaf drops this primitive under the
 * double-sided NCLIP mask - the twin of engine-render's
 * masked_flat_quad_dropped (prim_near_reject::MASKED_QUAD: a_prim_c0.w holds 5
 * on such a quad). PSX mode only. */
bool maskedFlatQuadDropped(mat4 m, uint tsb, bool clean) {
  if (a_prim_c0.w < 4.5 || clean || (tsb & 0x4400u) != 0x0400u || u_prim_near.x < 1.5) return false;
  vec2 a = packetSxy(m, a_prim_c0.xyz);
  vec2 e = packetSxy(m, a_prim_c1) - a;
  vec2 f = packetSxy(m, a_prim_c2) - a;
  return e.x * f.y == e.y * f.x;
}

/* 1 while the scene pass draws upside down into a copy of the frame that is
 * flipped back after (TmdRenderer.sceneFlip, the play page's PSX native
 * target): the rasteriser's tie rule then reads the window's way on every
 * edge, flat or slanted, where the bottom-up framebuffer handed the pixels on
 * a slanted edge through pixel centres to the other side. The vertex stage
 * mirrors y last; the fragment stage reads its window position, its facing
 * and its row step the right way up (fragTopPx, frontFacing). 0 - the GL
 * default - draws the right way up. Shared by both stages. */
uniform int u_flip_y;
/* The band the SSAO pre-pass draws past each side of the picture, in pixels;
 * 0 in every other pass (the native ssao_widen). */
uniform int u_gbuf_guard;

/* Snap a clip-space position down to the integer pixel of the vp_w x vp_h
 * PSX stage (320 x 240, rows top-down) - the GTE's truncated screen
 * coordinates, i.e. the "vertex jitter". Twin of engine-render's
 * psx_snap_clip; z and w are preserved. */
vec4 psxSnapClip(vec4 clip, float vp_w, float vp_h) {
  if (vp_w <= 0.0 || vp_h <= 0.0 || clip.w <= 0.0) return clip;
  float px = (clip.x / clip.w * 0.5 + 0.5) * vp_w;
  float py = (0.5 - clip.y / clip.w * 0.5) * vp_h;
  float nx = (floor(px + ${glslFloat(PSX_SNAP_TIE_BIAS)}) / vp_w) * 2.0 - 1.0;
  float ny = 1.0 - (floor(py + ${glslFloat(PSX_SNAP_TIE_BIAS)}) / vp_h) * 2.0;
  return vec4(nx * clip.w, ny * clip.w, clip.z, clip.w);
}

/* psxSnapClip on the stage (psxStageW): the literal 320 on a 4:3 stage, as
 * the shader always passed it. */
vec4 psxSnapStage(vec4 clip) {
  return u_gte_sat.w > 0.0 ? psxSnapClip(clip, u_gte_sat.w, 240.0) : psxSnapClip(clip, 320.0, 240.0);
}

int overworldCurveEntry(int i) {
  if (i < 2) return 0;
  int k = (3 * (i - 2)) / 2;
  int y = (0x2AB980 + 20 * k * (k + 1)) >> 18;
  return min((960 * y) / 2000 + 120, 1023) - 120;
}

/* The rows the bend adds to a corner's SY off the GTE's own floored SZ
 * (engine-render's overworld_curve_rows); sz is in GTE units. The SZ is a
 * whole eye-space depth carried through a float scale and back, so it can
 * land a hair under its integer: floored a 64th past it, as the window floors
 * it. Truncated bare, a corner whose SZ is a multiple of 32 read the entry
 * below on this host only, a row off on the tree crowns of map01. */
float overworldCurveRows(float sz) {
  if (u_curve <= 0.0 || u_curve == 1.0 + 1.0 / 4096.0) return u_curve_bias;
  return u_curve_bias + float(overworldCurveEntry((clamp(int(floor(sz + 0.015625)), 0, 0xFFFF) >> 5) + 1));
}

vec4 overworldCurve(vec4 clip) {
  float t = u_curve_bias;
  /* 1 + 1/4096 is overworld_curvature::FLAT_TABLE_SCALE: the map display's
   * flat table, which keeps the scale for the ground's cue and sort. */
  if (u_curve > 0.0 && u_curve != 1.0 + 1.0 / 4096.0 && clip.w > 0.0) {
    int sz = clamp(int(floor(clip.w * u_curve + 0.5)), 0, 0xFFFF);
    t += float(overworldCurveEntry((sz >> 5) + 1));
  }
  if (t == 0.0) return clip;
  return vec4(clip.x, clip.y - t * (2.0 / 240.0) * clip.w, clip.z, clip.w);
}

/* z = a * w + b of m's depth row over its w row, read the way
 * legaia_engine_field::overworld_draw_order::depth_affine reads it: the column
 * with the largest w weight gives a, the translation column b. */
vec2 depthAffine(mat4 m) {
  vec4 col = m[2];
  if (abs(m[0].w) > abs(col.w) && abs(m[0].w) >= abs(m[1].w)) col = m[0];
  else if (abs(m[1].w) > abs(col.w)) col = m[1];
  float a = abs(col.w) > 1.0e-7 ? col.z / col.w : 0.0;
  return vec2(a, m[3].z - a * m[3].w);
}

/* A battle shell prim's depth in PSX mode: the mean of its corners' w, the key
 * retail links it by, so one quad's whole area sorts as that mean. Twin of
 * engine-render's prim_mean_depth; -1 where it keeps the per-pixel depth. */
uniform float u_prim_mean_depth;
/* The view depth place of the way through an ordering-table entry. SZ saturates
 * at 0xFFFF, so every triangle past it links at one entry; from there on an
 * entry takes the room of 256, its links the far half and the ground grid the
 * near one, on a battle frame (engine-render's prim_entry_w). */
float primEntryW(int entry, float place) {
  int shift = int(u_prim_near.z);
  int full = ((0x555 >> shift) * 3 * 0xFFFF) >> 14;
  if (entry < full || u_prim_near.y != 1.0) return (float(entry) + place) * float(4 << shift) / u_prim_near.y;
  return (float(full) + 256.0 * (float(entry - full) + 0.5 + 0.5 * place)) * float(4 << shift) / u_prim_near.y;
}
/* The depth of a primitive in a frame drawn by entry (setLinkEntries; twin of
 * engine-render's prim_link_entry_w): its integer ordering-table entry, stepped
 * back inside it by its place in the link order - base primitives linked
 * ahead of its draw, its own ordinal the fraction of a_prim_c0.w - since
 * AddPrim prepends and the first linked draws last. */
float primLinkEntryW(mat4 m, bool farCorner, int base) {
  int shift = int(u_prim_near.z);
  int z0 = primSz(m, a_prim_c0.xyz, u_prim_near.y);
  int z1 = primSz(m, a_prim_c1, u_prim_near.y);
  int z2 = primSz(m, a_prim_c2, u_prim_near.y);
  int sum = z0 + z1 + z2;
  int far = max(max(z0, z1), z2);
  int zsf = 0x555 >> shift;
  if (a_prim_c0.w > 3.5) {
    int z3 = primSz(m, a_prim_c3, u_prim_near.y);
    sum += z3;
    far = max(far, z3);
    zsf = 0x400 >> shift;
  }
  int entry = farCorner ? far >> (shift + 2) : (zsf * sum) >> 14;
  float ordinal = fract(a_prim_c0.w) * 2097152.0;
  float place = clamp((float(base) + ordinal + 0.5) / u_gte_sat.z, 0.0, 1.0);
  return primEntryW(entry, place);
}
/* The packet is a light-source Gouraud row's, which links at its mean whatever
 * the draw's word says (psx_blend::tsb_links_at_mean). Set from the packet's
 * page word ahead of the call. */
bool prim_links_at_mean = false;
float primMeanW(mat4 m, float vw) {
  if (u_prim_mean_depth < 0.5) return -1.0;
  int full = int(u_prim_mean_depth + 0.5);
  /* An instanced run's instance carries its own link word above its cue
   * mode in a_inst_m3.w (TmdRenderer._instanceRun); the run shares the
   * uniform's order bits. */
  if (u_instanced == 1) full = full % 64 + 64 * (int(a_inst_m3.w + 0.5) / 4);
  /* Above the order bits, one more than the draw's link base
   * (LINK_WORD_STRIDE, TmdRenderer._meanWord). */
  int linked = full / 64;
  int word = full % 64 - 1;
  /* A clean frame keeps per-pixel depth but for DRAW_ORDER_NEAR_CLEAN (bit 2,
   * engine-render's clean arm of prim_mean_depth): each vertex tests depth ten
   * buckets nearer, so a seated NPC paints over the furniture it sits in. A
   * PSX frame whose meshes do not link (the dropped floor's frames) marks
   * the word with bit 16, which no link word carries, and takes this arm. */
  if (u_psx.z < 0.5 || (word & 16) != 0) {
    if (u_curve > 0.0 || (word & 4) == 0) return -1.0;
    return vw > 0.0 ? max(vw - 320.0 / 6.0, 1.0) : -1.0;
  }
  if (a_prim_c0.w < 2.5) return -1.0;
  /* The ground grid's one entry in a frame drawn by entry: what links past it
   * paints first and the grid covers it. Its tiles stand in front of the entry's
   * own links, the first linked nearest (engine-render's far_pinned_entry_depth). */
  if (u_far_slice == 1 && linked > 0 && u_gte_sat.z > 0.0) {
    float tile = min((fract(a_prim_c0.w) * 2097152.0 + 0.5) / 4096.0, 1.0);
    return primEntryW(0x3FEC >> int(u_prim_near.z), tile - 1.0);
  }
  /* Each corner as the GTE's SZ holds it: one behind the eye counts as 0. */
  float w0 = max((m * vec4(a_prim_c0.xyz, 1.0)).w, 0.0);
  float w1 = max((m * vec4(a_prim_c1, 1.0)).w, 0.0);
  float w2 = max((m * vec4(a_prim_c2, 1.0)).w, 0.0);
  float sum = w0 + w1 + w2;
  float far = max(max(w0, w1), w2);
  float n = 3.0;
  if (a_prim_c0.w > 3.5) {
    float w3 = max((m * vec4(a_prim_c3, 1.0)).w, 0.0);
    sum += w3;
    far = max(far, w3);
    n = 4.0;
  }
  /* u_prim_mean_depth - 1 is the draw's DRAW_ORDER_* word (engine-render's
   * prim_mean_depth): bit 0 the farthest corner, bit 1 ten buckets nearer,
   * bit 3 twenty buckets deeper. */
  int order = word & 3;
  bool atFar = (order & 1) != 0 && !prim_links_at_mean;
  float w = atFar ? far : sum / n;
  if (linked > 0 && u_gte_sat.z > 0.0) w = primLinkEntryW(m, atFar, linked - 1);
  if (order >= 2) {
    float near = 320.0 / (u_curve > 0.0 ? u_curve : 6.0);
    if (u_curve <= 0.0 && linked > 0) near = 10.0 * float(4 << int(u_prim_near.z)) / u_prim_near.y;
    w = max(w - near, 1.0);
  }
  /* Bit 3, twenty buckets deeper (DRAW_ORDER_FAR_BUCKETS): a battle ghost's
   * table offset, twenty 16-SZ battle slots; staged on battle ghosts only. */
  if ((word & 8) != 0) w += 320.0;
  return w;
}

/* The flat bucket's representative w for a continent cell (the w whose
 * normalised depth overworldFlatDepth writes), or -1 where it keeps the
 * per-pixel depth. Same gate and same key as overworldFlatDepth. */
float overworldFlatW(mat4 m, vec4 fa, vec4 fb) {
  if (u_curve <= 0.0 || fa.z <= fa.x) return -1.0;
  float w0 = (m * vec4(fa.x, fb.x, fa.y, 1.0)).w;
  float w1 = (m * vec4(fa.z, fb.y, fa.y, 1.0)).w;
  float w2 = (m * vec4(fa.x, fb.z, fa.w, 1.0)).w;
  float w3 = (m * vec4(fa.z, fb.w, fa.w, 1.0)).w;
  int sz = clamp(int(floor(max(max(w0, w1), max(w2, w3)) * u_curve + 0.5)), 0, 0xFFFF);
  return (float((sz >> 5) + 14) * 32.0 + 32.0) / u_curve;
}

/* The field ground pass's far bucket - the GLSL twin of engine-render's
 * field_far_bucket_depth (legaia_engine_core::field_ground::flat_refs).
 * Retail links a field ground cell without the object-grid sort bit 0x8000
 * into the ordering table's fixed far bucket, so every other primitive
 * paints over it; a sloped such cell carries a swapped x pair (fa.x > fa.z).
 * Off the overworld only (u_curve 0); the FS moves the marked depth. */
/* The field ground's depth rule off retail's vantage - the twin of
 * engine-render's ground_drop word (field_view_window::field_ground_drop,
 * play_render_ground_drop -> setGroundDrop). 0 (the GL default, and every
 * page but the play page) keeps the buckets below; a drop depth-tests each
 * flat bucketed cell as the plane that many units under it
 * (fieldDroppedFloorW), so a face buried under the floor does not paint
 * over it from a camera retail never had. */
uniform float u_ground_drop;
/* Off retail's vantage every far-bucket cell, sloped included, leaves the
 * slice for the dropped floor (fieldDroppedFloorScale). */
bool fieldFarBucket(vec4 fa) {
  return u_curve <= 0.0 && u_ground_drop <= 0.0 && fa.x > fa.z;
}
/* A flat far-bucket cell carries a swapped z pair (fa.y > fa.w) and goes into
 * the same far slice, so a decal authored under the floor plane paints over
 * it as it does over retail's far bucket (engine-scene field_ground::flat_refs). */
bool fieldFlatFarBucket(vec4 fa) {
  return u_curve <= 0.0 && u_ground_drop <= 0.0 && fa.y > fa.w && fa.x <= fa.z;
}

vec4 overworldFlatDepth(vec4 clip, mat4 m, vec4 fa, vec4 fb) {
  if (u_curve <= 0.0 || fa.z <= fa.x || clip.w <= 0.0) return clip;
  float w0 = (m * vec4(fa.x, fb.x, fa.y, 1.0)).w;
  float w1 = (m * vec4(fa.z, fb.y, fa.y, 1.0)).w;
  float w2 = (m * vec4(fa.x, fb.z, fa.w, 1.0)).w;
  float w3 = (m * vec4(fa.z, fb.w, fa.w, 1.0)).w;
  int sz = clamp(int(floor(max(max(w0, w1), max(w2, w3)) * u_curve + 0.5)), 0, 0xFFFF);
  int bucket = (sz >> 5) + 14;
  float repW = (float(bucket) * 32.0 + 32.0) / u_curve;
  vec2 ab = depthAffine(m);
  return vec4(clip.x, clip.y, (ab.x + ab.y / repW) * clip.w, clip.w);
}

/* The field ground pass's sorted cells - the GLSL twin of engine-render's
 * field_sorted_cell_depth. FUN_801F6D48 links a cell carrying the object-grid
 * sort bit 0x8000 at (max corner SZ >> 5) + 2, two buckets behind its
 * farthest corner, so every primitive whose own bucket is nearer paints over
 * it (a rock sunk below a raised floor tier shows its buried faces). An
 * unmarked cell has x0 < x1 and z0 < z1; the field frame's SZ is clip w times
 * the base matrix's scale 6. The representative w, or -1 where the vertex
 * keeps its per-pixel depth. Off the overworld only (u_curve 0). */
const float FIELD_SZ_PER_W = 6.0;
/* The eye of projection m in its object space: the point its clip x, y and w
 * rows all map to zero - engine-render's eye_of_matrix. */
vec3 eyeOfMatrix(mat4 m) {
  vec4 r0 = vec4(m[0][0], m[1][0], m[2][0], m[3][0]);
  vec4 r1 = vec4(m[0][1], m[1][1], m[2][1], m[3][1]);
  vec4 r3 = vec4(m[0][3], m[1][3], m[2][3], m[3][3]);
  vec3 c13 = cross(r1.xyz, r3.xyz);
  float det = dot(r0.xyz, c13);
  if (abs(det) < 1.0e-20) return vec3(0.0);
  return -(r0.w * c13 + r1.w * cross(r3.xyz, r0.xyz) + r3.w * cross(r0.xyz, r1.xyz)) / det;
}
/* Off retail's vantage (u_ground_drop > 0): the factor a bucketed cell's
 * view depth takes so it is depth-tested as the level plane u_ground_drop
 * units beyond its corner farthest from the eye, along each pixel's ray:
 * (h + drop) / d for an eye h from that corner and a vertex d from the eye's
 * height, d = h on a flat cell (legaia_engine_scene::field_ground::
 * dropped_floor_w / dropped_floor_ref, engine-render's
 * field_dropped_floor_depth); -1 on any other vertex. Every far-bucket cell
 * takes it, a sorted cell only when flat (a sloped one keeps its own
 * depth). py is the vertex's own height. A share of the inverse depth stays
 * the vertex's own (FREE_VANTAGE_FLOOR_OWN), which stands the near side of a
 * rise in front of the far one: they have one plane between them. */
float fieldDroppedFloorScale(mat4 m, vec4 fa, vec4 fb, float py) {
  if (u_ground_drop <= 0.0 || u_curve > 0.0) return -1.0;
  bool isFar = fa.y > fa.w || fa.x > fa.z;
  bool sorted = fa.z > fa.x && fa.w > fa.y;
  if (!(isFar || sorted)) return -1.0;
  bool isFlat = fb.x == fb.y && fb.x == fb.z && fb.x == fb.w;
  if (sorted && !isFlat) return -1.0;
  float e = eyeOfMatrix(m).y;
  float lo = min(min(fb.x, fb.y), min(fb.z, fb.w));
  float hi = max(max(fb.x, fb.y), max(fb.z, fb.w));
  float floorY = abs(hi - e) > abs(lo - e) ? hi : lo;
  float near = max(sign(floorY - e) * (py - e), 1.0) / (abs(floorY - e) + u_ground_drop);
  return 1.0 / mix(near, 1.0, 0.001953125);
}
float fieldSortedCellW(mat4 m, vec4 fa, vec4 fb) {
  if (u_curve > 0.0 || u_ground_drop > 0.0 || fa.z <= fa.x || fa.w <= fa.y) return -1.0;
  /* The emitter compares SZ1..SZ3 past its last RTPS, so the first corner,
   * (x0, z0), does not count. */
  float w1 = (m * vec4(fa.z, fb.y, fa.y, 1.0)).w;
  float w2 = (m * vec4(fa.x, fb.z, fa.w, 1.0)).w;
  float w3 = (m * vec4(fa.z, fb.w, fa.w, 1.0)).w;
  int sz = clamp(int(floor(max(w1, max(w2, w3)) * FIELD_SZ_PER_W + 0.5)), 0, 0xFFFF);
  /* A frame drawn by entry (u_gte_sat.z its primitive count): the ground
   * pass links after the actor lists and the decoration sweep, so a cell
   * stands behind every mesh primitive of its entry and ahead of the fog
   * sheets at its far edge. */
  float place = u_gte_sat.z > 0.0 ? 1.0 - 0.25 / u_gte_sat.z : 0.0;
  return (float((sz >> 5) + 2) + place) * 32.0 / FIELD_SZ_PER_W;
}
vec4 fieldSortedCellDepth(vec4 clip, mat4 m, vec4 fa, vec4 fb) {
  float repW = fieldSortedCellW(m, fa, fb);
  if (repW <= 0.0 || clip.w <= 0.0) return clip;
  vec2 ab = depthAffine(m);
  return vec4(clip.x, clip.y, (ab.x + ab.y / repW) * clip.w, clip.w);
}

/* The continent ground's depth cue - the GLSL twin of engine-render's
 * overworld_ground_cue (legaia_engine_field::overworld_ground_cue). Retail's
 * ground emitter (FUN_801F89B8) runs each cell's packet colour through DPCS
 * with IR0 = max(SZ1 - 0x5000, 0) >> 3, SZ1 the depth of the cell's corner
 * (x1, z0), toward the far colour 0x1000 its caller sets with the literal
 * SetFarColor(0x100, 0x100, 0x100). Same gate as overworldFlatDepth; one
 * value per cell, since every vertex carries the same corners. rgb in 0..1. */
vec3 overworldGroundCue(vec3 rgb, mat4 m, vec4 fa, vec4 fb) {
  if (u_curve <= 0.0 || fa.z <= fa.x) return rgb;
  float w1 = (m * vec4(fa.z, fb.y, fa.y, 1.0)).w;
  /* The map display's scale is 1 with a flag bit set (FLAT_TABLE_SCALE); the
   * cue steps a level every 256 of SZ, so it reads the depth unscaled. */
  float cueScale = u_curve == 1.0 + 1.0 / 4096.0 ? 1.0 : u_curve;
  int sz1 = clamp(int(floor(w1 * cueScale + 0.5)), 0, 0xFFFF);
  int ir0 = max(sz1 - 0x5000, 0) >> 3;
  ivec3 base = ivec3(floor(rgb * 255.0 + 0.5)) << 16;
  ivec3 ir = clamp(((ivec3(0x1000) << 12) - base) >> 12, ivec3(-0x8000), ivec3(0x7FFF));
  ivec3 mac = (base + ir * ir0) >> 12;
  return vec3(clamp(mac >> 4, ivec3(0), ivec3(255))) / 255.0;
}

in vec3 a_position;
/* One integer attribute for the texel address and the packet's CLUT / page
 * words: xy = the UV bytes (0..255 each), zw = CBA and TSB, sent as four
 * unsigned shorts (packUvCbaTsb in webgl-tmd.js). They share a slot because
 * the stage also reads gl_VertexID and gl_InstanceID, and a driver that
 * counts both against the sixteen-attribute minimum has room for fourteen
 * declared inputs. A byte widened to a float is exact, so the picture is the
 * one two separate streams drew. */
in uvec4 a_uv_cba_tsb;
/* Per-vertex PSX **packet colour**: rgb in 0..1 (normalised from u8, so the
 * neutral modulation word 0x80 arrives as 0.502), a = 1.0 textured /
 * 0.0 untextured.
 *
 * BOTH halves consult the rgb, for two different jobs: an untextured prim is
 * FILLED with it, a textured prim MODULATES its texel by it
 * (texel * colour / 128 - the PSX GPU's texture blend, which is the whole
 * of retail's field lighting). The alpha only says which.
 *
 * A mesh that binds no stream reads the renderer's default for the input
 * (_initAttribDefaults), the neutral 0x80 triple, so an un-coloured draw
 * is texel * 1.0. u_use_flat_colors gates only the untextured branch. */
in vec4 a_flat_rgba;
/* The continent ground's flat bucket-depth reference - the GLSL twin of
 * engine-render's overworld_flat_depth (legaia_engine_core::
 * overworld_draw_order). Each ground vertex carries its cell's
 * [x0, z0, x1, z1] / [y00, y10, y01, y11]; retail links the cell
 * (FUN_801F89B8) at (max corner SZ >> 5) + 14 of the ordering table the fog
 * sheets link into, so on the overworld (u_curve > 0) the whole cell draws
 * at that bucket's depth. Every other mesh reads zeros for both: x1 <= x0,
 * per-pixel depth. */
in vec4 a_ground_ref_xz;
in vec4 a_ground_ref_y;
/* Smoothed per-vertex normal (object space) for the opt-in dynamic light -
 * the twin of the native VRAM mesh's normal stream (legaia_tmd::mesh::
 * compute_smooth_normals; JS twin computeSmoothNormals in webgl-tmd.js).
 * Bound only while dynamic lighting is on; unbound it reads zeros, which the
 * light treats as "use the facet normal". */
in vec3 a_normal;

/* Affine (screen-linear) UV and gouraud colour, as the PSX rasteriser and
 * native's @interpolate(linear) draw them. Centroid-sampled: on the MSAA
 * canvas a pixel the primitive only partly covers is shaded at the pixel
 * centre, which can lie outside it, and the UV extrapolated there read the
 * texel past the primitive's own - on the battle ground grid, the VRAM zeros
 * round the tile's (192..255) window, palette entry 0, a thin bright line
 * along every grid seam. A single-sample target (PSX mode) shades at the
 * centre either way. GLSL ES 3.00 has no
 * noperspective, so each is written premultiplied by clip w alongside w
 * itself; perspective-correct interpolation of (a * w) / w is the
 * screen-linear interpolation of a. The fragment shader divides. */
centroid out vec2 v_uv_pw;
centroid out vec4 v_flat_rgba_pw;
centroid out float v_affine_w;
/* The vertex's corner of its primitive, one-hot (primCornerWeight), w-premultiplied
 * like the UV: screen-linear, the fragment's barycentric weights, which keep
 * PSX mode's texel row inside the primitive. */
centroid out vec4 v_prim_bary_pw;
/* 1 in a headset: texels and colours follow the surface instead of the
 * screen (the screen-linear walk slides them as a head moves, and reads past
 * a primitive's own texels where it passes under the eye). */
uniform int u_true_texels;
flat out uvec2 v_cba_tsb;
out float v_fog_t;     /* distance-haze IR0 / 0x1000 (0..1) */
out float v_view_z;    /* perspective view depth (clip w) for the depth cue */
out float v_depth_w;   /* the w the log-depth write keys on (depth_w() reads it) */
/* 1 on a sloped far-bucket field ground cell (fieldFarBucket), 2 on a flat
 * one (fieldFlatFarBucket), 3 on either in a frame drawn by entry, else 0. */
flat out float v_far_bucket;
out vec3 v_normal;     /* object-space smoothed normal (dynamic light only) */
out vec3 v_obj_pos;    /* object-space position: the facet-normal fallback */
out vec3 v_world;      /* page-frame world position (enhanced lighting's point lights) */
flat out vec4 v_cue;   /* the draw's depth-cue word: u_cue, or the instance's */
uniform vec3 u_cue_far;
uniform vec4 u_grade;
uniform vec4 u_palette;
/* The packet-colour half: the prologue scripts' two 4C E6 ops
 * (FUN_801D8280 -> FUN_801D5E20) rewrite every baked colour word of every
 * resident TMD through the SCUS HSV pair, and composed the result depends on
 * the word's max alone: V = max(min(max, 0xF8) - 30, 0) ->
 * (V, V*246 >> 8, V*112 >> 8). Twin of the native prologue_sepia_word /
 * palette_collapse_prim. The ground kernel's runtime-emitted neutral
 * 0x80,0x80,0x80 words are not TMD words and stay neutral. prim is
 * normalised 0..1 here (the native twin works in 0..255 colour-byte units),
 * so neutral is 128/255. */
vec3 prologue_sepia_word(float m01) {
  float w = min(floor(m01 * 255.0 + 0.5), 248.0);
  float v = max(w - 30.0, 0.0);
  return vec3(v, floor(v * 246.0 / 256.0), floor(v * 112.0 / 256.0)) / 255.0;
}

/* A light-source row (TSB bit 0x0200) has no baked word: the mesh builder
 * fills in 0x80, which is no authored word and stays. */
vec3 palette_collapse_prim(vec3 prim, uint tsb) {
  const float NEUTRAL = 128.0 / 255.0;
  if ((tsb & 0x0200u) != 0u && abs(prim.r - NEUTRAL) < (0.5 / 255.0)
      && abs(prim.g - NEUTRAL) < (0.5 / 255.0)
      && abs(prim.b - NEUTRAL) < (0.5 / 255.0)) {
    return prim;
  }
  return prologue_sepia_word(max(prim.r, max(prim.g, prim.b)));
}
/* The primitive's corners in whole stage pixels, packet order, and how many
 * there are (PSX_INTERP_GLSL); 0 off the native target, and 5 for a
 * walk-ground cell (engine-render's PRIM_GROUND_CELL): four corners in its
 * emitter's order, which is not the order the corner record lists them in. */
flat out vec4 v_corner_x;
flat out vec4 v_corner_y;
flat out int v_prim_n;
/* 1 when the vertex stage already ran the depth cue on the corner colour. */
flat out int v_cued;
/* The overworld's winding verdict on the unbent corners
 * (overworldUnbentWinding): 1 skips the fragment stage's own test. */
flat out int v_wound;
/* The fragment stage's NCLIP word (see there), read here for the overworld's
 * unbent winding. */
uniform int u_nclip_cull;
/* A clean battle frame's effects over the stage (webgl-stage-keys.js): 0 off, 1
 * the stage's key pass, 2 an effect draw linked at its corners' mean, 3 one
 * linked at its farthest corner (DRAW_ORDER_FAR_CORNER). */
uniform int u_stage_link;
/* The w the primitive links at, and its corners' clip w beside their clip x
 * and y in v_corner_x / v_corner_y, which a clean frame leaves unused
 * (v_prim_n is 0). */
flat out float v_stage_link_w;
flat out vec4 v_corner_w;

/* engine-render's stage_link_depth, as a w. */
void stageLink(mat4 m, float own_w) {
  v_stage_link_w = own_w;
  if (a_prim_c0.w < 2.5) return;
  vec4 c0 = m * vec4(a_prim_c0.xyz, 1.0);
  vec4 c1 = m * vec4(a_prim_c1, 1.0);
  vec4 c2 = m * vec4(a_prim_c2, 1.0);
  bool quad = a_prim_c0.w > 3.5;
  vec4 c3 = quad ? m * vec4(a_prim_c3, 1.0) : c2;
  v_corner_x = vec4(c0.x, c1.x, c2.x, c3.x);
  v_corner_y = vec4(c0.y, c1.y, c2.y, c3.y);
  v_corner_w = vec4(c0.w, c1.w, c2.w, c3.w);
  vec4 z = max(v_corner_w, 0.0);
  v_stage_link_w = quad ? (z.x + z.y + z.z + z.w) / 4.0 : (z.x + z.y + z.z) / 3.0;
  if (u_stage_link == 3) v_stage_link_w = max(max(z.x, z.y), max(z.z, z.w));
}

/* One corner where the GTE put it, before the overworld bend, as clip xy / w
 * (snapped in PSX mode); z < 0 for one with no screen position. engine-render's
 * unbent_corner_ndc. */
vec3 unbentCornerNdc(mat4 m, vec3 c) {
  vec4 clip = m * vec4(c, 1.0);
  if (u_gte_sat.x > 0.0 && u_gte_sat.y > 0.0) clip = gteSaturateClip(clip, gteEyePoint(m, c, false));
  if (clip.w <= 0.0) return vec3(0.0, 0.0, -1.0);
  if (u_psx.z >= 0.5) clip = psxSnapStage(clip);
  return vec3(clip.xy / clip.w, 1.0);
}

/* frontFacing() of the triangle a b c as a signed area (> 0 front). */
float ndcTurn(vec2 a, vec2 b, vec2 c) {
  return (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
}

/* engine-render's overworld_unbent_winding: the kingdom overworld's leaves
 * (PROT 0901) test NCLIP on the unbent corners and bend SY after it, so under
 * the NCLIP pass and an overworld bend the record's corners are judged here -
 * 0 leaves it to the fragment's frontFacing(), 1 keeps the primitive (both of
 * a quad's halves), 2 rejects it. An edge-on half stays the fragment's. */
int overworldUnbentWinding(mat4 m, bool ground) {
  if (u_nclip_cull < 2 || ground || a_prim_c0.w < 2.5 || u_curve <= 0.0
      || u_curve == 1.0 + 1.0 / 4096.0) return 0;
  vec3 at[4] = vec3[4](a_prim_c0.xyz, a_prim_c1, a_prim_c2, a_prim_c3);
  for (int k = 0; k < (a_prim_c0.w > 3.5 ? 4 : 3); k++) at[k] = unbentCornerNdc(m, at[k]);
  vec3 a = at[0], b = at[1], c = at[2], d = a_prim_c0.w > 3.5 ? at[3] : at[2];
  if (min(min(a.z, b.z), min(c.z, d.z)) < 0.0) return 0;
  /* The pass drops the front-facing copy (retail's back face). */
  float t0 = ndcTurn(a.xy, b.xy, c.xy);
  bool keep = t0 < 0.0;
  bool edge = t0 == 0.0;
  if (a_prim_c0.w > 3.5) {
    float t1 = ndcTurn(b.xy, d.xy, c.xy);
    keep = keep || t1 < 0.0;
    edge = edge || t1 == 0.0;
  }
  if (keep) return 1;
  return edge ? 0 : 2;
}

/* One corner on the snapped stage; z < 0 for one with no screen position. */
vec3 cornerStage(mat4 m, vec3 c, bool ground) {
  vec4 clip = m * vec4(c, 1.0);
  if (u_gte_sat.x > 0.0 && u_gte_sat.y > 0.0) {
    vec3 e = gteEyePoint(m, c, ground);
    clip = gteSaturateClip(clip, e);
    clip.y -= overworldCurveRows(e.z * (u_curve > 0.0 ? u_curve : 1.0) / u_gte_sat.x) * (2.0 / 240.0) * clip.w;
  } else {
    clip = overworldCurve(clip);
  }
  if (clip.w <= 0.0) return vec3(0.0, 0.0, -1.0);
  vec4 s = psxSnapStage(clip);
  return vec3(floor((s.x / s.w * 0.5 + 0.5) * psxStageW() + 0.5), floor((0.5 - s.y / s.w * 0.5) * 240.0 + 0.5), 1.0);
}

/* engine-render's overworld_ground_dropped (legaia_engine_field::
 * overworld_ground_link): the overworld ground emitter FUN_801F89B8 drops a
 * cell whose (x + 1, z) corner sits nearer than SZ 0x40, and one whose halves
 * both face away on the bent corners (NCLIP over (x+1,z), (x+1,z+1), (x,z+1)
 * above zero and over (x+1,z), (x,z), (x,z+1) below it, y-down stage
 * pixels). Overworld frames only (u_curve > 0). */
bool overworldGroundDropped(mat4 m, vec4 fa, vec4 fb) {
  if (u_curve <= 0.0 || fa == vec4(0.0)) return false;
  vec2 lo = min(fa.xy, fa.zw), hi = max(fa.xy, fa.zw);
  vec3 c1 = vec3(hi.x, fb.y - GROUND_SINK, lo.y);
  float sz = (u_gte_sat.x > 0.0 && u_gte_sat.y > 0.0)
    ? gteEyePoint(m, c1, true).z
    : (m * vec4(hi.x, fb.y, lo.y, 1.0)).w * u_curve;
  if (clamp(floor(sz), 0.0, 65535.0) < 64.0) return true;
  vec3 at[4] = vec3[4](vec3(lo.x, fb.x - GROUND_SINK, lo.y), c1,
    vec3(lo.x, fb.z - GROUND_SINK, hi.y), vec3(hi.x, fb.w - GROUND_SINK, hi.y));
  for (int k = 0; k < (u_curve > 0.0 ? 4 : 0); k++) at[k] = cornerStage(m, at[k], true);
  vec3 p0 = at[0], p1 = at[1], p2 = at[2], p3 = at[3];
  if (min(min(p0.z, p1.z), min(p2.z, p3.z)) < 0.0) return false;
  float first = (p3.x - p1.x) * (p2.y - p1.y) - (p2.x - p1.x) * (p3.y - p1.y);
  float second = (p0.x - p1.x) * (p2.y - p1.y) - (p2.x - p1.x) * (p0.y - p1.y);
  return first > 0.0 && second < 0.0;
}

/* engine-render's prim_corner_stage: the record's corners, or a ground cell's
 * four off its flat reference (whose far-bucket mark swaps one pair). */
void primCornerStage(mat4 m, bool ground) {
  v_prim_n = 0;
  int n = min(int(a_prim_c0.w + 0.25), 4);
  vec3 c0 = a_prim_c0.xyz, c1 = a_prim_c1, c2 = a_prim_c2, c3 = a_prim_c3;
  if (ground) {
    vec2 lo = min(a_ground_ref_xz.xy, a_ground_ref_xz.zw);
    vec2 hi = max(a_ground_ref_xz.xy, a_ground_ref_xz.zw);
    c0 = vec3(lo.x, a_ground_ref_y.x - GROUND_SINK, lo.y);
    c1 = vec3(hi.x, a_ground_ref_y.y - GROUND_SINK, lo.y);
    c2 = vec3(lo.x, a_ground_ref_y.z - GROUND_SINK, hi.y);
    c3 = vec3(hi.x, a_ground_ref_y.w - GROUND_SINK, hi.y);
    n = 4;
  }
  if (n < 3) return;
  vec3 at[4] = vec3[4](c0, c1, c2, c3);
  /* A run-time bound (above VS_SRC). */
  for (int k = 0; k < min(n, 4); k++) at[k] = cornerStage(m, at[k], ground);
  if (n == 3) at[3] = at[2];
  vec3 a = at[0], b = at[1], c = at[2], d = at[3];
  if (min(min(a.z, b.z), min(c.z, d.z)) < 0.0) return;
  v_corner_x = vec4(a.x, b.x, c.x, d.x);
  v_corner_y = vec4(a.y, b.y, c.y, d.y);
  v_prim_n = ground ? 5 : n;
}

/* Which corner of its primitive record the vertex is, one-hot - the twin of
 * engine-render's prim_corner_weight. A vertex with no single owner (or an
 * unbound record) weighs all ones, which no texel-row clamp moves. */
vec4 primCornerWeight() {
  /* The walk ground binds no corner record; its flat reference holds the
   * cell's corners, which tell a folded cell's halves apart (fragmentTri). */
  if (a_prim_c0.w < 2.5 && a_ground_ref_xz.xyz != vec3(0.0)) {
    bool hx = a_position.x > 0.5 * (a_ground_ref_xz.x + a_ground_ref_xz.z);
    bool hz = a_position.z > 0.5 * (a_ground_ref_xz.y + a_ground_ref_xz.w);
    return vec4(!hx && !hz, hx && !hz, !hx && hz, hx && hz);
  }
  if (a_prim_c0.w < 2.5) return vec4(1.0);
  if (a_position == a_prim_c0.xyz) return vec4(1.0, 0.0, 0.0, 0.0);
  if (a_position == a_prim_c1) return vec4(0.0, 1.0, 0.0, 0.0);
  if (a_position == a_prim_c2) return vec4(0.0, 0.0, 1.0, 0.0);
  if (a_prim_c0.w > 3.5 && a_position == a_prim_c3) return vec4(0.0, 0.0, 0.0, 1.0);
  return vec4(1.0);
}

void main() {
  bool inst = u_instanced == 1;
  mat4 model = inst
    ? mat4(vec4(a_inst_m0.xyz, 0.0), vec4(a_inst_m1.xyz, 0.0), vec4(a_inst_m2.xyz, 0.0), vec4(a_inst_m3.xyz, 1.0))
    : u_model;
  if (u_instanced == 2) model[3] = vec4(a_inst_m3.xyz, 1.0);
  /* A merged part run's part and model (u_gte_draw 3); nothing is fetched on
   * any other draw. */
  bool partRun = u_gte_draw == 3;
  int partRow = 0;
  if (partRun) {
    partRow = gl_VertexID / max(u_part_verts, 1);
    model = mat4(texelFetch(u_gte_inst, ivec2(5, partRow), 0),
                 texelFetch(u_gte_inst, ivec2(6, partRow), 0),
                 texelFetch(u_gte_inst, ivec2(7, partRow), 0),
                 texelFetch(u_gte_inst, ivec2(8, partRow), 0));
  }
  /* The draw's clip matrix: its whole registers under a GTE camera
   * (u_gte_draw), the f32 product otherwise - engine-render's staged mvp. */
  mat4 drawMvp = u_gte_draw == 1 ? u_gte_mvp : u_mvp * model;
  bool gteDraw = u_gte_draw == 1;
  /* Nested, not one && chain: a compiler may evaluate the chain's operands
   * eagerly, and a draw that is not an instanced run under the GTE camera
   * fetches nothing from u_gte_inst. */
  if (inst && u_gte_draw == 2) {
    if (texelFetch(u_gte_inst, ivec2(4, LEGAIA_INST_ROW), 0).x > 0.5) {
      drawMvp = mat4(texelFetch(u_gte_inst, ivec2(0, LEGAIA_INST_ROW), 0),
                     texelFetch(u_gte_inst, ivec2(1, LEGAIA_INST_ROW), 0),
                     texelFetch(u_gte_inst, ivec2(2, LEGAIA_INST_ROW), 0),
                     texelFetch(u_gte_inst, ivec2(3, LEGAIA_INST_ROW), 0));
      gteDraw = true;
    }
  }
  if (partRun) {
    if (texelFetch(u_gte_inst, ivec2(4, partRow), 0).x > 0.5) {
      drawMvp = mat4(texelFetch(u_gte_inst, ivec2(0, partRow), 0),
                     texelFetch(u_gte_inst, ivec2(1, partRow), 0),
                     texelFetch(u_gte_inst, ivec2(2, partRow), 0),
                     texelFetch(u_gte_inst, ivec2(3, partRow), 0));
      gteDraw = true;
    }
  }
  /* The fourth lane's mode, below the instance's link word (primMeanW). */
  v_cue = inst ? vec4(a_inst_m0.w, a_inst_m1.w, a_inst_m2.w, float(int(a_inst_m3.w + 0.5) % 4)) : u_cue;
  vec4 world_pos = model * vec4(a_position, 1.0);
  v_world = world_pos.xyz;
  v_cba_tsb = a_uv_cba_tsb.zw;
  vec4 flat_rgba = vec4(overworldGroundCue(a_flat_rgba.rgb, drawMvp,
                                        a_ground_ref_xz, a_ground_ref_y),
                     a_flat_rgba.a);
  /* Distance haze (u_fog_enable): retail's IR0 = (SZ - 0x5000) >> 3,
   * saturating at 0x1000, with SZ stood in from the XZ distance to the
   * virtual walk focus (see the uniform block). */
  if (u_fog_enable == 1) {
    float dx = world_pos.x - u_fog_origin.x;
    float dz = world_pos.z - u_fog_origin.z;
    float sz = u_haze_eye_z + u_haze_scale * sqrt(dx * dx + dz * dz);
    v_fog_t = clamp((sz - 20480.0) / 32768.0, 0.0, 1.0);
  } else if (u_fog_enable == 2) {
    v_fog_t = clamp(u_haze_ir0, 0.0, 1.0);
  } else {
    v_fog_t = 0.0;
  }
  gl_Position = overworldFlatDepth(overworldCurve(gteDraw ? drawMvp * vec4(a_position, 1.0) : u_mvp * world_pos), drawMvp,
                                   a_ground_ref_xz, a_ground_ref_y);
  gl_Position = fieldSortedCellDepth(gl_Position, drawMvp,
                                     a_ground_ref_xz, a_ground_ref_y);
  /* After the overworld bend, as native snaps after its curve: retail bends
   * SY before the packet is written. Identity while u_psx.z is 0. */
  /* A corner behind the eye the GTE seats on screen (gteSaturateClip): its
   * depth word is the nearest, as engine-render's gte_saturate_prim writes it,
   * unless the draw links at its primitive's mean (primMeanW). */
  /* The depth cue on the packet's corner colour, as DPCS runs it before the
   * GPU interpolates: engine-render's cue_at_vertex / vertex_ir0. A ramp reads
   * the corner's own floored SZ (the battle grid's SZ >> 2). Every PSX-mode
   * draw, textured or not, bar what the palette law holds; the fragment stage cues the
   * rest. */
  v_cued = 0;
  /* A light-source row (TSB bit 0x200, field_lit_mesh::tag_lit_rows) under
   * the dispatcher's raised weight alone (no ramp, IR0 1: v_cue.w 2) keeps the
   * lit colour as its leaf writes it: engine-render's raised_cue_skipped. */
  bool cueRaised = v_cue.w > 1.5 && v_cue.z * 4096.0 < 1.5;
  bool raisedSkip = cueRaised && (a_uv_cba_tsb.w & 0x0200u) != 0u;
  /* The palette law's draws take the raised weight alone (engine-render's
   * cue_weight_raised): the prologue's nodes stage none of their own. */
  bool cueAtVertex = u_psx.z >= 0.5 && v_cue.w >= 0.5 && (u_palette.w <= 0.5 || cueRaised);
  /* Palette mode: retail rewrote the resident colour words, so the gold law
   * runs on each corner's word and the GPU interpolates the results. An
   * untextured prim is its colour word, with no neutral exemption; a
   * runtime-emitted packet (TSB bit 0x0800 on a textured prim) is outside
   * the rewrite, and so is a walk-ground cell's, its kernel's. Twin of
   * engine-render's vertex stages. */
  if (u_palette.w > 0.5) {
    if (a_flat_rgba.a < 0.5) {
      flat_rgba.rgb = prologue_sepia_word(max(flat_rgba.r, max(flat_rgba.g, flat_rgba.b)));
    } else if ((a_uv_cba_tsb.w & 0x0800u) == 0u && a_ground_ref_xz == vec4(0.0)) {
      flat_rgba.rgb = palette_collapse_prim(flat_rgba.rgb, a_uv_cba_tsb.w);
    }
  }
  /* A corner whose colour carries its own cue (a Rot-dimmed battle limb:
   * retail hands its object the Rot colour word and blend in place of the
   * body's) marks its alpha a quarter off the textured / untextured value
   * (0.75 / 0.25, both on their side of 0.5): no draw cue, at either stage.
   * Twin of engine-render's VERTEX_CUE_SKIP. */
  bool cueSkip = a_flat_rgba.a > 0.125 && a_flat_rgba.a < 0.875;
  if (cueSkip && u_palette.w <= 0.5) {
    v_cued = 1;
  } else if (cueAtVertex && raisedSkip) {
    v_cued = 1;
  } else if (cueAtVertex) {
    mat4 m = drawMvp;
    float z = (m * vec4(a_position, 1.0)).w;
    if (u_gte_sat.x > 0.0 && u_gte_sat.y > 0.0) z = gteEyePoint(m, a_position, false).z / u_gte_sat.x;
    /* A corner behind the eye reads depth zero: a draw's one IR0, staged as a
     * ramp topped at the eye, holds over a packet the GTE clamp folded. */
    z = max(z, 0.0);
    float ir = clamp((z - v_cue.x) / max(v_cue.y - v_cue.x, 1.0), 0.0, 1.0) * v_cue.z;
    float w12 = floor(ir * 4096.0 + 0.02);
    if (w12 > 0.0) {
      /* The palette law's word carries the grade already. */
      vec3 near = u_palette.w > 0.5 ? flat_rgba.rgb : mix(flat_rgba.rgb, flat_rgba.rgb * u_grade.rgb, u_grade.a);
      vec3 c = floor(clamp(near, 0.0, 1.0) * 255.0 + 0.5);
      vec3 f = floor(clamp(u_cue_far, 0.0, 1.0) * 255.0 + 0.5);
      vec3 inner = floor((f - c) * 16.0 * w12 / 4096.0);
      flat_rgba.rgb = clamp(floor((c * 16.0 + inner) / 16.0), 0.0, 255.0) / 255.0;
    }
    v_cued = 1;
  }
  bool seatedCorner = false;
  bool groundCell = a_ground_ref_xz.xyz != vec3(0.0);
  v_prim_n = 0;
  if (u_psx.z >= 1.5) primCornerStage(drawMvp, groundCell);
  if (u_psx.z >= 0.5) {
    if (gl_Position.w > 0.0 || primReachesFront(drawMvp) || (u_far_slice != 0 && a_prim_c0.w > 2.5)) {
      seatedCorner = gl_Position.w <= 0.0 && u_gte_sat.x > 0.0 && u_gte_sat.y > 0.0;
      if (u_gte_sat.x > 0.0 && u_gte_sat.y > 0.0) {
        /* The GTE's point of the unbent vertex, then the bend's whole rows. */
        vec3 p = vec3(a_position.x, a_position.y - (groundCell ? GROUND_SINK : 0.0), a_position.z);
        vec3 e = gteEyePoint(drawMvp, p, groundCell);
        gl_Position = gteSaturateClip(gl_Position, e);
        gl_Position.y -= overworldCurveRows(e.z * (u_curve > 0.0 ? u_curve : 1.0) / u_gte_sat.x)
          * (2.0 / 240.0) * gl_Position.w;
      }
    }
    gl_Position = psxSnapStage(gl_Position);
  }
  /* The native target's pixel centre (engine-render's psx_native_centre):
   * half a stage pixel down and right, so this rasteriser's pixel centre is
   * the GPU's integer sample point. */
  if (u_psx.z >= 1.5 && gl_Position.w > 0.0) {
    gl_Position.x += u_gte_sat.w > 0.0 ? gl_Position.w / u_gte_sat.w : gl_Position.w / 320.0;
    gl_Position.y -= gl_Position.w / 240.0;
    /* The fill rule's tie, a fraction of a row up (PSX_NATIVE_TIE_ROWS):
     * only on a frame drawn the right way up, where the tie needs it. */
    if (u_flip_y == 0) gl_Position.y += gl_Position.w * (2.0 / 240.0) * ${glslFloat(PSX_NATIVE_TIE_ROWS)};
  }
  /* A rejected primitive parks every corner on one point outside the clip
   * volume: no area, nothing rasterised. */
  if (primNearRejected(drawMvp, u_psx.z < 0.5) || maskedFlatQuadDropped(drawMvp, a_uv_cba_tsb.w, u_psx.z < 0.5))
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
  v_wound = overworldUnbentWinding(drawMvp, groundCell);
  if (v_wound == 2 || (groundCell && overworldGroundDropped(drawMvp, a_ground_ref_xz, a_ground_ref_y)))
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
  /* Upside down for a flipped scene pass (u_flip_y), after every rule that
   * places the corner on the screen. */
  if (u_flip_y != 0) gl_Position.y = -gl_Position.y;
  v_view_z = gl_Position.w;
  float affineW = u_true_texels != 0 ? 1.0 : gl_Position.w;
  v_affine_w = affineW;
  v_uv_pw = vec2(a_uv_cba_tsb.xy) * affineW;
  v_prim_bary_pw = primCornerWeight() * affineW;
  v_flat_rgba_pw = flat_rgba * affineW;
  /* The log-depth write's w (LOG_DEPTH_GLSL): the flat bucket's
   * representative w on a continent cell, the vertex's own clip w elsewhere.
   * Perspective interpolation of w is exact. */
  float flatW = overworldFlatW(drawMvp, a_ground_ref_xz, a_ground_ref_y);
  if (flatW <= 0.0) flatW = fieldSortedCellW(drawMvp, a_ground_ref_xz, a_ground_ref_y);
  /* A ground cell carries its own bucket (above, or the far bucket). */
  prim_links_at_mean = (a_uv_cba_tsb.w & 0x4200u) == 0x4200u;
  if (flatW <= 0.0 && a_ground_ref_xz == vec4(0.0)) flatW = primMeanW(drawMvp, gl_Position.w);
  v_depth_w = flatW > 0.0 ? flatW : gl_Position.w;
  if (seatedCorner && flatW <= 0.0) v_depth_w = 1.0;
  /* A PSX-mode primitive linked at its mean takes that depth whole, so no
   * near plane trims it: engine-render's prim_mean_depth writes it over every
   * corner's z. The fragment writes it here (v_depth_w); a corner nearer than
   * the plane only has to stay inside the volume. */
  if (flatW > 0.0 && u_psx.z >= 0.5 && gl_Position.w > 0.0)
    gl_Position.z = max(gl_Position.z, -gl_Position.w);
  /* Off retail's vantage a bucketed cell is depth-tested as the level floor a
   * few units beyond it (fieldDroppedFloorScale). A plane is affine in 1/w on
   * screen, not in w, once its scale differs from corner to corner, so the
   * varying carries the inverse scale, negated to say so: over the fragment's
   * own 1/w it is the plane's inverse depth (depth_w). */
  float dropS = fieldDroppedFloorScale(drawMvp, a_ground_ref_xz, a_ground_ref_y, a_position.y);
  if (dropS > 0.0 && gl_Position.w > 0.0) {
    vec2 dab = depthAffine(drawMvp);
    gl_Position.z = (dab.x + dab.y / (gl_Position.w * dropS)) * gl_Position.w;
  }
  if (dropS > 0.0) v_depth_w = gl_Position.w > 0.0 ? -1.0 / dropS : -1.0;
  float liftOriginW = (drawMvp)[3].w;
  float liftE = liftOriginW > 0.0 ? (u_instanced == 2 ? a_inst_m3.w : u_depth_lift) / liftOriginW : 0.0;
  if (liftE > 0.0 && liftE < 0.5 && gl_Position.w > 0.0) {
    vec2 lab = depthAffine(drawMvp);
    float nearW = gl_Position.w * (1.0 - liftE);
    gl_Position.z += lab.y * (1.0 / nearW - 1.0 / gl_Position.w) * gl_Position.w;
    v_depth_w *= dropS > 0.0 ? 1.0 / (1.0 - liftE) : 1.0 - liftE;
  }
  /* A sky copy takes its layer's depth in the fragment stage; the camera's own
   * near and far planes do not cut it, only the eye does (its pinned matrix in
   * engine-render has no camera depth row left). */
  if (u_far_slice > 1) gl_Position.z = 0.0;
  v_far_bucket = fieldFarBucket(a_ground_ref_xz) ? 1.0
    : (fieldFlatFarBucket(a_ground_ref_xz) ? 2.0 : 0.0);
  if (v_far_bucket > 0.5 && u_gte_sat.z > 0.0) v_far_bucket = 3.0;
  if (u_far_slice == 1 && flatW > 0.0) v_far_bucket = 4.0;
  v_normal = a_normal;
  v_obj_pos = a_position;
  v_stage_link_w = 0.0;
  v_corner_w = vec4(0.0);
  if (u_stage_link != 0) stageLink(drawMvp, gl_Position.w);
  /* The SSAO pre-pass's viewport holds the picture and the band round it (the
   * native ssao_widen): the picture's own pixels keep their places. */
  if (u_gbuf_guard > 0) gl_Position.xy *= u_psx.xy / (u_psx.xy + 2.0 * float(u_gbuf_guard));
}
`;

const FS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;

uniform usampler2D u_vram;
/* When non-zero, render transparent samples as opaque (with a tinted
 * fallback so they're visible). Used by the assembled top-view map where
 * CLUT collisions are expected and discarded fragments leave holes. */
uniform int u_no_discard;
/* Non-zero: the world overview's distance haze runs (v_fog_t = IR0). */
uniform int u_fog_enable;
/* When non-zero, the hybrid path is active: vertices whose a_flat_rgba.a < 0.5
 * are untextured (flat/gouraud) prims and are FILLED from v_flat_rgba.rgb
 * instead of sampling VRAM. Default 0 → a mesh with no untextured half never
 * takes that branch. It does NOT gate the textured path's packet-colour
 * modulation, which is unconditional (retail's law) and neutral by default. */
uniform int u_use_flat_colors;
/* PSX semi-transparency (ABE) pass selector, mirroring the retail GPU:
 *   -1 legacy       - draw everything opaque (a single-mesh draw that has
 *                     turned its blend pass off: semiTwoPass = false).
 *    0 opaque pass  - draw opaque fragments only; DEFER the blending ones
 *                     (discard) for the blend pass to re-draw.
 *    1 blend pass   - draw ONLY the deferred fragments (caller has GL
 *                     blending configured per ABR mode).
 * A fragment blends when its prim's ABE bit (TSB bit 15, packed by the mesh
 * builders) is set AND - for textured prims - the sampled texel's own STP
 * bit is set: STP=0 texels draw opaque even inside a semi-transparent prim.
 * Untextured (flat-colour) prims have no STP; the whole prim blends. */
uniform int u_semi_pass;
/* The blend pass's ABR mode when PSX mode runs the GPU's 5-bit arithmetic
 * (TmdRenderer._setSemiBlend stages it with that mode's blend state), -1
 * otherwise: the pass then writes F and the blend state its factor. */
uniform int u_semi_mode;
/* 1 = the draw's colour word forces ABE on every prim (FUN_80043390's
 * primitive-flag byte, field-VM 4C D6); the blend mode is the pass's. */
uniform int u_force_semi;
/* Distance haze far colour over 128 (retail SetFarColor): 0x100 / 128 = 2.0
 * for the continent ground, 0xD0 / 128 for a decoration. */
uniform float u_haze_far;
/* After-image ("ghost") pass: rgb = tint, a = intensity. When a > 0 the
 * fragment collapses to a tinted-luminance silhouette of the lit texel -
 * the caller draws it additively over the opaque pose (the retail arts
 * trail is a delayed mesh copy drawn as a PSX ABE additive prim). a == 0
 * (the GL uniform default) leaves every existing draw untouched. */
uniform vec4 u_ghost;
/* Prologue colour grade: rgb = multiply tint, a = strength (0 = identity -
 * the GL default, so every existing draw is untouched). Mirrors the engine's
 * set_color_grade (World::scene_color_grade, the opdeene/opstati/opurud
 * sepia). Applied to the NEAR term only, per the retail DPCS order. */
uniform vec4 u_grade;
/* Prologue depth-cue ramp (World::scene_depth_cue -> the native renderer's
 * set_depth_cue_ramp): x = near_z, y = far_z, z = max_ir0, w = enable
 * (0 = off, the GL default). Retail's GTE DPCS runs on the packet colour
 * BEFORE the texel multiply, so a textured prim's far term is
 * texel * far_colour and an untextured prim pulls to the far colour
 * directly - mirrored here with ir0(z) = clamp((z-near)/(far-near),0,1)
 * * max_ir0 over the perspective view depth. REF: FUN_8002735C
 * The word itself is u_cue, declared in the vertex stage, which hands it (or
 * an instance's) down as v_cue. */
uniform vec3 u_cue_far;   /* DPCS far colour, linear 0..1 */
/* Prologue PALETTE-COLLAPSE grade: rgb = the op-4C 12 global screen tint,
 * w = enable (0 = off, the GL default, so every existing draw is untouched).
 * The twin of the native renderer's set_palette_grade
 * (crates/engine-render/src/shaders.rs palette_law_word /
 * palette_collapse_prim) - the gold grade's true altitude: retail rewrites
 * the scene's uploaded CLUT entries and TMD packet words at load, so the law
 * applies per decoded texel and per packet colour rather than as a pixel
 * multiply. While it is on, the packet words take the 4C E6 sepia rewrite
 * (prologue_sepia_word; u_grade plays no part), the screen tint is the whole-pixel
 * term, and the view-depth cue ramp is inert - every render node holds
 * IR0 = 0 across the retail prologue. */
uniform vec4 u_palette;
/* Double-sided prim pairs (CBA bit 15, set by the Rust mesh post-pass
 * legaia_tmd::mesh::mark_double_sided_pairs): two coincident copies of one
 * surface with opposite winding. Retail's NCLIP rasterises only the
 * camera-facing copy; with culling off both copies draw and z-fight. Flagged
 * fragments keep exactly one copy per view: the front-facing one when
 * u_pair_front != 0, the back-facing one otherwise. The value encodes the
 * view chain's reflection parity: the assembled views (Y flip + the retail
 * screen-X mirror) and buildMvp (X + Y flip) are both two reflections, a
 * rotation, so they keep back (0); a single-mesh matrix is read for its own
 * parity (mvpTurnsWinding). 2 keeps both. */
uniform int u_pair_front;
/* Retail GTE **NCLIP** winding rejection, as a fragment test. 0 (the GL
 * default) draws both sides - the engine's rasterizer pipelines do the same,
 * because winding parity differs per render frame. 2 discards the fragments
 * whose gl_FrontFacing matches the parity that carries retail's BACK faces on
 * this page's assembled view chain - the same u_pair_front = 0 parity the
 * double-sided-pair rule above encodes, and the same predicate the native
 * renderer's set_backface_cull(2) applies. Staged for the whole field pass
 * (camera_view::nclip_cull_mode): retail culls every field mesh's back faces,
 * which hides a sky dome's outer shell and the opdeene prologue shot's near
 * cave wall. */
uniform int u_nclip_cull;
/* Camera-occlusion fade (see-through walls enhancement, NON-RETAIL - the
 * GLSL twin of the native scene shaders' occl_keep/occl_bayer, see
 * crates/engine-render/src/occlusion_fade.rs). xy = the player's projected
 * framebuffer pixel (gl_FragCoord space, origin bottom-left), z = the
 * player's view-space depth, w = fade strength 0..1 (the page's eased
 * visibility-gate output). All-zero (the GL default) is the identity - no
 * fragment ever fades. */
uniform vec4 u_occl_focus;
/* (radius_px, min_keep, depth_margin, feather_px); only read while
 * u_occl_focus.w is set. */
uniform vec4 u_occl_params;
/* Feet-line rule: xy = the player's projected feet (gl_FragCoord space),
 * zw = occlLiftAxis. A zero axis (the GL default) switches the rule off. */
uniform vec4 u_occl_lift;
/* Per-draw occlusion-fade permission: 1 on environment draws the fade may
 * dissolve, 3 on the ones it opens only OCCL_BODY_FRAC of the circle in, 2 on environment draws it leaves solid this frame (they stand
 * beside or behind the player, not between the lens and them - the engine's
 * field_occluded_draws mask; still environment to SSAO), 0 (the GL default)
 * on actor draws - the player and NPCs must never dissolve - and on every
 * page that never stages a focus. Native twin: occlusion_fade::OCCL_WORD_*. */
uniform int u_occl_allow;
/* PSX rasterisation word, shared with the vertex stage (see there):
 * xy = framebuffer size, w = 15-bit dither on. */
uniform vec4 u_psx;
/* The frame's GTE registers, shared with the vertex stage: x = SZ per w. */
uniform vec4 u_gte_sat;
/* The frame's dither cut (setDitherCut; engine-render's set_dither_cut): a
 * draw-mode packet that lowered the dither bit part of the way down a battle
 * frame's table, as the link w of the entry past it. A primitive linked
 * nearer (v_depth_w, its link) is written undithered; 0 = none. */
uniform float u_dither_cut_w;
/* The scene pass drawn upside down (see the vertex stage). */
uniform int u_flip_y;
/* The band the SSAO pre-pass draws past each side of the picture, in pixels
 * (see the vertex stage); 0 in every other pass. */
uniform int u_gbuf_guard;

/* gl_FragCoord counted from the picture's corner, the right way up: on a
 * flipped pass the copy's row r is the frame's row h - 1 - r once it is flipped
 * back. */
vec4 fragCoord() {
  vec4 c = gl_FragCoord;
  c.xy -= float(u_gbuf_guard);
  if (u_flip_y != 0) c.y = u_psx.y - c.y;
  return c;
}

/* gl_FrontFacing the right way up: mirroring y turns every winding over. */
bool frontFacing() {
  return gl_FrontFacing != (u_flip_y != 0);
}
/* Enhanced lighting (NON-RETAIL - the GLSL twin of the native renderer's
 * MeshUniforms.light_dir / light_color + the scene-lights block's ambient
 * word, all three the engine's LightingMood::uniforms): u_dyn_dir = (key
 * direction, enable), u_dyn_color = (key rgb, pool weight), u_dyn_ambient =
 * (ambient rgb, emissive gain). enable 0 - the GL default - is the identity.
 * The point lights are the engine's nearest-to-player pick, in this page's
 * world frame (x, -y, z): xyz = position, w = radius; colour rgb carries the
 * mood's lamp strength. */
uniform vec4 u_dyn_dir;
uniform vec4 u_dyn_color;
uniform vec4 u_dyn_ambient;
/* The mood's window glow (LightingMood::window_word.x); 0 - the GL default
 * - leaves every window as painted. */
uniform float u_dyn_window;
uniform int u_light_count;
uniform vec4 u_light_pr[8];
uniform vec4 u_light_col[8];
/* The point lights' shadow maps (the GLSL twin of the native scene-lights
 * group's t_shadow / s_shadow): one depth layer per picked light, rendered
 * by TmdRenderer._renderLightShadows from a downward cone, compared through
 * the hardware filter. u_light_vp[i] maps this page's world frame into
 * light i's clip space; u_shadow = (on, texel size, compare bias, -). x = 0
 * (the GL default) skips every lookup - unshadowed lights. */
uniform highp sampler2DArrayShadow u_shadow_maps;
uniform mat4 u_light_vp[8];
uniform vec4 u_shadow;

centroid in vec2 v_uv_pw;
centroid in vec4 v_flat_rgba_pw;
centroid in float v_affine_w;
centroid in vec4 v_prim_bary_pw;
flat in uvec2 v_cba_tsb;
flat in vec4 v_cue;
flat in vec4 v_corner_x;
flat in int v_wound;
flat in vec4 v_corner_y;
flat in int v_prim_n;
flat in int v_cued;
in float v_fog_t;
/* The screen-linear UV and colour, recovered from their w-premultiplied
 * varyings at the top of main() (see the vertex shader). */
vec2 v_uv;
vec4 v_prim_bary;
vec4 v_flat_rgba;
in float v_view_z;
in float v_depth_w;
/* The view depth this fragment is depth-tested at: the varying itself, or a
 * dropped floor cell's plane (the vertex stage's negated inverse scale). */
float depth_w() { return v_depth_w < 0.0 ? -1.0 / (v_depth_w * gl_FragCoord.w) : v_depth_w; }
flat in float v_far_bucket;
in vec3 v_normal;
in vec3 v_obj_pos;
in vec3 v_world;

/* Object-effect clip of an actor whose +0x42 is raised (field-VM 4C C2):
 * retail's FUN_8002735C clips each primitive against the slab its
 * object-effect row stages (FUN_8001C204 -> 0x1F800380, FUN_80027F00).
 * u_eclip_m = (m.xyz, enable), u_eclip_b = (lo, hi): keep lo <= m . p <= hi
 * for mesh-space p. Same slab the native mesh shaders discard outside
 * (EFFECT_CLIP_WGSL), handed per draw by the engine (play_effect_clip). */
uniform vec4 u_eclip_m;
uniform vec2 u_eclip_b;

layout(location = 0) out vec4 o_color;
/* The G-buffer word's depth once more, for the passes that read no normal
 * (webgl-ssao.js). Dropped by every framebuffer with one attachment. */
layout(location = 1) out float o_depth;

/* The SSAO pre-pass (webgl-ssao.js; 0 = off, the GL default): the scene
 * program draws the opaque scene a second time into the G-buffer, and
 * every exit of main() writes the fragment's G-buffer word in place of its
 * colour - the same vertex stage and the same discards, so the G-buffer
 * covers exactly the opaque fragments the frame shows (the native
 * fs_ssao_prepass entries). u_gbuf_k = the frame's view scale (kx, ky, kw),
 * u_gbuf_view = the viewport (x, y, w, h) in window pixels. */
uniform int u_gbuf;
uniform vec4 u_gbuf_k;
uniform vec4 u_gbuf_view;
vec4 g_word;

/* The G-buffer word: the face normal from the derivatives of the
 * reconstructed view position, turned to face the camera, and the linear
 * depth (clip w). Taken ahead of any discard (native ssao_gbuffer_word). */
vec4 gbuf_word() {
  float w = 1.0 / max(gl_FragCoord.w, 1e-8);
  /* An actor draw (u_occl_allow == 0: the player, NPCs, battle bodies)
   * writes its depth, so it still occludes the ground around it, and a zero
   * normal, which the passes read as "no AO on this pixel"
   * (webgl-ssao.js ssao_is_actor; native ssao_gbuffer_word). */
  if (u_occl_allow == 0) return vec4(0.0, 0.0, 0.0, w);
  vec2 ndc = (fragCoord().xy - u_gbuf_view.xy) / u_gbuf_view.zw * 2.0 - 1.0;
  vec3 p = vec3(ndc.x * w * u_gbuf_k.x, ndc.y * w * u_gbuf_k.y, w * u_gbuf_k.z);
  vec3 n = cross(dFdx(p), dFdy(p));
  float len = length(n);
  if (len < 1e-12) {
    n = -normalize(p);
  } else {
    n = n / len;
    if (dot(n, p) > 0.0) n = -n;
  }
  return vec4(n, w);
}

/* The stage's key pass (u_gbuf 2) and the effect draws that read it
 * (u_stage_link 2 / 3), engine-render's stage_key_word and fx_depth. */
uniform int u_stage_link;
uniform highp sampler2D u_stage_keys;
/* World down as a clip-space direction (x, y, w). */
uniform vec3 u_stage_down;
flat in float v_stage_link_w;
flat in vec4 v_corner_w;
/* A key texel is the stage's surface at a pixel: x its depth w (0 = no
 * stage), y the w its primitive links at, zw the first two words of its plane
 * k . p = 1 over clip-space points p = (x, y, w), or STAGE_FLOOR twice. */
/* A stage surface is a floor where it faces up to the eye within 45 degrees
 * of level. */
const float STAGE_FLOOR_SLOPE = 0.7071;
/* In place of a surface's plane: it is a floor. */
const float STAGE_FLOOR = 1.0e20;
/* The frame's normalised device x and y at this fragment. */
vec2 stage_ndc() {
  return (fragCoord().xy - u_gbuf_view.xy) / u_gbuf_view.zw * 2.0 - 1.0;
}

/* The surface under the pixel from its clip-space point p = (x, y, w) and its
 * mesh-space point o by their screen derivatives, down the world's down as a
 * clip-space direction. The eye is the clip-space origin, so k points away
 * from it and a floor seen from above has it downward; the slope is the
 * mesh's own, whose model only turns about Y. */
vec4 stage_key(vec3 p, vec3 p_dx, vec3 p_dy, vec3 o_dx, vec3 o_dy, vec3 down, float w, float link_w) {
  vec3 n = cross(p_dx, p_dy);
  vec3 k = n / dot(n, p);
  vec3 o = cross(o_dx, o_dy);
  if (dot(k, down) > 0.0 && abs(o.y) > STAGE_FLOOR_SLOPE * length(o))
    return vec4(w, link_w, STAGE_FLOOR, STAGE_FLOOR);
  return vec4(w, link_w, k.xy);
}

/* Ahead of any discard, as gbuf_word is. */
vec4 stage_key_word() {
  float w = 1.0 / max(gl_FragCoord.w, 1e-8);
  vec3 p = vec3(stage_ndc() * w, w);
  return stage_key(p, dFdx(p), dFdy(p), dFdx(v_obj_pos), dFdy(v_obj_pos), u_stage_down,
    depth_w(), v_stage_link_w);
}

/* The depth w an effect fragment tests at: its own, or just in front of the
 * stage's surface where that surface hides it, retail links the fragment's
 * primitive in front of the surface's, and the surface is a floor or the
 * primitive reaches through it - one wholly behind a wall stays behind it. */
float stage_fx_w(float own_w) {
  vec4 s = texelFetch(u_stage_keys, ivec2(gl_FragCoord.xy), 0);
  if (s.x <= 0.0 || s.x >= own_w || v_stage_link_w > s.y) return own_w;
  if (s.z < STAGE_FLOOR) {
    vec3 k = vec3(s.zw, 1.0 / s.x - dot(s.zw, stage_ndc()));
    vec4 side = k.x * v_corner_x + k.y * v_corner_y + k.z * v_corner_w;
    if (min(min(side.x, side.y), min(side.z, side.w)) > 1.001) return own_w;
  }
  /* A sliver of its own depth keeps the lifted fragments in their order. */
  return s.x * (1.0 - 4.0e-5 - 2.0e-4 * s.x / own_w);
}

/* Every colour exit of main(): the colour, or the G-buffer word in the
 * pre-pass. */
void emit(vec4 c) {
  o_color = u_gbuf != 0 ? g_word : c;
  o_depth = o_color.w;
}

/* Log-depth write on (LOG_DEPTH_GLSL): 1 on the play page's perspective
 * frames, 0 (the GL default) on every other surface. */
uniform int u_log_depth_on;
${LOG_DEPTH_GLSL}
/* Whole-draw far bucket (0 = off, the GL default): see main(). */
uniform highp int u_far_slice;
/* Whether the frame's dither cut (u_dither_cut_w) leaves this fragment
 * undithered: its draw links at its primitive (v_depth_w) nearer than the
 * cut. The far-bucket draw (the battle ground grid) links in the farthest
 * entry and keeps the frame's dither, as on the native window. */
bool dither_cut() { return u_dither_cut_w > 0.0 && u_far_slice == 0 && depth_w() < u_dither_cut_w; }

/* The fragment's pixel in the native renderer's frame (origin top-left):
 * gl_FragCoord counts from the bottom, wgpu's position builtin from the
 * top, and both the dither matrix row and the light pool's centre are
 * authored top-down. */
vec2 frag_top_px() {
  vec4 c = fragCoord();
  return vec2(c.x, u_psx.y - c.y);
}

/* PSX 24-bit -> 15-bit ordered dither (opt-in; identity while u_psx.w is 0).
 * Twin of engine-render's psx_dither: the signed 4x4 PSX matrix is added to
 * each 8-bit component before the truncation to 5 bits, then expanded back
 * as (c5 << 3) | (c5 >> 2). */
vec3 psx_dither(vec3 rgb) {
  if (u_psx.w < 0.5) return rgb;
  float dm[16] = float[16](${PSX_DITHER_MATRIX.map(glslFloat).join(', ')});
  vec2 f = frag_top_px();
  int xi = int(f.x) & 3;
  int yi = int(f.y) & 3;
  float d = dm[yi * 4 + xi];
  /* A byte over 255 reads back a hair under itself (native's psx_dither). */
  vec3 c8 = clamp(floor(rgb * 255.0 + 0.01) + d, 0.0, 255.0);
  vec3 c5 = floor(c8 / 8.0);
  return (c5 * 8.0 + floor(c5 / 4.0)) / 255.0;
}

/* One framebuffer write in PSX mode: through the dither while the draw mode's
 * bit is up, plain truncation while it is down (engine-render's psx_write5). */
vec3 psx_write5(vec3 rgb, bool dithered) {
  if (u_psx.z < 0.5) return rgb;
  if (dithered && u_psx.w >= 0.5) return psx_dither(rgb);
  vec3 c5 = floor(clamp(rgb, 0.0, 1.0) * 255.0 / 8.0 + 0.001);
  return (c5 * 8.0 + floor(c5 / 4.0)) / 255.0;
}

/* The GPU's own interpolation of a primitive's UV and colour, in integers -
 * the twin of engine-render's PSX_INTERP_WGSL (its console arm). The flat
 * corners are whole stage pixels, the corner values whole bytes that the
 * varying extrapolates back to exactly, and the gradients are the GPU's
 * truncated q12 quotients stepped from the corner it starts at. */
struct PrimTri { ivec3 x; ivec3 y; };

vec2 primHostPoint() {
  vec2 p = floor(frag_top_px());
  return vec2(p.x, p.y + (u_flip_y != 0 ? 0.0 : ${glslFloat(PSX_NATIVE_TIE_ROWS)}));
}

PrimTri primTriAt(vec2 host) {
  ivec4 x = ivec4(v_corner_x), y = ivec4(v_corner_y);
  if (v_prim_n >= 4) {
    vec2 e = vec2(v_corner_x.z - v_corner_x.y, v_corner_y.z - v_corner_y.y);
    float here = e.x * (host.y - v_corner_y.y) - e.y * (host.x - v_corner_x.y);
    float apex = e.x * (v_corner_y.x - v_corner_y.y) - e.y * (v_corner_x.x - v_corner_x.y);
    float far = e.x * (v_corner_y.w - v_corner_y.y) - e.y * (v_corner_x.w - v_corner_x.y);
    if (here * apex < 0.0 || (apex == 0.0 && far != 0.0)) return PrimTri(x.yzw, y.yzw);
  }
  return PrimTri(x.xyz, y.xyz);
}

/* Whether a quad's halves face opposite ways on screen: retail links the
 * whole packet when either faces the eye (engine-render's quad_folded). */
bool quadFolded() {
  if (v_prim_n < 4) return false;
  vec4 x = v_corner_x, y = v_corner_y;
  float a = (x.y - x.x) * (y.z - y.x) - (x.z - x.x) * (y.y - y.x);
  float b = (x.w - x.y) * (y.z - y.y) - (x.z - x.y) * (y.w - y.y);
  return a * b < 0.0;
}

/* The packet's triangle a fragment is drawn for - the console arm of
 * engine-render's fragment_tri. A folded quad's halves lie on one side of their
 * shared edge and overlap, so no side test tells them apart: a fragment takes
 * the half its host triangle is. The host triangle's corner weights hold a zero
 * for the corner it lacks; a ground cell's record lists its corners in another
 * order, its first and last in the same places. */
PrimTri fragmentTri(vec2 host) {
  if (!quadFolded()) return primTriAt(host);
  ivec4 x = ivec4(v_corner_x), y = ivec4(v_corner_y);
  if (v_prim_bary.x == 0.0 && v_prim_bary.w != 0.0) return PrimTri(x.yzw, y.yzw);
  return PrimTri(x.xyz, y.xyz);
}

/* Twice the signed area of the screen triangle a b c (engine-render's
 * quad_turn). */
float quadTurn(vec2 a, vec2 b, vec2 c) {
  return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
}

/* Whether the packet is a Gouraud group's textured quad, either handler bank's,
 * with a half of no area on the snapped stage (engine-render's
 * gt4_half_edge_on). The Gouraud quad leaves drop a quad only
 * when both halves face away (bltz / bgtz), so an edge-on half keeps the
 * packet whichever way the other faces. */
bool gt4HalfEdgeOn(uint tsb) {
  if (u_psx.z < 0.5 || v_prim_n != 4 || (tsb & 0x4000u) == 0u) return false;
  vec2 a = vec2(v_corner_x.x, v_corner_y.x), b = vec2(v_corner_x.y, v_corner_y.y);
  vec2 c = vec2(v_corner_x.z, v_corner_y.z), d = vec2(v_corner_x.w, v_corner_y.w);
  return quadTurn(a, b, c) == 0.0 || quadTurn(b, d, c) == 0.0;
}

/* Whether a folded walk-ground cell's second half covers this fragment of its
 * first (engine-render's folded_cell_covered): the console draws the halves in
 * turn, so the second is on top, where the depth test keeps the first of two
 * equal links. The second half's own edges are the host fill rule's. */
bool foldedCellCovered(vec2 host) {
  if (u_psx.z < 1.5 || v_prim_n != 5 || v_prim_bary.w != 0.0 || !quadFolded()) return false;
  vec2 a = vec2(v_corner_x.y, v_corner_y.y);
  vec2 b = vec2(v_corner_x.w, v_corner_y.w);
  vec2 c = vec2(v_corner_x.z, v_corner_y.z);
  vec3 e = vec3(quadTurn(a, b, host), quadTurn(b, c, host), quadTurn(c, a, host));
  return all(greaterThan(e, vec3(0.0))) || all(lessThan(e, vec3(0.0)));
}

/* v at the pixel (bytes), dx / dy its steps per stage column and row. */
int gpuInterp(PrimTri t, float v, float dx, float dy, vec2 host) {
  vec3 c = v + dx * (vec3(t.x) - host.x) + dy * (vec3(t.y) - host.y);
  ivec3 a = clamp(ivec3(floor(c + 0.5)), ivec3(0), ivec3(255));
  ivec2 p = ivec2(floor(host));
  int den = (t.x.y - t.x.x) * (t.y.z - t.y.y) - (t.x.z - t.x.y) * (t.y.y - t.y.x);
  int k = 0;
  if (t.x.y <= t.x.x) k = t.x.z <= t.x.y ? 2 : 1;
  else if (t.x.z < t.x.x) k = 2;
  if (den == 0) return a[k];
  int gx = ((a.y - a.x) * (t.y.z - t.y.y) - (a.z - a.y) * (t.y.y - t.y.x)) * 4096 / den;
  int gy = ((t.x.y - t.x.x) * (a.z - a.y) - (t.x.z - t.x.y) * (a.y - a.x)) * 4096 / den;
  return (a[k] * 4096 + 2048 + gx * (p.x - t.x[k]) + gy * (p.y - t.y[k])) >> 12;
}

/* The textured blend pass's foreground truncated to its 5-bit channel, as
 * the GPU hands it to the blend equation (texel5 * colour / 128, floored).
 * Twin of engine-render's psx_blend_foreground: a dim additive layer loses
 * up to one 5-bit step per channel, so a large faint layer adds nothing
 * where a full-precision sum would wash the frame. */
vec3 psx_blend_foreground(vec3 rgb) {
  return floor(clamp(rgb, 0.0, 1.0) * 31.0 + 0.001) / 31.0;
}

/* The foreground term of the GPU's 5-bit semi-transparency result for a
 * 5-bit foreground: twin of engine-render's psx_blend_term_gpu (see
 * psx_blend, "The GPU's 5-bit arithmetic"). Mode 0 writes half a bin per
 * step over the background's 0.4985 * B, modes 1 / 2 a bin per step, mode
 * 3 a bin per F >> 2. */
vec3 psx_blend_term_gpu(vec3 f5, int mode) {
  vec3 f = clamp(f5, 0.0, 31.0);
  if (mode == 0) return f * (4.0 / 255.0);
  if (mode == 3) return floor(f / 4.0) * (8.0 / 255.0);
  return f * (8.0 / 255.0);
}

/* A colour's 5-bit channel as the framebuffer holds it (psx_bin5). */
vec3 psx_bin5(vec3 rgb) {
  return min(floor(clamp(rgb, 0.0, 1.0) * 255.0 / 8.0 + 0.001), vec3(31.0));
}

/* What a fragment of the blend pass writes: in PSX mode its mode's 5-bit
 * term from the dithered colour, otherwise the colour itself. */
vec3 semi_out(vec3 rgb) {
  if (u_semi_pass == 1 && u_semi_mode >= 0 && u_psx.z >= 0.5) {
    return psx_blend_term_gpu(psx_bin5(rgb), u_semi_mode);
  }
  return rgb;
}

/* Enhanced-lighting tunables, from the JS constants above the shader. */
const float DYN_DIFFUSE = ${glslFloat(DYN_DIFFUSE)};
const float DYN_MAX_GAIN = ${glslFloat(DYN_MAX_GAIN)};
const float DYN_TOTAL_MAX_GAIN = ${glslFloat(DYN_TOTAL_MAX_GAIN)};
const float DYN_LAMBERT_FALLBACK = ${glslFloat(DYN_LAMBERT_FALLBACK)};
const vec2 DYN_POOL_CENTER = vec2(${glslFloat(DYN_POOL_CENTER[0])}, ${glslFloat(DYN_POOL_CENTER[1])});
const float DYN_POOL_INNER = ${glslFloat(DYN_POOL_INNER)};
const float DYN_POOL_OUTER = ${glslFloat(DYN_POOL_OUTER)};
const float DYN_WIN_GLASS_MIN_BLUE = ${glslFloat(DYN_WIN_GLASS_MIN_BLUE)};
const float DYN_WIN_GLASS_BLACK_MAX = ${glslFloat(DYN_WIN_GLASS_BLACK_MAX)};
const vec3 DYN_WIN_RGB = vec3(${DYN_WIN_RGB.map(glslFloat).join(', ')});
const float DYN_WIN_FLOOR = ${glslFloat(DYN_WIN_FLOOR)};

/* Twin of engine-render's scene_light_shadow: 3x3 PCF visibility of the
 * fragment from light i (0 = fully shadowed, 1 = lit). Out-of-cone and
 * behind-the-light fragments return 1.0 - distance attenuation still bounds
 * them. GL window depth for a GL-style projection equals the native 0..1
 * depth for the same near / far, so the compare bias carries over as is.
 * textureGrad with zero gradients: the lookup sits in non-uniform control
 * flow, and the depth layers carry one mip. */
float light_shadow(int i, vec3 wp) {
  if (u_shadow.x < 0.5) return 1.0;
  vec4 clip = u_light_vp[i] * vec4(wp, 1.0);
  if (clip.w <= 0.0) return 1.0;
  vec3 ndc = clip.xyz / clip.w;
  if (abs(ndc.x) > 1.0 || abs(ndc.y) > 1.0 || ndc.z <= -1.0 || ndc.z >= 1.0) return 1.0;
  vec2 uv = ndc.xy * 0.5 + 0.5;
  float ref = ndc.z * 0.5 + 0.5 - u_shadow.z;
  float sum = 0.0;
  /* Nine taps, under a run-time bound (above VS_SRC). */
  for (int k = 0; k < min(int(u_shadow.x * 9.0 + 0.5), 9); k++) {
    vec2 o = vec2(float(k % 3 - 1), float(k / 3 - 1)) * u_shadow.y;
    sum += textureGrad(u_shadow_maps, vec4(uv + o, float(i), ref), vec2(0.0), vec2(0.0));
  }
  return sum / 9.0;
}

/* Twin of engine-render's scene_point_gain: attenuation (1 - (d/r)^2)^2,
 * the half-Lambert wrap off the same normal the native shader hands it (the
 * smoothed vertex normal, else the facet normal) and the per-light shadow. */
vec3 point_gain(vec3 n) {
  vec3 g = vec3(0.0);
  float n_len = length(n);
  for (int i = 0; i < min(u_light_count, 8); i++) {
    vec3 to_l = u_light_pr[i].xyz - v_world;
    float d = length(to_l);
    float r = u_light_pr[i].w;
    if (r <= 0.0 || d >= r) continue;
    float att = clamp(1.0 - (d * d) / (r * r), 0.0, 1.0);
    att = att * att;
    float lam = DYN_LAMBERT_FALLBACK;
    /* The normal is in the mesh's retail (Y-down) frame and v_world in this
     * page's (x, -y, z), so the direction to the light goes back to the
     * retail frame for the dot - as the native shader takes it, where both
     * are retail. */
    vec3 to_l_retail = vec3(to_l.x, -to_l.y, to_l.z);
    if (n_len > 1e-6 && d > 1e-3) lam = abs(dot(n / n_len, to_l_retail / d)) * 0.5 + 0.5;
    g += u_light_col[i].rgb * (att * lam * light_shadow(i, v_world));
  }
  return g;
}

/* Twin of engine-render's dyn_far: the depth cue's far term under the
 * enhancement takes the mood's flat gain (ambient + half the key, capped),
 * so a bright far colour cannot keep a night frame lit. Identity off. */
vec3 dyn_far(vec3 far_rgb) {
  if (u_dyn_dir.w < 0.5) return far_rgb;
  vec3 g = min(u_dyn_ambient.rgb + 0.5 * DYN_DIFFUSE * u_dyn_color.rgb, vec3(DYN_MAX_GAIN));
  return clamp(far_rgb * g, vec3(0.0), vec3(1.0));
}

/* Twin of engine-render's dyn_light: the mood's ambient floor + a soft
 * |N.L| key light + a screen-centred pool, capped at DYN_MAX_GAIN over the
 * baked colour, plus the point lights up to DYN_TOTAL_MAX_GAIN. An emissive
 * prim (TSB / blend bit 13) skips the mood and the point lights and draws
 * at the emissive gain. vn = the smoothed vertex normal (zero =
 * none), gn = the facet normal. Identity while u_dyn_dir.w is 0. */
vec3 dyn_light(vec3 rgb, vec3 vn, vec3 gn, bool emissive) {
  if (u_dyn_dir.w < 0.5) return rgb;
  vec3 n = dot(vn, vn) < 1e-8 ? gn : vn;
  vec3 pg = point_gain(n);
  if (emissive) {
    return clamp(rgb * u_dyn_ambient.a, vec3(0.0), vec3(1.0));
  }
  float lambert = DYN_LAMBERT_FALLBACK;
  float n_len = length(n);
  if (n_len > 1e-6) lambert = abs(dot(n / n_len, normalize(u_dyn_dir.xyz)));
  float pool = 0.0;
  if (u_psx.x > 0.0 && u_psx.y > 0.0) {
    float d = distance(frag_top_px() / u_psx.xy, DYN_POOL_CENTER);
    pool = 1.0 - smoothstep(DYN_POOL_INNER, DYN_POOL_OUTER, d);
  }
  vec3 base = u_dyn_ambient.rgb + (DYN_DIFFUSE * lambert + u_dyn_color.w * pool) * u_dyn_color.rgb;
  return clamp(rgb * min(min(base, vec3(DYN_MAX_GAIN)) + pg, vec3(DYN_TOTAL_MAX_GAIN)),
               vec3(0.0), vec3(1.0));
}

/* Twin of engine-render's dyn_window: a window prim's (TSB bit 12) glass
 * texel - saturated blue, or near-black - turns toward lamp light by
 * the mood's window glow. texel = the raw decoded texel. Identity while the
 * enhancement is off or the glow is 0. */
vec3 dyn_window(vec3 lit, vec3 texel, bool window) {
  if (u_dyn_dir.w < 0.5 || !window || u_dyn_window <= 0.0) return lit;
  bool blue = texel.b - texel.r >= DYN_WIN_GLASS_MIN_BLUE && texel.b >= texel.g;
  bool black = max(texel.r, max(texel.g, texel.b)) <= DYN_WIN_GLASS_BLACK_MAX;
  if (!blue && !black) return lit;
  vec3 pane = DYN_WIN_RGB * (DYN_WIN_FLOOR + (1.0 - DYN_WIN_FLOOR) * texel.b);
  return clamp(mix(lit, pane, clamp(u_dyn_window, 0.0, 1.0)), vec3(0.0), vec3(1.0));
}

/* Decode BGR555 R/G/B in 0..1 linear. Used for VRAM texture samples. */
vec3 bgr555_to_rgb(uint c) {
  return vec3(
    float(c & 31u) / 31.0,
    float((c >> 5u) & 31u) / 31.0,
    float((c >> 10u) & 31u) / 31.0
  );
}

vec4 bgr555_to_rgba(uint c) {
  float r = float(c & 31u) / 31.0;
  float g = float((c >> 5u) & 31u) / 31.0;
  float b = float((c >> 10u) & 31u) / 31.0;
  uint stp = (c >> 15u) & 1u;
  float a = (c == 0u && stp == 0u) ? 0.0 : 1.0;
  return vec4(r, g, b, a);
}

/* Depth-cue interpolation factor for the current fragment's view depth. */
float cue_ir0(float z) {
  if (v_cue.w < 0.5) return 0.0;
  float d = max(v_cue.y - v_cue.x, 1.0);
  return clamp((z - v_cue.x) / d, 0.0, 1.0) * v_cue.z;
}

/* Prologue grade multiply on the near term (identity at strength 0). */
vec3 grade_near(vec3 c) {
  return mix(c, c * u_grade.rgb, u_grade.a);
}

/* The prologue grade's ASSET half, on the raw BGR555 texel word: retail's
 * CLUT-cell cyclers grey every uploaded CLUT entry and re-tint the grey
 * (hue +0x38, saturation +0x80), so (r, g, b) becomes
 *     L = max(r, g, b);  (L, (L * 247) >> 8, L >> 1)
 * in 5-bit space with the STP bit preserved. A 4/8bpp texel IS a palette
 * entry, so applying the law to the decoded word is exactly equivalent - and
 * it leaves 0 at 0, so the transparency test below is unaffected. Byte-equal
 * to the native shader's palette_law_word. */
uint palette_law_word(uint w) {
  uint r = w & 31u;
  uint g = (w >> 5u) & 31u;
  uint b = (w >> 10u) & 31u;
  uint l = max(r, max(g, b));
  uint g2 = (l * 247u) >> 8u;
  return (w & 0x8000u) | ((l >> 1u) << 10u) | (g2 << 5u) | l;
}

/* Only CLUTs inside the two rects retail's cyclers re-upload are graded:
 * (0, 473, 320, 2) and (0, 476, 320, 34). A 15-bit page has no CLUT.
 * Twin of the native shader's palette_law_reaches. */
bool palette_law_reaches(uint cba, uint depth) {
  uint cx = (cba & 63u) * 16u;
  uint cy = (cba >> 6u) & 511u;
  bool row = (cy >= 473u && cy <= 474u) || (cy >= 476u && cy <= 509u);
  return depth < 2u && cx < 320u && row;
}

/* The texture-filter enhancement (u_tex_filter: 0 nearest = retail, 1
 * bilinear, 2 xBR). Twin of engine-render's shaders/texture_filter.rs, held
 * by the texture_filter_parity test: each tap is resolved through the CLUT
 * before any blend, kept inside the primitive's UV rectangle (wrapped over a
 * whole power-of-two tile), and the class with the most weight - transparent,
 * opaque, semi-transparent - wins, blending only its own taps. */
uniform int u_tex_filter;

struct UvRect { vec2 lo; vec2 hi; vec2 wrap; };
struct PrimTexel { uint word; vec4 color; };

uint vram_texel_word(uint u_pix, uint v_pix, uint cba, uint tsb) {
  uint tpage_x = (tsb & 15u) * 64u;
  uint tpage_y = ((tsb >> 4u) & 1u) * 256u;
  uint depth = (tsb >> 7u) & 3u;
  if (depth == 0u) {
    uint word = texelFetch(u_vram, ivec2(int(tpage_x + (u_pix >> 2u)), int(tpage_y + v_pix)), 0).r;
    uint pal_idx = (word >> ((u_pix & 3u) * 4u)) & 15u;
    return texelFetch(u_vram, ivec2(int((cba & 63u) * 16u + pal_idx), int((cba >> 6u) & 511u)), 0).r;
  } else if (depth == 1u) {
    uint word = texelFetch(u_vram, ivec2(int(tpage_x + (u_pix >> 1u)), int(tpage_y + v_pix)), 0).r;
    uint pal_idx = (word >> ((u_pix & 1u) * 8u)) & 255u;
    return texelFetch(u_vram, ivec2(int((cba & 63u) * 16u + pal_idx), int((cba >> 6u) & 511u)), 0).r;
  }
  return texelFetch(u_vram, ivec2(int(tpage_x + u_pix), int(tpage_y + v_pix)), 0).r;
}

uint tap_class(uint word, bool stp_routes) {
  if (word == 0u) return 0u;
  if (stp_routes && ((word >> 15u) & 1u) == 1u) return 2u;
  return 1u;
}

uint filter_tap_word(vec2 t, UvRect r, uint cba, uint tsb, bool palette_on) {
  vec2 period = max(r.wrap, vec2(1.0));
  vec2 wrapped = r.lo + (t - r.lo) - period * floor((t - r.lo) / period);
  vec2 c = clamp(t, r.lo, r.hi);
  if (r.wrap.x > 0.0) c.x = wrapped.x;
  if (r.wrap.y > 0.0) c.y = wrapped.y;
  uint w = vram_texel_word(uint(c.x) & 255u, uint(c.y) & 255u, cba, tsb);
  if (palette_on && palette_law_reaches(cba, (tsb >> 7u) & 3u)) w = palette_law_word(w);
  return w;
}

vec3 filter_tap_rgb(uint w) {
  return vec3(float(w & 31u), float((w >> 5u) & 31u), float((w >> 10u) & 31u)) / 31.0;
}

uint class_word(uint cls) {
  if (cls == 0u) return 0u;
  if (cls == 2u) return 0x8001u;
  return 1u;
}

float uv_axis_period(float lo, float hi) {
  for (uint k = 3u; k <= 8u; k++) {
    float p = float(1u << k);
    if ((hi - lo == p || hi - lo == p - 1.0) && (lo - p * floor(lo / p)) == 0.0) return p;
  }
  return 0.0;
}

UvRect prim_uv_limits(vec2 uv, vec2 uv_dx, vec2 uv_dy, vec4 bary, vec4 bary_dx, vec4 bary_dy) {
  UvRect open = UvRect(vec2(0.0), vec2(255.0), vec2(0.0));
  int live0 = 0;
  int live1 = 0;
  int n = 0;
  for (int i = 0; i < 4; i++) {
    if (bary_dx[i] != 0.0 || bary_dy[i] != 0.0) {
      if (n == 0) live0 = i;
      if (n == 1) live1 = i;
      n++;
    }
  }
  if (n != 3) return open;
  float ax = bary_dx[live0];
  float ay = bary_dy[live0];
  float bx = bary_dx[live1];
  float by = bary_dy[live1];
  float det = ax * by - bx * ay;
  if (abs(det) < 1e-12) return open;
  vec2 da = (by * uv_dx - bx * uv_dy) / det;
  vec2 db = (ax * uv_dy - ay * uv_dx) / det;
  vec2 uc = uv - bary[live0] * da - bary[live1] * db;
  vec2 ua = uc + da;
  vec2 ub = uc + db;
  vec2 lo = floor(min(ua, min(ub, uc)) + 0.5);
  vec2 hi = floor(max(ua, max(ub, uc)) + 0.5);
  bool ok = all(greaterThanEqual(lo, vec2(-1.0))) && all(lessThanEqual(hi, vec2(257.0)))
    && all(lessThanEqual(lo, hi));
  if (!ok) return open;
  UvRect r;
  r.lo = clamp(lo, vec2(0.0), vec2(255.0));
  vec2 hi1 = vec2(hi.x > lo.x ? hi.x - 1.0 : hi.x, hi.y > lo.y ? hi.y - 1.0 : hi.y);
  r.hi = clamp(hi1, r.lo, vec2(255.0));
  r.wrap = vec2(uv_axis_period(r.lo.x, hi.x), uv_axis_period(r.lo.y, hi.y));
  return r;
}

PrimTexel bilinear_prim_texel(vec2 p_uv, UvRect lim, uint cba, uint tsb, bool palette_on, bool stp_routes) {
  vec2 p = p_uv - vec2(0.5);
  vec2 base = floor(p);
  vec2 f = p - base;
  float cw[3] = float[3](0.0, 0.0, 0.0);
  vec3 crgb[3] = vec3[3](vec3(0.0), vec3(0.0), vec3(0.0));
  for (int k = 0; k < min(u_tex_filter * 4, 4); k++) {
    vec2 o = vec2(float(k & 1), float(k >> 1));
    float w = (o.x > 0.5 ? f.x : 1.0 - f.x) * (o.y > 0.5 ? f.y : 1.0 - f.y);
    uint word = filter_tap_word(base + o, lim, cba, tsb, palette_on);
    uint cls = tap_class(word, stp_routes);
    cw[cls] += w;
    crgb[cls] += filter_tap_rgb(word) * w;
  }
  uint cls = 1u;
  if (cw[2] > cw[1]) cls = 2u;
  if (cw[0] > max(cw[1], cw[2])) cls = 0u;
  PrimTexel o;
  o.word = class_word(cls);
  o.color = cls == 0u ? vec4(0.0) : vec4(crgb[cls] / max(cw[cls], 1e-6), 1.0);
  return o;
}

float xbr_dist(uint a, uint b, bool stp_routes) {
  vec3 d = filter_tap_rgb(a) - filter_tap_rgb(b);
  float y = abs(0.299 * d.r + 0.587 * d.g + 0.114 * d.b);
  float cu = abs(-0.169 * d.r - 0.331 * d.g + 0.5 * d.b);
  float cv = abs(0.5 * d.r - 0.419 * d.g - 0.081 * d.b);
  return 48.0 * y + 7.0 * cu + 6.0 * cv
    + (tap_class(a, stp_routes) != tap_class(b, stp_routes) ? 64.0 : 0.0);
}

PrimTexel xbr_prim_texel(vec2 p_uv, vec2 uv_dx, vec2 uv_dy, UvRect lim, uint cba, uint tsb,
                         bool palette_on, bool stp_routes) {
  vec2 e0 = floor(p_uv);
  vec2 fr = p_uv - e0;
  vec2 s = vec2(fr.x >= 0.5 ? 1.0 : -1.0, fr.y >= 0.5 ? 1.0 : -1.0);
  vec2 q = vec2(fr.x >= 0.5 ? fr.x : 1.0 - fr.x, fr.y >= 0.5 ? fr.y : 1.0 - fr.y);
  const vec2 TAPS[12] = vec2[12](
    vec2(0.0), vec2(0.0, -1.0), vec2(1.0, -1.0), vec2(-1.0, 0.0),
    vec2(1.0, 0.0), vec2(-1.0, 1.0), vec2(0.0, 1.0), vec2(1.0, 1.0),
    vec2(2.0, 0.0), vec2(0.0, 2.0), vec2(2.0, 1.0), vec2(1.0, 2.0));
  uint W[12];
  /* Twelve taps under xBR, the filter's code 2, and a run-time bound (above
   * VS_SRC). */
  for (int k = 0; k < min(u_tex_filter * 6, 12); k++) {
    W[k] = filter_tap_word(e0 + s * TAPS[k], lim, cba, tsb, palette_on);
  }
  uint E = W[0], B = W[1], C = W[2], D = W[3], F = W[4], G = W[5];
  uint H = W[6], I = W[7], F4 = W[8], H5 = W[9], I4 = W[10], I5 = W[11];
  float wd_edge = xbr_dist(E, C, stp_routes) + xbr_dist(E, G, stp_routes)
    + xbr_dist(I, F4, stp_routes) + xbr_dist(I, H5, stp_routes)
    + 4.0 * xbr_dist(H, F, stp_routes);
  float wd_flat = xbr_dist(H, D, stp_routes) + xbr_dist(H, I5, stp_routes)
    + xbr_dist(F, B, stp_routes) + xbr_dist(F, I4, stp_routes)
    + 4.0 * xbr_dist(E, I, stp_routes);
  float ef = xbr_dist(E, F, stp_routes);
  float eh = xbr_dist(E, H, stp_routes);
  uint ce = tap_class(E, stp_routes);
  PrimTexel o;
  o.word = class_word(ce);
  o.color = vec4(filter_tap_rgb(E), ce == 0u ? 0.0 : 1.0);
  if (!(wd_edge < wd_flat && ef > 0.0 && eh > 0.0)) return o;
  uint P = ef <= eh ? F : H;
  uint cp = tap_class(P, stp_routes);
  float foot = 0.5 * (abs(uv_dx.x) + abs(uv_dx.y) + abs(uv_dy.x) + abs(uv_dy.y));
  float wdt = clamp(0.5 * foot, 0.002, 0.5);
  float t = smoothstep(-wdt, wdt, q.x + q.y - 1.5);
  if (cp == ce) {
    if (ce != 0u) o.color = vec4(mix(filter_tap_rgb(E), filter_tap_rgb(P), t), 1.0);
  } else if (t >= 0.5) {
    o.word = class_word(cp);
    o.color = vec4(filter_tap_rgb(P), cp == 0u ? 0.0 : 1.0);
  }
  return o;
}

/* 4x4 Bayer threshold in [0, 1) for the occlusion fade's screen-door
 * discard. keep = 1.0 never discards (largest threshold is 15.5/16). */
float occl_bayer(vec2 frag) {
  float bm[16] = float[16](
     0.0,  8.0,  2.0, 10.0,
    12.0,  4.0, 14.0,  6.0,
     3.0, 11.0,  1.0,  9.0,
    15.0,  7.0, 13.0,  5.0);
  int xi = int(frag.x) & 3;
  int yi = int(frag.y) & 3;
  return (bm[yi * 4 + xi] + 0.5) / 16.0;
}

/* Keep probability for the occlusion fade - 1.0 = keep unconditionally.
 * A fragment fades only when it is nearer the camera than the player by
 * more than the depth margin, inside the screen-space fade circle, AND
 * above the player's feet on screen;
 * the keep feathers from 1.0 at the rim to min_keep at the centre.
 * frag_w is gl_FragCoord.w = 1/clip_w, so 1/frag_w is the fragment's
 * view depth - the same recovery the native WGSL uses. */
float occl_keep(vec2 frag_px, float frag_w) {
  /* .w = the eased fade strength (0..1): 0 = off (identity), fractions
   * blend the geometric keep toward 1.0 so the screen-door dissolves in
   * and out with the visibility gate - same law as the native WGSL. */
  float s = u_occl_focus.w;
  if (s < 0.004) return 1.0;
  float view_z = 1.0 / max(frag_w, 1e-8);
  if (view_z >= u_occl_focus.z - u_occl_params.z) return 1.0;
  float d = distance(frag_px, u_occl_focus.xy);
  float share = u_occl_allow == 3 ? ${glslFloat(OCCL_BODY_FRAC)} : 1.0;
  float r = u_occl_params.x * share;
  if (d >= r) return 1.0;
  /* Feet-line rule: at or below the player's feet on screen nothing can be
   * hiding them - same law as the native WGSL. */
  float lift = 1.0;
  if (u_occl_lift.z != 0.0 || u_occl_lift.w != 0.0) {
    lift = clamp(dot(frag_px - u_occl_lift.xy, u_occl_lift.zw), 0.0, 1.0);
  }
  if (lift <= 0.0) return 1.0;
  float t = smoothstep(r - u_occl_params.w * share, r, d);
  return mix(1.0, mix(u_occl_params.y, 1.0, t), s * lift);
}

/* World-overview distance haze - retail's walk-view DPCS, applied to BOTH
 * prim families: the overlay leaves run the cue on every prim they emit,
 * untextured F* / G* leaves included, so a flat-filled roof hazes like the
 * textured wall under it. DPCS moves the packet colour toward the far
 * colour by IR0 (v_fog_t): an untextured prim IS that colour, a textured
 * one is texel * colour / 128, so its far term is texel * far / 128.
 * u_haze_far is far / 128 with the DPCS 0xFF saturation folded in. Identity
 * when u_fog_enable is 0. */
vec3 apply_distance_fog(vec3 lit) {
  if (u_fog_enable == 0) return lit;
  return mix(lit, vec3(u_haze_far * (128.0 / 255.0)), v_fog_t);
}
vec3 apply_distance_fog_tex(vec3 lit, vec3 texel) {
  if (u_fog_enable == 0) return lit;
  return mix(lit, clamp(texel * u_haze_far, vec3(0.0), vec3(1.0)), v_fog_t);
}

/* How far along a texel-row move the sample stays on its own triangle - the
 * twin of engine-render's psx_row_reach. */
float psxRowReach(vec4 bary, vec4 stp) {
  float t = 1.0;
  for (int i = 0; i < 4; i++) {
    float q = bary[i] + stp[i];
    if (q < 0.0) t = min(t, max(bary[i], 0.0) / (bary[i] - q));
  }
  return t;
}

/* PSX mode's texel sample row (see main) - the twin of engine-render's
 * psx_sample_uv. uv_dy / bary_dy are GL's dFdy, a row up. */
vec2 psxSampleUv(vec2 uv, vec2 uv_dy, vec4 bary, vec4 bary_dy) {
  /* The clean frame: the UV truncated past the tie bias, as the window's
   * psx_sample_uv takes it - a texel boundary the UV sits on exactly (corners
   * sharing one V) otherwise falls a hair below it through uv * w / w, and the
   * page read a whole primitive a texel above the window's. */
  if (u_psx.z < 0.5) return uv + vec2(${glslFloat(PSX_TEXEL_TIE_BIAS)});
  /* The native target (engine-render's psx_texel_uv): the UV is the GPU's at
   * its sample point already, and the GPU rounds it to a texel. The sample
   * point is the pixel the tie nudge moved the primitive off
   * (PSX_NATIVE_TIE_ROWS; GL's window y runs up, so that is +dFdy). */
  if (u_psx.z >= 1.5) return uv + (u_flip_y != 0 ? vec2(0.0) : uv_dy * ${glslFloat(PSX_NATIVE_TIE_ROWS)}) + vec2(0.5 + ${glslFloat(PSX_TEXEL_TIE_BIAS)});
  float perRow = u_psx.y / 240.0;
  float rows = 0.5 * perRow;
  float margin = perRow / 64.0;
  float probe = rows + margin;
  float reach = psxRowReach(bary, bary_dy * probe) * probe;
  return uv + uv_dy * clamp(reach - margin, 0.0, rows);
}

/* The temporal frame's jitter in pixels, +y down (play_taa_frame's packet
 * [2..4], staged by renderAssembled while the temporal pass runs; zero - the
 * GL default - otherwise). The textured fragment takes its texel at the
 * unjittered pixel - the twin of engine-render's taa_dejittered: the jitter
 * moved the geometry by j, so the attributes the unjittered frame has at a
 * pixel are this frame's j away. A magnified texel then keeps its footprint
 * frame to frame and the resolve converges on the point-sampled texture,
 * not on its box-filtered average. */
uniform vec2 u_taa_jitter;

/* One attribute at the unjittered pixel - the twin of engine-render's
 * taa_unjittered. v_dy is GL's dFdy, a row up, and j.y runs down, so the
 * row term flips. */
vec4 taa_unjittered(vec4 v, vec4 v_dx, vec4 v_dy, vec2 j) {
  return v + v_dx * j.x - v_dy * j.y;
}

void main() {
  v_uv = v_uv_pw / v_affine_w;
  /* PSX mode's texel sample row - the twin of engine-render's psx_sample_uv:
   * the GPU takes a scanline's texels at the row itself, half a stage row
   * above the pixel centre this rasteriser samples. GL's window y runs up,
   * so the half row up is +dFdy; u_psx.y / 240 is framebuffer rows per stage
   * row. The move stops 1/64 stage row inside the fragment's own triangle
   * (PSX_ROW_EDGE_MARGIN): retail's row point is one the primitive covers,
   * and a sliver's huge UV row step would otherwise reach far outside its
   * texels. Taken ahead of any discard. */
  vec2 uv_dy = dFdy(v_uv);
  vec2 uv_dx = dFdx(v_uv);
  v_prim_bary = v_prim_bary_pw / v_affine_w;
  vec4 bary_dy = dFdy(v_prim_bary);
  vec4 bary_dx = dFdx(v_prim_bary);
  if (u_taa_jitter != vec2(0.0)) {
    /* A flipped scene pass (u_flip_y) runs its window rows down already. */
    float fy = u_flip_y != 0 ? -1.0 : 1.0;
    v_uv = taa_unjittered(vec4(v_uv, 0.0, 0.0), vec4(uv_dx, 0.0, 0.0),
      vec4(uv_dy * fy, 0.0, 0.0), u_taa_jitter).xy;
    v_prim_bary = taa_unjittered(v_prim_bary, bary_dx, bary_dy * fy, u_taa_jitter);
  }
  vec2 uv_raw = v_uv;
  if (u_gbuf != 0) g_word = u_gbuf == 2 ? stage_key_word() : gbuf_word();
  v_uv = psxSampleUv(v_uv, uv_dy, v_prim_bary, bary_dy);
  v_flat_rgba = v_flat_rgba_pw / v_affine_w;
  /* The Gouraud colour at the pixel, not at the tie nudge's sub-row. */
  vec4 rgba_dx = dFdx(v_flat_rgba), rgba_dy = dFdy(v_flat_rgba);
  /* One colour on every corner, past the rounding noise a constant
   * interpolates with (engine-render's pcsx_flat_shaded). */
  bool fill_flat = all(lessThan(fwidth(v_flat_rgba).rgb * 255.0, vec3(1.0 / 1024.0)));
  if (u_psx.z >= 1.5 && v_prim_n >= 3) {
    /* The GPU's own texel and colour byte at this pixel. GL's rows run up
     * except in a flipped pass. */
    float down = u_flip_y != 0 ? 1.0 : -1.0;
    vec2 host = primHostPoint();
    PrimTri tri = fragmentTri(host);
    if (u_tex_filter == 0) {
      v_uv = vec2(float(gpuInterp(tri, uv_raw.x, uv_dx.x, uv_dy.x * down, host) & 255),
                  float(gpuInterp(tri, uv_raw.y, uv_dx.y, uv_dy.y * down, host) & 255)) + 0.5;
    }
    for (int i = 0; i < 3; i++) {
      v_flat_rgba[i] = float(clamp(gpuInterp(tri, v_flat_rgba[i] * 255.0, rgba_dx[i] * 255.0,
                                             rgba_dy[i] * 255.0 * down, host), 0, 255)) / 255.0;
    }
  } else if (u_psx.z >= 0.5) {
    if (u_psx.z >= 1.5 && u_flip_y == 0) v_flat_rgba += rgba_dy * ${glslFloat(PSX_NATIVE_TIE_ROWS)};
    v_flat_rgba.rgb = floor(clamp(v_flat_rgba.rgb, 0.0, 1.0) * 255.0 + 0.504) / 255.0;
  }
  if (u_eclip_m.w > 0.5) {
    float ey = dot(u_eclip_m.xyz, v_obj_pos);
    if (ey < u_eclip_b.x || ey > u_eclip_b.y) discard;
  }
  float far_bucket_depth = u_log_depth_on != 0 ? logDepthOfW(depth_w()) : gl_FragCoord.z;
  if (u_stage_link > 1 && u_log_depth_on != 0) far_bucket_depth = logDepthOfW(stage_fx_w(depth_w()));
  /* A sloped far-bucket field ground cell draws under everything, as
   * retail's far bucket does: its depth goes into the thin slice in front of
   * the clear value, keeping its own per-pixel order inside the slice
   * (FIELD_FAR_BUCKET_DEPTH_SCALE in engine-render - same scale, mirrored for
   * this page's forward depth). */
  if (v_far_bucket > 2.5 && v_far_bucket < 3.5) {
    /* A frame drawn by entry: the bucket's cells share one depth, and the
     * grid's mesh runs in the emitter's order, whose first cell is the one on
     * top (engine-render's field_far_bucket_depth). */
    far_bucket_depth = 1.0 - 2.0e-6;
  } else if (v_far_bucket > 0.5 && v_far_bucket < 2.5) far_bucket_depth = 1.0 - (1.0 - far_bucket_depth) * 0.001;
  /* A whole draw the page marks far-bucket (u_far_slice: the battle ground
   * grid, which retail links into one far ordering-table entry) sits on one
   * depth just in front of the clear, behind everything else on the frame
   * (engine-render's pin_to_far_bucket / FAR_BUCKET_DEPTH, mirrored for this
   * page's forward depth). The grid is one flat layer with no order of its
   * own to keep. */
  if (u_far_slice == 1) {
    /* A frame drawn by entry staged the entry's own depth (primMeanW). */
    if (v_far_bucket < 3.5) far_bucket_depth = 1.0 - 1.0e-6;
  }
  /* A sky copy's layer (2 the nearest, 6 the farthest: engine-render's
   * pin_to_far_bucket_layer and FAR_BUCKET_LAYER_DEPTHS). The scene's log
   * depth ends near 0.83 (w = 2^20) and the far-bucket ground starts at
   * 0.999; the layers share the room between, as natively. Of two panels of
   * one layer the nearer stands in front, by less than a step between layers
   * at any distance: a ground copy just under the lens stays behind the
   * scene. The bands are wide because 24 bits have to tell two panels a few
   * units apart at a sky's distance. */
  else if (u_far_slice > 1) {
    float w = max(depth_w(), 0.0);
    far_bucket_depth = 0.9 + 0.015 * float(u_far_slice - 2) + 0.012 * w / (w + 1.0e4);
  }
  gl_FragDepth = far_bucket_depth;
  /* Facet normal for the dynamic light, taken before any discard so the
   * derivatives sit in uniform control flow. Its sign follows the
   * framebuffer's Y direction, which the light's abs() makes irrelevant. */
  vec3 geo_n = cross(dFdx(v_obj_pos), dFdy(v_obj_pos));
  uint cba = v_cba_tsb.x;
  uint tsb = v_cba_tsb.y;
  /* Double-sided pair copies: draw only the copy facing the camera under
   * this view's parity (see u_pair_front). The CLUT decode below masks the
   * flag bit out ((cba >> 6) & 511 covers CBA bits 6..14 only). */
  /* PSX mode shows both copies of a pair whose halves face opposite ways:
   * retail links a quad on either half (engine-render's pair_copy_hidden).
   * Not in a battle (u_gte_sat.x 1), whose backdrop twins are one packet. */
  if ((cba & 0x8000u) != 0u && u_pair_front < 2
      && frontFacing() != (u_pair_front != 0)
      && !(u_psx.z >= 0.5 && u_gte_sat.x > 1.5 && quadFolded())) discard;
  /* Retail NCLIP: on this page's assembled chain the camera-facing (retail
   * front) copy is the BACK-facing one, which is exactly what u_pair_front
   * encodes - so the rejected half is gl_FrontFacing. */
  if (u_nclip_cull >= 2 && v_wound != 1 && frontFacing() && !quadFolded()
      && !gt4HalfEdgeOn(tsb)) discard;
  /* Word 1 keeps the other side: a mirrored sky copy, whose reflection turned
   * every winding round (render-kernels sky_fill::reflected_nclip). */
  if (u_nclip_cull == 1 && !frontFacing()) discard;
  if (u_semi_pass != 1 && foldedCellCovered(primHostPoint())) discard;
  /* Camera-occlusion fade: screen-door discard of fragments between the
   * camera and the player. Placed before the untextured early-return so
   * both prim families fade; identity while u_occl_focus.w is zero; actor
   * draws (u_occl_allow == 0) and environment the fade leaves solid
   * (u_occl_allow == 2) never fade. */
  /* The Bayer threshold is authored top-down, as the native renderer reads
   * it off its top-left pixel origin; the keep circle is in gl_FragCoord
   * space, where its focus is staged. */
  if ((u_occl_allow == 1 || u_occl_allow == 3)
      && occl_bayer(frag_top_px()) >= occl_keep(fragCoord().xy, gl_FragCoord.w)) discard;
  uint u_pix = uint(v_uv.x) & 255u;
  uint v_pix = uint(v_uv.y) & 255u;

  uint tpage_x = (tsb & 15u) * 64u;
  uint tpage_y = ((tsb >> 4u) & 1u) * 256u;
  uint depth   = (tsb >> 7u) & 3u;

  /* Prim semi-transparency enable: the TMD group mode byte's ABE bit, packed
   * by the mesh builders into bit 15 of the per-vertex TSB attribute. */
  bool prim_semi = (tsb & 0x8000u) != 0u || u_force_semi != 0;

  /* Untextured (flat/gouraud) prim path: the prim carries no UVs, so it would
   * sample empty VRAM and discard. Take its TMD packet colour instead and
   * return. Gated by u_use_flat_colors so no other draw is affected.
   *
   * THE PACKET COLOUR IS THE SHADING. Retail fills an untextured PSX prim
   * with the colour word directly - no modulation and no light source - and
   * then runs the GTE depth cue on it, which is exactly what the native
   * window's COLOR_MESH_SHADER_SRC does ("An untextured PSX prim is filled
   * with its packet colour directly ... The colour IS the baked shading").
   * This path used to multiply by a synthetic Lambert term
   * (0.45 + 0.55 * dot(n, -light)) off the screen-space geometric normal,
   * which is a viewer aid, not retail: on a battle-stage sky dome the panels
   * sweep through every azimuth, so the term paints repeating vertical
   * lighter bands across the sky and the mountain arc that the native window
   * does not draw. Same TMD, same second-copy transform - the divergence was
   * entirely this multiply. See docs/subsystems/renderer.md. */
  if (u_use_flat_colors != 0 && v_flat_rgba.a < 0.5) {
    /* No per-texel STP for untextured prims - the whole prim defers. */
    if (u_semi_pass == 0 && prim_semi) discard;
    if (u_semi_pass == 1 && !prim_semi) discard;
    if (u_gbuf != 0) { emit(vec4(0.0)); return; }
    /* Untextured prims pull to the DPCS far colour directly (retail: the
     * cue runs on the packet colour and there is no texel multiply).
     *
     * In prologue palette mode the corners carry the 4C E6 sepia rewrite
     * already (the vertex stage), the screen tint is the whole-pixel term and the cue
     * ramp is inert. Byte-for-byte the native COLOR_MESH shader's arm. */
    bool flat_palette = u_palette.w > 0.5;
    /* The GPU dithers a Gouraud fill and truncates a flat one; the packet kind
     * is TSB bit 12 on an untextured prim (BLEND_GOURAUD_BIT), else the
     * colour's own change across the fragment's quad. */
    bool fill_dithers = (tsb & 0x1000u) != 0u || !fill_flat;
    vec3 flat_base = v_flat_rgba.rgb;
    /* Native's colour-mesh format carries no normals, so its untextured
     * prims light off the facet normal alone - same here. A baked stream's
     * vertices sit in the page's world frame, not the object frame native
     * takes that facet in, so it hands the object facet over as its normal
     * (u_use_flat_colors 2). */
    flat_base = dyn_light(flat_base, vec3(0.0), u_use_flat_colors == 2 ? v_normal : geo_n,
                          (tsb & 0x2000u) != 0u);
    vec3 flat_lit = apply_distance_fog(flat_base);
    if (flat_palette) {
      emit(vec4(semi_out(psx_write5(flat_lit * u_palette.rgb, fill_dithers && !dither_cut())), 1.0));
      return;
    }
    if (v_cued == 0) flat_lit = grade_near(flat_lit);
    /* An untextured prim's colour is shading arithmetic in both passes, so
     * it dithers in both (native COLOR_MESH fs_main and blend_pass_color). */
    float flat_ir0 = v_cued != 0 ? 0.0 : cue_ir0(v_view_z);
    vec3 flat_cued = mix(flat_lit, dyn_far(u_cue_far), flat_ir0);
    if (u_psx.z >= 0.5 && flat_ir0 > 0.0) {
      /* The GTE's own precision, twin of engine-render's psx_fill_cue_gte. */
      vec3 c = floor(flat_lit * 255.0 + 0.5);
      vec3 f = floor(clamp(dyn_far(u_cue_far), 0.0, 1.0) * 255.0 + 0.5);
      float w = floor(flat_ir0 * 4096.0 + 0.5);
      vec3 inner = floor((f - c) * 16.0 * w / 4096.0);
      flat_cued = clamp(floor((c * 16.0 + inner) / 16.0) / 255.0, 0.0, 1.0);
    }
    emit(vec4(semi_out(psx_write5(flat_cued, fill_dithers && !dither_cut())), 1.0));
    return;
  }

  uint raw;
  vec4 color;
  bool palette_on = u_palette.w > 0.5;
  if (u_tex_filter != 0) {
    /* The opt-in filter (see bilinear_prim_texel / xbr_prim_texel): raw
     * becomes the winning class's stand-in word, the palette law already
     * applied per tap. */
    bool stp_routes = prim_semi && u_semi_pass >= 0;
    UvRect lim = prim_uv_limits(uv_raw, uv_dx, uv_dy, v_prim_bary, bary_dx, bary_dy);
    PrimTexel ft;
    if (u_tex_filter == 1) {
      ft = bilinear_prim_texel(v_uv, lim, cba, tsb, palette_on, stp_routes);
    } else {
      ft = xbr_prim_texel(v_uv, uv_dx, uv_dy, lim, cba, tsb, palette_on, stp_routes);
    }
    raw = ft.word;
    color = ft.color;
  } else {
  if (depth == 0u) {
    /* 4bpp: 4 nibbles per VRAM word */
    int vx = int(tpage_x + (u_pix >> 2u));
    int vy = int(tpage_y + v_pix);
    uint word = texelFetch(u_vram, ivec2(vx, vy), 0).r;
    uint nibble = u_pix & 3u;
    uint pal_idx = (word >> (nibble * 4u)) & 15u;
    int cx = int((cba & 63u) * 16u + pal_idx);
    int cy = int((cba >> 6u) & 511u);
    raw = texelFetch(u_vram, ivec2(cx, cy), 0).r;
  } else if (depth == 1u) {
    /* 8bpp: 2 bytes per VRAM word */
    int vx = int(tpage_x + (u_pix >> 1u));
    int vy = int(tpage_y + v_pix);
    uint word = texelFetch(u_vram, ivec2(vx, vy), 0).r;
    uint byte_sel = u_pix & 1u;
    uint pal_idx = (word >> (byte_sel * 8u)) & 255u;
    int cx = int((cba & 63u) * 16u + pal_idx);
    int cy = int((cba >> 6u) & 511u);
    raw = texelFetch(u_vram, ivec2(cx, cy), 0).r;
  } else {
    /* 15bpp direct */
    int vx = int(tpage_x + u_pix);
    int vy = int(tpage_y + v_pix);
    raw = texelFetch(u_vram, ivec2(vx, vy), 0).r;
  }
  /* Prologue palette-collapse grade, asset half: retail rewrites the scene's
   * uploaded CLUTs at load, so the law runs on the decoded texel word here
   * (exactly equivalent). Applied BEFORE the transparency test, which the
   * law preserves (0 -> 0, STP kept). */
  if (palette_on && palette_law_reaches(cba, depth)) raw = palette_law_word(raw);
  color = bgr555_to_rgba(raw);
  }
  /* PSX per-texel semi-transparency gate: inside an ABE prim, only texels
   * with the STP bit set blend; STP=0 texels stay opaque. */
  bool texel_blends = prim_semi && ((raw >> 15u) & 1u) == 1u;

  /* PSX transparency: BGR555 == 0 with STP == 0 is "fully transparent".
   * Discard so cutout textures (grates, foliage, dialog windows) don't
   * paint solid quads. Matches engine-render's WGSL fragment shader.
   *
   * Assembled-scene path can opt out: in the kingdom world-map view
   * many TMDs share CLUT rows in VRAM (~40 TMDs, ~50 TIMs), so a prim's
   * effective CLUT can be the wrong TIM's data and produce all-zero
   * samples that would discard the whole landmark. With u_no_discard
   * we fall back to a flat tint derived from the (cba, tsb) bits so
   * the geometry at least registers as a coloured silhouette. */
  if (color.a <= 0.0) {
    if (u_no_discard != 0) {
      /* Deterministic-per-prim grey-blue tint from the texture-page bits. */
      float t = float((tsb ^ cba) & 31u) / 31.0;
      color = vec4(0.25 + 0.35 * t, 0.30 + 0.30 * t, 0.45, 1.0);
    } else {
      discard;
    }
  }

  /* Two-pass semi-transparency: the opaque pass defers blending texels, the
   * blend pass draws only them (u_semi_pass -1 = legacy single pass). */
  if (u_semi_pass == 0 && texel_blends) discard;
  if (u_semi_pass == 1 && !texel_blends) discard;
  /* The G-buffer takes its word, not the colour: past the last discard, the
   * light and the shadow taps are left out. */
  if (u_gbuf != 0) { emit(vec4(0.0)); return; }

  /* THE FIELD LIGHTING MODEL. Retail issues no GTE light op at all on either
   * of its TMD render paths: a textured prim is blended by the PSX GPU as
   *     out = texel * colour / 128
   * where colour is the prim's baked packet word (0x80 = the texel
   * unchanged, 0x00 blacks it out, 0xFF brightens by ~2x). The word arrives
   * as v_flat_rgba.rgb, normalised, so the byte-space / 128 is * 255/128
   * here. This is the same arithmetic as the native renderer's psx_modulate
   * (crates/engine-render/src/shaders.rs), and dropping it flattens the scene
   * to the raw texel - across a town's env packs ~81% of colour components
   * sit below 0x80 and ~12% above, so BOTH tails of the contrast go.
   *
   * What used to be here was a synthetic Lambert
   * (0.45 + 0.55 * dot(n, -u_light)) off the screen-space geometric normal of
   * v_world - a bare-geometry viewer aid, not retail, and the last of it on
   * this host. See docs/tooling/host-drift.md. */
  /* In palette mode the corners carry the rewrite already. */
  vec3 prim_color = v_flat_rgba.rgb;
  /* Retail order: DPCS blends the PACKET COLOUR toward the far colour, then
   * the GPU multiplies the texel by the result and saturates (twin of
   * engine-render's psx_cue_colour, which says what the other order loses on
   * a bright texture). The grade tints the near term only. Palette mode
   * replaces the pixel multiply with the texel + packet collapse above
   * (grade_near would double-grade), carries the global screen tint
   * whole-pixel, and holds the cue ramp inert. */
  float ir0 = palette_on ? 0.0 : cue_ir0(v_view_z);
  if (v_cued != 0) {
    /* The corners carry the cue already. */
  } else if (ir0 > 0.0 && u_psx.z >= 0.5) {
    /* The GTE's own precision (twin of engine-render's psx_cue_colour_gte):
     * DPCS floors its sum, so any IR0 toward a darker far colour takes a
     * whole unit off - the battle backdrop's IR0 = 1 hands the GPU 0x7F for
     * its baked 0x80 words. */
    vec3 c = floor(clamp(grade_near(prim_color), 0.0, 1.0) * 255.0 + 0.5);
    vec3 f = floor(clamp(u_cue_far, 0.0, 1.0) * 255.0 + 0.5);
    float w = floor(ir0 * 4096.0 + 0.5);
    vec3 inner = floor((f - c) * 16.0 * w / 4096.0);
    prim_color = clamp(floor((c * 16.0 + inner) / 16.0), 0.0, 255.0) / 255.0;
  } else if (ir0 > 0.0) {
    prim_color = clamp(mix(grade_near(prim_color), u_cue_far, ir0), vec3(0.0), vec3(1.0));
  }
  vec3 lit = clamp(color.rgb * prim_color * (255.0 / 128.0),
                   vec3(0.0), vec3(1.0));
  /* PSX mode blends at the GPU's precision: the 5-bit texel times the colour
   * byte, (t5 * c8) >> 4, which the write then cuts (psx_write5). Twin
   * of engine-render's psx_modulate_gpu: the display expansion of the texel
   * (t5 * 255 / 31) reads every modulated texel up to 2.8% too bright. */
  if (u_psx.z >= 0.5) {
    vec3 t5 = floor(clamp(color.rgb, 0.0, 1.0) * 31.0 + 0.5);
    lit = min(floor(t5 * floor(prim_color * 255.0 + 0.5) / 16.0), vec3(255.0)) / 255.0;
  }
  /* Opt-in dynamic light over the baked shading (identity when off), at
   * native's point in the chain: after the modulate. */
  lit = dyn_window(dyn_light(lit, v_normal, geo_n, (tsb & 0x2000u) != 0u),
                   color.rgb, (tsb & 0x1000u) != 0u);

  lit = apply_distance_fog_tex(lit, color.rgb);

  if (palette_on) {
    lit = clamp(lit * u_palette.rgb, vec3(0.0), vec3(1.0));
  } else if (ir0 <= 0.0) {
    lit = grade_near(lit);
  }

  /* Ghost (after-image) draw: keep the cutout silhouette (the discard above
   * already ran) but replace the colour with the caller's tint, weighted by
   * the lit texel's luminance so the echo keeps the pose's internal shading
   * structure. Blending is the caller's (additive, depth-read-only). */
  if (u_ghost.a > 0.0) {
    float luma = dot(lit, vec3(0.299, 0.587, 0.114));
    emit(vec4(u_ghost.rgb * (0.35 + 0.65 * luma) * u_ghost.a, 1.0));
    return;
  }

  /* PSX mode cuts the texture-blended value to 5 bits, dithered or not, on
   * the opaque pass and ahead of the blend equation alike. Off it the blend
   * pass keeps its truncated foreground. */
  if (u_psx.z >= 0.5) {
    emit(vec4(u_semi_pass == 1 ? semi_out(psx_write5(lit, !dither_cut())) : psx_write5(lit, !dither_cut()), 1.0));
    return;
  }
  emit(vec4(u_semi_pass == 1 ? semi_out(psx_blend_foreground(lit)) : lit, 1.0));
}
`;

/* Enhanced lighting's glow sprites (halos + soft light shafts) - the GLSL
 * twin of engine-render's GLOW_SHADER_SRC. The quads arrive pre-expanded
 * from the engine (`scene_lighting::glow_vertices`) in the retail Y-down
 * frame, so u_mvp carries this page's Y flip. Drawn additively with the
 * depth test on and depth writes off; the kind rides colour.w (0 = halo,
 * 1 = shaft). */
const GLOW_VS_SRC = `#version 300 es
precision highp float;
uniform mat4 u_mvp;
in vec3 a_position;
in vec2 a_uv;
in vec4 a_color;
out vec2 v_uv;
out vec4 v_color;
out float v_depth_w;
void main() {
  gl_Position = u_mvp * vec4(a_position, 1.0);
  v_uv = a_uv;
  v_color = a_color;
  v_depth_w = gl_Position.w;
}
`;

const GLOW_FS_SRC = `#version 300 es
precision highp float;
in vec2 v_uv;
in vec4 v_color;
in float v_depth_w;
out vec4 o_color;
/* The glow is depth-tested against the scene, so it must compare in the
 * scene's depth space: the play page's mesh program writes log2(w)
 * (LOG_DEPTH_GLSL) on its perspective frames, and a halo that wrote the
 * rasterised gl_FragCoord.z (~0.99 at field distances) against a log
 * buffer (~0.4) failed LEQUAL almost everywhere - the halos vanished. */
uniform int u_log_depth_on;
${LOG_DEPTH_GLSL}
void main() {
  gl_FragDepth = u_log_depth_on != 0 ? logDepthOfW(v_depth_w) : gl_FragCoord.z;
  float f;
  if (v_color.w > 0.5) {
    float x = clamp(1.0 - v_uv.x * v_uv.x, 0.0, 1.0);
    f = x * x * clamp(1.0 - v_uv.y, 0.0, 1.0);
  } else {
    float x = clamp(1.0 - dot(v_uv, v_uv), 0.0, 1.0);
    f = x * x;
  }
  o_color = vec4(v_color.rgb * f, 1.0);
}
`;

/* Depth-only shadow pass for the enhanced-lighting point lights - the GLSL
 * twin of engine-render's SHADOW_MESH_SHADER_SRC. Position only, bound at the
 * main program's a_position location so every mesh VAO draws through it
 * unchanged; u_mvp = light view-projection * the draw's model matrix. The
 * fragment stage writes nothing: the target is the light's own depth layer,
 * never the scene's buffer, and cutout texels shadow as solid (the native
 * pass's accepted approximation too). */
const SHADOW_VS_SRC = `#version 300 es
precision highp float;
uniform mat4 u_mvp;
in vec3 a_position;
void main() {
  gl_Position = u_mvp * vec4(a_position, 1.0);
}
`;

const SHADOW_FS_SRC = `#version 300 es
precision highp float;
void main() {}
`;
