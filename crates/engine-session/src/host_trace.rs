//! One host-agnostic sample of a session's simulation state, for comparing
//! two hosts tick by tick.
//!
//! Both play hosts run a [`BootSession`] (the native window over the cpal
//! output, the browser page over its own sink), so a sample taken off the
//! session reads the same fields on either side. What a host wraps around
//! the session tick - its step order, its modal arms, the pad word it hands
//! the world - shows up here only through what it does to the world, which
//! is the point: two hosts fed one pad script must leave the same state.
//!
//! Each [`HostTraceFrame`] field is one **channel**. [`first_divergences`]
//! reports, per channel, the first frame two traces disagree on, so a
//! report reads "the camera parted at tick 12, the RNG at tick 40" rather
//! than one opaque mismatch. The cheap structured channels (positions, the
//! camera words, the RNG) are spelled out; the wide ones (flag banks, the
//! roster, the bag) are folded to a 64-bit digest, where only "equal or not"
//! is meaningful.
//!
//! The audio channel is the director's command record - what the host's
//! routing asked for, not what an output sounded - so it compares across
//! two different outputs; a session with no director reports `None`.
//!
//! Not sampled, on purpose: the play clock (each host advances it off its
//! own wall clock) and anything a renderer owns.

use std::hash::{Hash, Hasher};

use legaia_engine_audio::AudioSink;

use crate::BootSession;
use crate::audio_director::command_log::TargetFreeHasher;

/// One active actor slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorTrace {
    /// Slot index in `World::actors`.
    pub slot: u8,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    /// 12-bit heading (`render_26`).
    pub heading: u16,
}

/// One sample. See the module docs for what each channel covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostTraceFrame {
    /// The session's frame counter after the sample's tick.
    pub frames: u64,
    /// Loaded scene label.
    pub scene: Option<String>,
    /// `World::mode`, as its debug name.
    pub mode: String,
    /// The retail mode word the session's seat holds (`_DAT_8007B83C`).
    pub seat: usize,
    /// Mode-change edges the seat has taken.
    pub seat_edges: u64,
    /// `World::frame`.
    pub world_frame: u64,
    /// The world `rand()` stream state.
    pub rng: u32,
    /// Field-VM program counter.
    pub field_pc: usize,
    /// Every active actor slot.
    pub actors: Vec<ActorTrace>,
    /// The field NPCs' live positions (`FieldNpcState::positions`), by
    /// placement slot: villagers are not `World::actors` slots.
    pub npcs: Vec<(u8, i16, i16)>,
    /// The retail camera globals: pitch / yaw / roll (12-bit), eye-space
    /// translation, stored focus.
    pub cam: ([i32; 3], [i32; 3], [i32; 3]),
    /// System flags, the story bitmap, the scratch flag word and the region
    /// mask.
    pub flags: u64,
    /// The active party, the leader and the money, then one line a roster
    /// record: its extra Goods slots and a digest of each 64 bytes, so a
    /// difference names the record and the run of bytes it is in.
    pub party: Vec<String>,
    /// The item bag.
    pub bag: u64,
    /// The open dialog request's text id, whether an inline dialogue runner
    /// is live, and the placement slot an inline talk runs for.
    pub dialog: (Option<u16>, bool, Option<u8>),
    /// `World::battle_ctx` (the action SM's context).
    pub battle: u64,
    /// `World::field_ctx` (the field VM's context).
    pub field_ctx: u64,
    /// Whether the pause menu is open, and where its field wipe stands.
    pub menu: (bool, legaia_engine_system::pause_wipe::PauseWipe),
    /// The open menu-overlay screen (shop, prize exchange), which each
    /// host holds beside the session rather than in it: whether it is open,
    /// its UI frame word, the shop's opening fade, its state byte and cursor,
    /// and the shop screen it shows. `None` from [`sample`], which sees only
    /// the session; [`sample_with_overlay`] fills it.
    pub overlay: Option<OverlayTrace>,
    /// The op-`0x49` merchant gate (`ShopState::shop_armed`), whether a shop
    /// is open (`shop_open`) and whether one is staged for the hosts' drain.
    pub shop: (bool, bool, bool),
    /// The naming prompt (`PartyState::name_entry`), as its debug form:
    /// cursor, entered glyphs and confirm state.
    pub naming: Option<u64>,
    /// The world's pad: the published word and the one before it (what the
    /// field's edges are cut from), and the retail pump's held word (what
    /// the cursor auto-repeat counts on). A host that publishes or pumps on
    /// a tick the other does not parts here.
    pub pad: (u16, u16, u16),
    /// The retail pad pump's whole state, folded: its edge words, the
    /// 32-vsync history ring and the window kernel's cursor auto-repeat
    /// (chord and count). A host that pumps, or resets the repeat, on a tick
    /// the other does not parts here before any list's cursor steps on it.
    pub pad_pump: u64,
    /// The frame-step sequence: the step in force (`DAT_1F800393`), its
    /// floor, the frame-cost model's price, the wall wait still owed, the
    /// step the next frame resolves, and whether this vsync opened a game
    /// frame. Two hosts that price a frame apart step apart here, ahead of
    /// whatever the extra or missing pass then moves.
    pub steps: (u8, u8, Option<i32>, Option<u8>, Option<u8>, bool),
    /// What the frame-cost model prices the next field frame from, folded:
    /// every [`FieldFrameFeatures`] term
    /// (`World::field_frame_features`), `None` outside a priced mode or
    /// before the camera has published a view. The model must read world
    /// state only, so a term a host reports into it (the party readout's
    /// decision, a drawn table's GPU time) parts here when the hosts differ.
    ///
    /// [`FieldFrameFeatures`]: legaia_engine_core::world::field_frame_cost::FieldFrameFeatures
    pub cost: Option<u64>,
    /// The field fog pool (`World::fog`), folded. Its render step runs in
    /// each host's draw path (`BootSession::step_field_fog`), and the frame
    /// price reads the quads it leaves, so a host that draws a frame the
    /// other does not parts here.
    pub fog: u64,
    /// What the scene's actors are bound to: which slots carry a model, the
    /// idle clip each plays and the pose it holds, the lead's locomotion
    /// clip (its slot, frame and walking flag), and every placed NPC's clip
    /// cursor. A host that binds these from its mesh upload rather than
    /// from the scene parts here (`scene_actors::bind_scene_actors`).
    pub bindings: u64,
    /// What a battle's stage build leaves on the world: the stage class
    /// (`battle.stage_outdoor`), the backdrop depth-cue weight it ramps, the
    /// fog's stage luminance cap and each actor's battle texture slot. A
    /// host that writes these from its battle mesh build parts here.
    pub battle_stage: u64,
    /// Every battle body's presentation words, in the clear: actor slot, the
    /// `+0x21C` arm (`render_flag`), the colour word's lanes, the blend and
    /// the mode word (`flag_word`, whose top byte the tint pass reads for the
    /// draw's semi-transparency). Both hosts draw a body's tint and blend
    /// from these through one draw plan, so a picture that differs while
    /// this channel agrees is a draw-side difference.
    pub battle_bodies: Vec<(u8, u8, u32, u32, u32)>,
    /// The audio director's command record
    /// ([`crate::audio_director::AudioCommandLog`]): how many commands the
    /// host's routing has issued and their digest. `None` with no director
    /// attached.
    pub audio: Option<(u64, u64)>,
    /// The switches a launch sets on the world - the native window's
    /// command-line switches, the page's settings: the behaviour toggles,
    /// the locomotion rules (terrain follow, leading-edge walls, precise
    /// movement, run default), solid and live NPCs, the frame grab and the
    /// camera distance. Two hosts at their defaults must agree here; a
    /// switch one host sets and the other ignores parts this channel.
    pub switches: u64,
}

/// The host-held menu-overlay screen's state ([`HostTraceFrame::overlay`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayTrace {
    pub open: bool,
    pub ui_frame: u32,
    pub fade: Option<u8>,
    pub state: u8,
    pub cursor: u8,
    pub phase: Option<legaia_engine_menus::shop::ShopScreenPhase>,
    /// A window-7 / window-8 notice of the pause menu is up or sliding out
    /// (`MenuRuntime::notice_held`).
    pub notice: bool,
}

/// [`sample`], plus the host's menu-overlay screen.
pub fn sample_with_overlay<S: AudioSink>(
    session: &BootSession<S>,
    menu: &legaia_engine_menu_runtime::menu_runtime::MenuRuntime,
) -> HostTraceFrame {
    let mut f = sample(session);
    f.overlay = Some(OverlayTrace {
        open: menu.is_open(),
        ui_frame: menu.ui_frame(),
        fade: menu.shop_curtain(),
        state: menu.ctx_state(),
        cursor: menu.cursor(),
        phase: menu.shop_screen_phase(),
        notice: menu.notice_held(),
    });
    f
}

fn digest<T: Hash + ?Sized>(v: &T) -> u64 {
    let mut h = TargetFreeHasher::new();
    v.hash(&mut h);
    h.finish()
}

fn debug_digest<T: std::fmt::Debug + ?Sized>(v: &T) -> u64 {
    digest(format!("{v:?}").as_str())
}

/// Sample `session` now.
pub fn sample<S: AudioSink>(session: &BootSession<S>) -> HostTraceFrame {
    let world = &session.host.world;
    let g = &session.camera.globals;
    let angles = g.angles();
    let actors = world
        .actors
        .iter()
        .enumerate()
        .filter(|(_, a)| a.active)
        .map(|(i, a)| ActorTrace {
            slot: i as u8,
            x: i32::from(a.move_state.world_x),
            y: i32::from(a.move_state.world_y),
            z: i32::from(a.move_state.world_z),
            heading: (a.move_state.render_26 as u16) & 0xFFF,
        })
        .collect();
    let mut npcs: Vec<(u8, i16, i16)> = world
        .npcs
        .positions
        .iter()
        .map(|(&slot, &(x, z))| (slot, x, z))
        .collect();
    npcs.sort_unstable();
    let flags = {
        let f = &world.flags;
        digest(&(
            f.system_flags.as_slice(),
            f.story_flag_bits.as_slice(),
            f.story_flags,
            f.extra_flags,
        ))
    };
    let party = {
        let p = &world.party;
        let head = format!(
            "active {:?} leader {:?} money {}",
            p.active_party, p.party_leader_slot, p.money
        );
        let records = p.roster.members.iter().enumerate().map(|(i, m)| {
            let runs: Vec<String> = m
                .raw
                .chunks(64)
                .map(|c| format!("{:04x}", digest(&c) as u16))
                .collect();
            format!("record {i}: {:?} {}", m.extra_goods, runs.join(" "))
        });
        std::iter::once(head).chain(records).collect()
    };
    HostTraceFrame {
        frames: session.frames,
        scene: session.host.scene.as_ref().map(|s| s.name.clone()),
        mode: format!("{:?}", world.mode),
        seat: session.mode_seat.game_mode().as_index(),
        seat_edges: session.mode_seat.edges(),
        world_frame: world.frame,
        rng: world.rng_state,
        field_pc: world.field_pc,
        actors,
        npcs,
        cam: (
            [angles[0] & 0xFFF, angles[1] & 0xFFF, angles[2] & 0xFFF],
            g.tr_eye(),
            g.focus_stored(),
        ),
        flags,
        party,
        bag: debug_digest(&world.party.inventory),
        dialog: (
            world.dialog.current.as_ref().map(|d| d.text_id),
            world.dialog.inline.is_some(),
            world.dialog.active_inline_slot,
        ),
        battle: debug_digest(&world.battle_ctx),
        field_ctx: debug_digest(&world.field_ctx),
        menu: (session.field_menu_is_open(), *session.pause_wipe()),
        overlay: None,
        shop: (
            world.shops.shop_armed,
            world.shops.shop_open,
            world.shops.pending_shop.is_some(),
        ),
        naming: world.party.name_entry.as_ref().map(debug_digest),
        pad: (
            world.input.pad(),
            world.input.pad_prev(),
            world.input.retail_pad().held as u16,
        ),
        pad_pump: debug_digest(world.input.retail_pad()),
        cost: world
            .field_frame_priced_mode()
            .then(|| world.field_frame_features())
            .flatten()
            .map(|f| debug_digest(&(f, world.field_cost_hud_drawn, world.field_drawn_table_cost))),
        fog: debug_digest(&world.fog),
        steps: {
            let c = &world.clock;
            (
                c.frame_step,
                c.frame_step_floor,
                c.frame_cost,
                c.pass_wait,
                c.next_frame_step,
                c.game_tick_fired,
            )
        },
        bindings: bindings_digest(world),
        switches: {
            let t = &world.toggles;
            let l = &world.locomotion;
            debug_digest(&(
                (
                    t.entry_pulse_enabled,
                    t.volumetric_fog,
                    t.live_gameplay_loop,
                    t.smarter_monster_targeting,
                    t.use_vm_dialogue,
                    t.use_damage_finish,
                    t.battle_command,
                    t.battle_camera,
                    t.overworld_marker_overlay,
                    t.battle_pass_rand_draw,
                ),
                (
                    l.follow_terrain_height,
                    l.leading_edge_wall_probes,
                    l.precise_movement,
                    l.run_default,
                ),
                (world.npcs.solid, world.npcs.animate),
                crate::session_switches::GameplayTweaks::from_toggles(t),
                world.ambient.frame_grab.enabled,
                session.camera.distance,
            ))
        },
        battle_bodies: world
            .actors
            .iter()
            .enumerate()
            .filter(|(_, a)| a.active && world.mode == legaia_engine_mode::mode::SceneMode::Battle)
            .map(|(i, a)| {
                let b = &a.battle;
                (
                    i as u8,
                    b.render_flag,
                    b.render_color,
                    b.render_blend,
                    b.flag_word,
                )
            })
            .collect(),
        audio: session
            .bgm
            .as_ref()
            .map(|d| (d.commands().count(), d.commands().digest())),
        battle_stage: {
            let tex: Vec<(usize, u8)> = world
                .actors
                .iter()
                .enumerate()
                .filter_map(|(i, a)| a.battle_tex_slot.map(|t| (i, t)))
                .collect();
            debug_digest(&(
                world.battle.stage_outdoor,
                world.battle_backdrop_cue().map(f32::to_bits),
                world.fog_volume.battle_luma.map(f32::to_bits),
                tex,
            ))
        },
    }
}

fn bindings_digest(world: &legaia_engine_core::world::World) -> u64 {
    debug_digest(&bindings_parts(world))
}

fn bindings_parts(world: &legaia_engine_core::world::World) -> impl std::fmt::Debug + use<'_> {
    let slots: Vec<String> = world
        .actors
        .iter()
        .enumerate()
        .filter(|(_, a)| a.tmd_binding.is_some() || a.active_animation.is_some())
        .map(|(i, a)| {
            format!(
                "{i}:{}:{}:{:?}",
                a.tmd_binding.is_some(),
                a.active_animation.is_some(),
                a.pose_frame
            )
        })
        .collect();
    let lead = world.locomotion.player_anim.as_ref().map(|p| {
        (
            p.walking,
            p.leader,
            p.retail_slot(),
            p.scene_record(),
            p.active_frame_count(),
            p.idle.cursor(),
            p.walk.cursor(),
        )
    });
    (slots, lead, &world.npcs.clip_cursors)
}

/// What [`HostTraceFrame::fog`] folds, without the records and quads: the
/// counts, the gates and the cameras a host feeds the pool, so a fog line that
/// parts names the field behind it.
fn fog_parts(world: &legaia_engine_core::world::World) -> impl std::fmt::Debug + use<'_> {
    let f = &world.fog;
    (
        ("live", f.live, "cap", f.cap, "gate", f.gate),
        ("dt", f.pending_dt, f.last_dt),
        ("records", f.records.len(), "regions", f.regions.len()),
        (
            "quads",
            f.quads.len(),
            "margin",
            f.margin.len(),
            f.margin_quads.len() + f.beside_quads.len(),
        ),
        ("overworld", f.overworld, f.curve_bias),
        ("window", f.view_window),
        ("depth_view", &f.depth_view),
        ("quads_view", &f.quads_view),
    )
}

/// What [`sample_text`] prints: the sample, and in the clear what its digests of
/// the bindings and the audio record fold, so a difference between two hosts'
/// traces names the slot or the command.
pub fn sample_text<S: AudioSink>(
    session: &BootSession<S>,
    menu: &legaia_engine_menu_runtime::menu_runtime::MenuRuntime,
) -> String {
    let log = session
        .bgm
        .as_ref()
        .map(|d| d.commands().recent().collect::<Vec<_>>());
    let world = &session.host.world;
    format!(
        "{:#?}\nbindings_parts: {:?}\naudio_recent: {:?}\nfog_parts: {:?}\ncost_parts: {:?}\nclip_parts: {:?}\n{}",
        sample_with_overlay(session, menu),
        bindings_parts(world),
        log,
        fog_parts(world),
        world
            .field_frame_priced_mode()
            .then(|| world.field_frame_features())
            .flatten()
            .map(|f| (f, world.field_cost_hud_drawn, world.field_drawn_table_cost)),
        // The field NPCs' clip players (slot, clip, cursor): the poses the
        // frame-cost model's object paths read.
        world
            .npc_clip_players()
            .iter()
            .map(|(s, p)| (*s, p.clip_id(), p.cursor()))
            .collect::<Vec<_>>(),
        // The live after-images, on a frame that has any.
        world
            .field_clones()
            .map(|c| format!(
                "clone: {} {:?} {} {:?}\n",
                c.link_rank, c.pose, c.cursor, c.tint
            ))
            .collect::<String>(),
    )
}

/// The channel names [`first_divergences`] reports, in field order.
pub const CHANNELS: &[&str] = &[
    "scene",
    "mode",
    "seat",
    "seat_edges",
    "world_frame",
    "rng",
    "field_pc",
    "actors",
    "npcs",
    "cam",
    "flags",
    "party",
    "bag",
    "dialog",
    "battle",
    "field_ctx",
    "menu",
    "overlay",
    "shop",
    "naming",
    "pad",
    "pad_pump",
    "steps",
    "cost",
    "fog",
    "bindings",
    "battle_stage",
    "battle_bodies",
    "audio",
    "switches",
];

fn channel_equal(a: &HostTraceFrame, b: &HostTraceFrame, ch: &str) -> bool {
    match ch {
        "scene" => a.scene == b.scene,
        "mode" => a.mode == b.mode,
        "seat" => a.seat == b.seat,
        "seat_edges" => a.seat_edges == b.seat_edges,
        "world_frame" => a.world_frame == b.world_frame,
        "rng" => a.rng == b.rng,
        "field_pc" => a.field_pc == b.field_pc,
        "actors" => a.actors == b.actors,
        "npcs" => a.npcs == b.npcs,
        "cam" => a.cam == b.cam,
        "flags" => a.flags == b.flags,
        "party" => a.party == b.party,
        "bag" => a.bag == b.bag,
        "dialog" => a.dialog == b.dialog,
        "battle" => a.battle == b.battle,
        "field_ctx" => a.field_ctx == b.field_ctx,
        "menu" => a.menu == b.menu,
        "overlay" => a.overlay == b.overlay,
        "shop" => a.shop == b.shop,
        "naming" => a.naming == b.naming,
        "pad" => a.pad == b.pad,
        "pad_pump" => a.pad_pump == b.pad_pump,
        "steps" => a.steps == b.steps,
        "cost" => a.cost == b.cost,
        "fog" => a.fog == b.fog,
        "bindings" => a.bindings == b.bindings,
        "battle_stage" => a.battle_stage == b.battle_stage,
        "battle_bodies" => a.battle_bodies == b.battle_bodies,
        "audio" => a.audio == b.audio,
        "switches" => a.switches == b.switches,
        _ => true,
    }
}

/// Per channel, the index of the first sample the two traces disagree on
/// (`None` = equal over the common length).
pub fn first_divergences(
    a: &[HostTraceFrame],
    b: &[HostTraceFrame],
) -> Vec<(&'static str, Option<usize>)> {
    CHANNELS
        .iter()
        .map(|&ch| {
            let at = a.iter().zip(b).position(|(x, y)| !channel_equal(x, y, ch));
            (ch, at)
        })
        .collect()
}

/// `LEGAIA_DIAG_TICK_DIGEST=<path>`: one line per session tick, appended to
/// `<path>`, sampled at the head of [`BootSession::tick`] - after the host
/// set the tick's pad word and before the world steps. Two drivers of one
/// fight (the retail comparison's headless seed and its `play-window`
/// image child) write into one file, each line led by its process id and
/// session frame; the first line two sessions disagree on is where they
/// parted (`scripts/ci/tick-digest-diff.py`). The line carries the pad word,
/// the stream, the action SM's context, the field compass, the player's
/// engaged bit, mode word, scene, position and dialog pager state, the
/// backdrop pair's depth-cue weight beside the latch `ctx[+0x243]` (`bd=`),
/// the close-up accumulator and yaw counter (`acc=` / `yb=`), the battle camera and every
/// active actor's ground, HP and clip cursor - the channels a battle replay
/// rides on - and none of the per-host clocks.
pub fn emit_tick_digest<S: AudioSink>(session: &BootSession<S>) {
    use std::io::Write;
    use std::sync::{Mutex, OnceLock};
    static OUT: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
    let out = OUT.get_or_init(|| {
        let path = std::env::var_os("LEGAIA_DIAG_TICK_DIGEST")?;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
            .map(Mutex::new)
    });
    let Some(out) = out else {
        return;
    };
    let world = &session.host.world;
    let mut line = format!(
        "{:?} pad={:04x} rng={:08x} flow={:?} st={:02x} act={} ctx={:016x}",
        world.mode,
        world.input.pad(),
        world.rng_state,
        world.battle.flow,
        world.battle_ctx.action_state,
        world.battle_ctx.active_actor,
        debug_digest(&world.battle_ctx),
    );
    line.push_str(&format!(" az={}", world.locomotion.camera_azimuth));
    // The field camera's retail globals: pitch `0x8007B790`, yaw `0x8007B792`,
    // `H` `0x8007B6F4` and the stored focus `0x80089118` / `0x80089120`, which
    // the free-running comparison reads beside retail's
    // (`scripts/ci/free-run.py`).
    let g = &session.camera.globals.0;
    line.push_str(&format!(
        " cam={},{},{},{},{}",
        g[0], g[1], g[9], g[6], g[8]
    ));
    // How many system flags are set in the bank's first 0x200 bytes
    // (`0x80085758..`, up to the item bag): the story's progress as one
    // number both sides can count.
    let set_flags: u32 = world
        .flags
        .system_flags
        .iter()
        .take(0x200)
        .map(|b| b.count_ones())
        .sum();
    line.push_str(&format!(" sf={set_flags}"));
    // Whether the last tick was a game frame, and the frame step: retail's
    // pacer ring cursor `0x8007B758` moves once a game frame.
    line.push_str(&format!(
        " gt={},{}",
        u8::from(world.clock.game_tick_fired),
        world.clock.frame_step
    ));
    // What a gate-synchronised replay cuts its beats on
    // (`scripts/ci/gate-replay.py`).
    let player = world
        .player_actor_slot
        .and_then(|s| world.actors.get(usize::from(s)))
        .map(|a| &a.move_state);
    // `pg=` is the pager state `_DAT_801F2734` the open box mirrors, or `-`.
    let pager = world
        .dialog
        .inline
        .as_ref()
        .and_then(|r| r.panel.as_ref())
        .or_else(|| world.script_dialog_panel())
        .and_then(|panel| panel.window())
        .map(|w| w.phase.retail_state());
    line.push_str(&format!(
        " eng={} gm={} sc={} pl={} pg={}",
        u8::from(world.script_context_engages_player()),
        session.mode_seat.game_mode().as_index(),
        world.active_scene_label,
        player.map_or_else(
            || "-".to_string(),
            |m| format!("{},{},{}", m.world_x, m.world_y, m.world_z)
        ),
        pager.map_or_else(|| "-".to_string(), |p| format!("{p:02x}")),
    ));
    // The battle clock's frame step (`DAT_1F800393`'s twin).
    let (parts, ghosts) = world.battle_frame_load();
    line.push_str(&format!(
        " fs={} fl={parts},{ghosts} xa={} bd={},{}",
        world.battle_frame_step(),
        world.audio.battle_xa_busy_frames,
        world.battle.backdrop_cue,
        world.battle_ctx.gauge_rearm_latch,
    ));
    if let Some(cam) = world.battle.camera.as_ref() {
        line.push_str(&format!(
            " acc={} yb={}",
            cam.close_up_accum(),
            cam.action_yaw_base()
        ));
    }
    if let Some(cam) = world.battle.camera.as_ref() {
        let p = cam.framing_pose();
        line.push_str(&format!(
            " cam={:?}/{}/{:.1},{:.1},{:?}",
            cam.phase(),
            cam.is_gliding(),
            p.pitch,
            p.yaw,
            p.tr,
        ));
    }
    for (i, a) in world.actors.iter().enumerate().take(8) {
        if !a.active {
            continue;
        }
        line.push_str(&format!(
            " | {i}:{},{},{} h{} c{:?}",
            a.move_state.world_x,
            a.move_state.world_z,
            a.battle.facing_angle & 0xFFF,
            a.battle.hp,
            a.battle_animation
                .as_ref()
                .map(|p| (p.action_id(), p.cursor_sixteenths())),
        ));
    }
    if let Ok(mut f) = out.lock() {
        // Process and session frame first, so one file holding several
        // sessions (a parent and its child) splits back into runs.
        let _ = writeln!(f, "{} {} {line}", std::process::id(), session.frames);
    }
}
