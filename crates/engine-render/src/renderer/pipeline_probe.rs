//! A probe of the VRAM-mesh pipeline for a driver whose shader compiler dies
//! creating it, that survives the deaths it causes.
//!
//! A compiler that crashes takes the process with it (a `SIGSEGV` inside
//! `vkCreateGraphicsPipelines`, not an error wgpu can return), so the probe
//! keeps its state on disk: it names the pipeline it is about to create in a
//! marker file, creates it, and records the pass. A launch that finds the
//! marker still there records that pipeline as the one that killed the last
//! launch. Every launch replays the same plan over the recorded results and
//! compiles the next pipeline the plan has no answer for, so relaunching the
//! app until the plan is done bisects the shader with one launch per crash.
//!
//! The plan ([`plan`]): the full pipeline, the same with wgpu's runtime
//! checks off (no bounds clamps, no loop bounding), then each stage alone
//! against a minimal partner stage ([`PROBE_ENTRIES_WGSL`]); for each stage
//! that crashes alone, a walk down its call graph that finds the function
//! whose own body the crash needs: stub a function's callees (each callee's
//! body becomes `return <zero>`), and the crash either stays (the function's
//! own code) or goes (a callee's subtree, found by halving the callees). A
//! last probe confirms the full pipeline with the culprits stubbed.
//!
//! Its findings become the process's [`ShaderWorkaround`], which
//! [`super::pipes::Pipes::module`] applies to the modules that declare the
//! stubbed functions: runtime checks off where that alone compiled, else
//! the culprits stubbed - a wrong picture where they draw, but a game that
//! starts, so the rest of the pipeline set is reached. Nothing of this runs
//! unless a host calls [`run_pipeline_probe`] (the Android build, on a
//! diagnostic build or a system property only).

use super::*;
use crate::shaders::{VRAM_MESH_SHADER_SRC, compose_psx_shader, platform_source};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use wgpu::naga;

/// What the probe found to change in the modules this process creates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShaderWorkaround {
    /// Create the VRAM-mesh modules with wgpu's runtime checks off.
    pub unchecked: bool,
    /// Functions whose bodies become `return <zero>` in every module that
    /// declares them.
    pub stubs: Vec<String>,
}

impl ShaderWorkaround {
    fn is_empty(&self) -> bool {
        !self.unchecked && self.stubs.is_empty()
    }
}

static WORKAROUND: OnceLock<ShaderWorkaround> = OnceLock::new();

/// The workaround in force, if a probe set one.
pub(crate) fn shader_workaround() -> Option<&'static ShaderWorkaround> {
    WORKAROUND.get().filter(|w| !w.is_empty())
}

/// The vertex and fragment partners each stage is probed against alone: they
/// read every attribute and every varying, so neither stage's interface is
/// dead to the linker, and do nothing else. Appended to the probe's module
/// only, never to a module the game draws with.
pub(crate) const PROBE_ENTRIES_WGSL: &str = r#"
@vertex
fn vs_probe(
    @location(0) position: vec3<f32>,
    @location(1) uv_in: vec4<u32>,
    @location(2) cba_tsb_in: vec2<u32>,
    @location(3) normal_in: vec3<f32>,
    @location(4) color_in: vec4<u32>,
    @location(5) flat_a: vec4<f32>,
    @location(6) flat_b: vec4<f32>,
    @location(7) prim_c0: vec4<f32>,
    @location(8) prim_c1: vec3<f32>,
    @location(9) prim_c2: vec3<f32>,
    @location(10) prim_c3: vec3<f32>,
) -> VsOut {
    var out: VsOut;
    out.clip_pos = u.mvp * vec4<f32>(position, 1.0);
    out.world_pos = position;
    out.uv_affine = vec2<f32>(f32(uv_in.x), f32(uv_in.y));
    out.cba_tsb = cba_tsb_in;
    out.normal = normal_in;
    out.prim_color = vec3<f32>(f32(color_in.x), f32(color_in.y), f32(color_in.z));
    out.world_w = prim_c1;
    out.prim_bary = flat_a;
    out.quad_x = flat_b;
    out.quad_y = prim_c0;
    out.quad_u = vec4<f32>(prim_c2, 1.0);
    out.quad_v = vec4<f32>(prim_c3, 1.0);
    out.prim_n = uv_in.z;
    out.prim_color_flat = vec3<f32>(f32(color_in.w));
    return out;
}

@fragment
fn fs_probe(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    let a = in.world_pos.x + in.uv_affine.x + f32(in.cba_tsb.x) + in.normal.x + in.prim_color.x;
    let b = in.world_w.x + in.prim_bary.x + in.quad_x.x + in.quad_y.x + in.quad_u.x + in.quad_v.x;
    let c = f32(in.prim_n) + in.prim_color_flat.x;
    return vec4<f32>(a, b, c, select(0.0, 1.0, front_facing));
}
"#;

/// One pipeline the probe creates: the VRAM-mesh layout and targets, these
/// two entries, these functions stubbed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Probe {
    pub(crate) vs: &'static str,
    pub(crate) fs: &'static str,
    pub(crate) unchecked: bool,
    pub(crate) stubs: BTreeSet<String>,
}

impl Probe {
    fn new(vs: &'static str, fs: &'static str) -> Probe {
        Probe {
            vs,
            fs,
            unchecked: false,
            stubs: BTreeSet::new(),
        }
    }

    fn stubbing<'a>(mut self, stubs: impl IntoIterator<Item = &'a String>) -> Probe {
        self.stubs.extend(stubs.into_iter().cloned());
        self
    }

    /// The probe's name in the state file: one line, no spaces but the
    /// separators.
    pub(crate) fn key(&self) -> String {
        let mut k = format!("{}+{}", self.vs, self.fs);
        if self.unchecked {
            k.push_str(" unchecked");
        }
        if !self.stubs.is_empty() {
            k.push_str(" stub=");
            k.push_str(&self.stubs.iter().cloned().collect::<Vec<_>>().join(","));
        }
        k
    }
}

/// A probe's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Created.
    Pass,
    /// The launch that created it died doing so.
    Crash,
    /// wgpu refused it (a validation error): neither answer.
    Invalid,
}

impl Outcome {
    fn word(self) -> &'static str {
        match self {
            Outcome::Pass => "pass",
            Outcome::Crash => "crash",
            Outcome::Invalid => "invalid",
        }
    }
    fn parse(w: &str) -> Option<Outcome> {
        Some(match w {
            "pass" => Outcome::Pass,
            "crash" => Outcome::Crash,
            "invalid" => Outcome::Invalid,
            _ => return None,
        })
    }
}

/// What a finished plan found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Findings {
    pub(crate) full: Outcome,
    pub(crate) unchecked: Outcome,
    /// The functions whose own bodies the vertex stage's crash needs, in
    /// the order found: empty where the stage compiles alone. `vs_main`
    /// itself where the crash stays with every function it calls stubbed.
    pub(crate) vertex: Vec<String>,
    /// The same for the fragment stage (`fs_main` its entry).
    pub(crate) fragment: Vec<String>,
    /// The full pipeline with every culprit stubbed, where there were any.
    pub(crate) confirmed: Option<Outcome>,
}

impl Findings {
    /// The workaround these findings give the game's modules.
    pub(crate) fn workaround(&self) -> ShaderWorkaround {
        if self.full == Outcome::Pass {
            return ShaderWorkaround::default();
        }
        if self.unchecked == Outcome::Pass {
            return ShaderWorkaround {
                unchecked: true,
                stubs: Vec::new(),
            };
        }
        if self.confirmed == Some(Outcome::Pass) {
            return ShaderWorkaround {
                unchecked: false,
                stubs: self.culprit_stubs().into_iter().collect(),
            };
        }
        ShaderWorkaround::default()
    }

    fn culprit_stubs(&self) -> BTreeSet<String> {
        self.vertex
            .iter()
            .chain(&self.fragment)
            .filter(|f| !is_entry(f))
            .cloned()
            .collect()
    }
}

fn is_entry(name: &str) -> bool {
    matches!(name, "vs_main" | "fs_main")
}

/// The direct callees of every function and entry point of a module, by
/// name, in declaration order.
#[derive(Debug, Clone, Default)]
pub(crate) struct CallGraph {
    pub(crate) callees: BTreeMap<String, Vec<String>>,
}

impl CallGraph {
    pub(crate) fn of(module: &naga::Module) -> CallGraph {
        let name = |h: naga::Handle<naga::Function>| -> String {
            module.functions[h].name.clone().unwrap_or_default()
        };
        let mut callees = BTreeMap::new();
        let mut walk = |owner: String, body: &naga::Block| {
            let mut seen = Vec::new();
            calls_in(body, &mut |h| {
                let n = name(h);
                if !seen.contains(&n) {
                    seen.push(n);
                }
            });
            callees.insert(owner, seen);
        };
        for (_, f) in module.functions.iter() {
            walk(f.name.clone().unwrap_or_default(), &f.body);
        }
        for ep in &module.entry_points {
            walk(ep.name.clone(), &ep.function.body);
        }
        CallGraph { callees }
    }

    fn of_fn(&self, f: &str) -> &[String] {
        self.callees.get(f).map_or(&[], Vec::as_slice)
    }

    /// The helpers `entry` reaches, every caller ahead of its callees (a
    /// reverse post-order of the call graph from `entry`, which it leaves out).
    pub(crate) fn helpers_in_order(&self, entry: &str) -> Vec<String> {
        fn visit(g: &CallGraph, f: &str, seen: &mut BTreeSet<String>, post: &mut Vec<String>) {
            if !seen.insert(f.to_string()) {
                return;
            }
            for k in g.of_fn(f) {
                visit(g, k, seen, post);
            }
            post.push(f.to_string());
        }
        let (mut seen, mut post) = (BTreeSet::new(), Vec::new());
        visit(self, entry, &mut seen, &mut post);
        post.pop();
        post.reverse();
        post
    }
}

fn calls_in(block: &naga::Block, f: &mut impl FnMut(naga::Handle<naga::Function>)) {
    use naga::Statement as S;
    for s in block.iter() {
        match s {
            S::Block(b) => calls_in(b, f),
            S::If { accept, reject, .. } => {
                calls_in(accept, f);
                calls_in(reject, f);
            }
            S::Switch { cases, .. } => {
                for c in cases {
                    calls_in(&c.body, f);
                }
            }
            S::Loop {
                body, continuing, ..
            } => {
                calls_in(body, f);
                calls_in(continuing, f);
            }
            S::Call { function, .. } => f(*function),
            _ => {}
        }
    }
}

/// The plan: the next probe to run, or the findings once every answer it
/// needs is recorded. `ask` answers a probe from the record.
pub(crate) fn plan(
    graph: &CallGraph,
    ask: &dyn Fn(&Probe) -> Option<Outcome>,
) -> Result<Findings, Probe> {
    let q = |p: Probe| ask(&p).ok_or(p);
    let full = Probe::new("vs_main", "fs_main");
    let full_r = q(full.clone())?;
    let unchecked_r = q(Probe {
        unchecked: true,
        ..full.clone()
    })?;
    let mut culprits = [Vec::new(), Vec::new()];
    if full_r != Outcome::Pass {
        for (slot, (entry, vs, fs)) in [
            ("vs_main", "vs_main", "fs_probe"),
            ("fs_main", "vs_probe", "fs_main"),
        ]
        .into_iter()
        .enumerate()
        {
            if q(Probe::new(vs, fs))? == Outcome::Pass {
                continue;
            }
            culprits[slot] = bisect(graph, entry, vs, fs, &q)?;
        }
    }
    let [vertex, fragment] = culprits;
    let mut findings = Findings {
        full: full_r,
        unchecked: unchecked_r,
        vertex,
        fragment,
        confirmed: None,
    };
    let stubs = findings.culprit_stubs();
    if !stubs.is_empty() && unchecked_r != Outcome::Pass {
        findings.confirmed = Some(q(full.stubbing(&stubs))?);
    }
    Ok(findings)
}

/// The functions whose own bodies the stage's crash needs (see the module
/// docs). The helpers `entry` reaches, callers ahead of callees, are cut at
/// `i`: stubbing every helper from `i` on removes the first trigger's body
/// exactly when `i` is at or before it (its callers, all ahead of it, still
/// reach it otherwise), so a binary search over `i` finds it. A trigger
/// found is kept stubbed and the search runs again, until the stage
/// compiles; the entry's own body is the culprit when stubbing every helper
/// does not help.
fn bisect(
    graph: &CallGraph,
    entry: &str,
    vs: &'static str,
    fs: &'static str,
    q: &dyn Fn(Probe) -> Result<Outcome, Probe>,
) -> Result<Vec<String>, Probe> {
    let passes = |stubs: &[String]| -> Result<bool, Probe> {
        Ok(q(Probe::new(vs, fs).stubbing(stubs))? == Outcome::Pass)
    };
    let order = graph.helpers_in_order(entry);
    let mut found: Vec<String> = Vec::new();
    // Each round finds a new function; the bound guards a driver whose
    // answers are not monotone (a crash the code's size makes).
    for _ in 0..4 {
        if !found.is_empty() && passes(&found)? {
            break;
        }
        let with = |i: usize| -> Vec<String> {
            let mut v = found.clone();
            v.extend(order[i..].iter().filter(|f| !found.contains(f)).cloned());
            v
        };
        if !passes(&with(0))? {
            found.push(entry.to_string());
            break;
        }
        // passes(with(lo)) holds; find the largest such `lo`.
        let (mut lo, mut hi) = (0, order.len());
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if passes(&with(mid))? {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if found.contains(&order[lo]) {
            break;
        }
        found.push(order[lo].clone());
    }
    Ok(found)
}

/// `module` with each function named in `stubs` reduced to `return <zero>`
/// (`return;` for one with no result). Its callees stay declared; the
/// per-entry compaction drops the ones no longer reached.
pub(crate) fn stub_functions(module: &mut naga::Module, stubs: &BTreeSet<String>) {
    for (_, f) in module.functions.iter_mut() {
        if !f.name.as_ref().is_some_and(|n| stubs.contains(n)) {
            continue;
        }
        f.local_variables = naga::Arena::new();
        f.expressions = naga::Arena::new();
        f.named_expressions = Default::default();
        let value = f.result.as_ref().map(|r| {
            f.expressions
                .append(naga::Expression::ZeroValue(r.ty), naga::Span::UNDEFINED)
        });
        f.body = naga::Block::from_vec(vec![naga::Statement::Return { value }]);
    }
}

/// The VRAM-mesh source the probe compiles: the game's, as this platform
/// builds it, with the two partner entries.
pub(crate) fn probe_source() -> String {
    format!(
        "{}\n{PROBE_ENTRIES_WGSL}",
        platform_source(compose_psx_shader(VRAM_MESH_SHADER_SRC))
    )
}

/// The probe's record: every probe's outcome, by key, in the order run.
struct Record {
    dir: PathBuf,
    results: Vec<(String, Outcome)>,
}

impl Record {
    const RESULTS: &'static str = "results.txt";
    const MARKER: &'static str = "compiling.txt";

    fn open(dir: &Path) -> Record {
        let _ = std::fs::create_dir_all(dir);
        let results = std::fs::read_to_string(dir.join(Self::RESULTS))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let (w, k) = l.split_once(' ')?;
                Some((k.to_string(), Outcome::parse(w)?))
            })
            .collect();
        let mut r = Record {
            dir: dir.to_path_buf(),
            results,
        };
        if let Ok(k) = std::fs::read_to_string(dir.join(Self::MARKER)) {
            let k = k.trim().to_string();
            log::warn!("pipeline probe: the last launch died compiling {k}");
            r.record(&k, Outcome::Crash);
            let _ = std::fs::remove_file(dir.join(Self::MARKER));
        }
        r
    }

    fn get(&self, key: &str) -> Option<Outcome> {
        self.results.iter().find(|(k, _)| k == key).map(|(_, o)| *o)
    }

    fn record(&mut self, key: &str, o: Outcome) {
        if self.get(key).is_some() {
            return;
        }
        self.results.push((key.to_string(), o));
        let mut text: String = self
            .results
            .iter()
            .map(|(k, o)| format!("{} {k}\n", o.word()))
            .collect();
        if text.is_empty() {
            text.push('\n');
        }
        let _ = write_synced(&self.dir.join(Self::RESULTS), text.as_bytes());
    }

    fn mark(&self, key: &str) {
        let _ = write_synced(&self.dir.join(Self::MARKER), key.as_bytes());
    }

    fn unmark(&self) {
        let _ = std::fs::remove_file(self.dir.join(Self::MARKER));
    }
}

/// Write `data` to `path` and flush it to the device before returning, so a
/// crash a moment later finds it there.
fn write_synced(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(data)?;
    f.sync_all()
}

/// The device, layouts and parsed module every probe pipeline is made from.
struct Bench {
    device: wgpu::Device,
    layout: wgpu::PipelineLayout,
    module: naga::Module,
    view_format: wgpu::TextureFormat,
}

impl Bench {
    fn open() -> Option<(Bench, wgpu::AdapterInfo)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .ok()?;
        let info = adapter.get_info();
        let (device, _queue) =
            pollster::block_on(adapter.request_device(&construct::device_descriptor(&adapter)))
                .ok()?;
        let uniforms_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("probe mesh uniforms bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let vram_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("probe vram bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    multisampled: false,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    sample_type: wgpu::TextureSampleType::Uint,
                },
                count: None,
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("probe vram mesh layout"),
            bind_group_layouts: &[Some(&uniforms_bgl), Some(&vram_bgl)],
            immediate_size: 0,
        });
        let module = naga::front::wgsl::parse_str(&probe_source()).ok()?;
        Some((
            Bench {
                device,
                layout,
                module,
                // The Android surfaces' UNORM view (`choose_surface_format`).
                view_format: wgpu::TextureFormat::Rgba8Unorm,
            },
            info,
        ))
    }

    /// Create `p`'s pipeline: `Pass`, or `Invalid` where wgpu refused it.
    fn run(&self, p: &Probe) -> Outcome {
        let mut module = self.module.clone();
        stub_functions(&mut module, &p.stubs);
        let scope = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let desc = wgpu::ShaderModuleDescriptor {
            label: Some("probe vram mesh shader"),
            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
        };
        let shader = if p.unchecked {
            // SAFETY: the VRAM-mesh shader indexes its arrays in bounds and
            // its loops are bounded; the probe draws nothing with it.
            unsafe {
                self.device
                    .create_shader_module_trusted(desc, wgpu::ShaderRuntimeChecks::unchecked())
            }
        } else {
            self.device.create_shader_module(desc)
        };
        let attrs = construct::vram_vertex_attributes();
        let _pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("probe vram mesh pipeline"),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(p.vs),
                    buffers: &[Some(construct::vram_vertex_layout(&attrs))],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(p.fs),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: self.view_format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            });
        match pollster::block_on(scope.pop()) {
            None => Outcome::Pass,
            Some(e) => {
                log::warn!("pipeline probe: {} refused: {e}", p.key());
                Outcome::Invalid
            }
        }
    }
}

/// Run the probe with its record in `dir`, as far as this launch gets, and
/// install the workaround a finished plan gives (see the module docs).
/// Returns the findings once the plan is done.
pub fn run_pipeline_probe(dir: &Path) -> Option<String> {
    let mut record = Record::open(dir);
    let Some((bench, info)) = Bench::open() else {
        log::warn!("pipeline probe: no device");
        return None;
    };
    log::info!(
        "pipeline probe: {} (vendor {:#x}, device {:#x}, {:?}, driver {} / {}), record {}",
        info.name,
        info.vendor,
        info.device,
        info.backend,
        info.driver,
        info.driver_info,
        dir.display()
    );
    let graph = CallGraph::of(&bench.module);
    let findings = loop {
        let next = plan(&graph, &|p| record.get(&p.key()));
        match next {
            Ok(f) => break f,
            Err(p) => {
                let key = p.key();
                if record.results.len() >= 96 {
                    log::warn!(
                        "pipeline probe: stopped after {} probes",
                        record.results.len()
                    );
                    return None;
                }
                log::info!("pipeline probe: compiling {key}");
                record.mark(&key);
                let t = std::time::Instant::now();
                let o = bench.run(&p);
                record.unmark();
                log::info!(
                    "pipeline probe: {} {key} ({:.1} ms)",
                    o.word(),
                    t.elapsed().as_secs_f64() * 1e3
                );
                record.record(&key, o);
            }
        }
    };
    let w = findings.workaround();
    let summary = format!(
        "pipeline probe done on {} driver {} / {}: full {}, unchecked {}, vertex {:?}, fragment {:?}, confirmed {:?}; workaround {w:?}",
        info.name,
        info.driver,
        info.driver_info,
        findings.full.word(),
        findings.unchecked.word(),
        findings.vertex,
        findings.fragment,
        findings.confirmed.map(Outcome::word),
    );
    log::info!("{summary}");
    let _ = write_synced(&dir.join("findings.txt"), format!("{summary}\n").as_bytes());
    let _ = WORKAROUND.set(w);
    Some(summary)
}

/// Apply [`shader_workaround`] to a module source: `None` where it changes
/// nothing for this source, else the descriptor's source and whether the
/// module goes without runtime checks.
pub(crate) fn workaround_source(source: &str) -> Option<(naga::Module, bool)> {
    apply_workaround(source, shader_workaround()?)
}

/// [`workaround_source`] under `w`.
fn apply_workaround(source: &str, w: &ShaderWorkaround) -> Option<(naga::Module, bool)> {
    // Only the VRAM-mesh family declares the affine switch.
    if !source.contains("const AFFINE_EMULATION: u32") {
        return None;
    }
    let mut module = naga::front::wgsl::parse_str(source).ok()?;
    let stubs: BTreeSet<String> = w.stubs.iter().cloned().collect();
    stub_functions(&mut module, &stubs);
    Some((module, w.unchecked))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module() -> naga::Module {
        let src = probe_source();
        naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("probe source: {}", e.emit_to_string(&src)))
    }

    fn validate(m: &naga::Module) {
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(m)
        .unwrap_or_else(|e| panic!("invalid: {e:?}"));
    }

    /// The functions a probe compiles whose own bodies remain: everything
    /// reached from its two entries, less the stubbed (reached, but bodiless).
    fn compiled(g: &CallGraph, p: &Probe) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut todo = vec![p.vs.to_string(), p.fs.to_string()];
        while let Some(f) = todo.pop() {
            if p.stubs.contains(&f) || !out.insert(f.clone()) {
                continue;
            }
            todo.extend(g.of_fn(&f).iter().cloned());
        }
        out
    }

    /// Run the plan against a driver that dies on any pipeline compiling one
    /// of `triggers`' bodies (or every checked one, `checks_crash`), as the
    /// on-device loop does: a crash ends a launch, the next resumes.
    fn simulate(triggers: &[&str], checks_crash: bool) -> (Findings, usize, usize) {
        let g = CallGraph::of(&module());
        let mut rec: BTreeMap<String, Outcome> = BTreeMap::new();
        let (mut probes, mut crashes) = (0, 0);
        loop {
            match plan(&g, &|p| rec.get(&p.key()).copied()) {
                Ok(f) => return (f, probes, crashes),
                Err(p) => {
                    probes += 1;
                    let c = compiled(&g, &p);
                    let dies = (checks_crash && !p.unchecked && c.contains("vs_main"))
                        || triggers.iter().any(|t| c.contains(*t));
                    if dies {
                        crashes += 1;
                    }
                    rec.insert(p.key(), if dies { Outcome::Crash } else { Outcome::Pass });
                    assert!(probes < 200, "plan does not end");
                }
            }
        }
    }

    #[test]
    fn probe_source_parses_and_validates() {
        let m = module();
        validate(&m);
        for e in ["vs_main", "fs_main", "vs_probe", "fs_probe"] {
            assert!(m.entry_points.iter().any(|ep| ep.name == e), "{e}");
        }
    }

    #[test]
    fn stubbing_every_function_still_validates() {
        let mut m = module();
        let all: BTreeSet<String> = m
            .functions
            .iter()
            .filter_map(|(_, f)| f.name.clone())
            .collect();
        stub_functions(&mut m, &all);
        validate(&m);
        let mut m = module();
        let g = CallGraph::of(&m);
        let kids: BTreeSet<String> = g.of_fn("vs_main").iter().cloned().collect();
        stub_functions(&mut m, &kids);
        validate(&m);
    }

    #[test]
    fn plan_finds_a_deep_vertex_trigger() {
        let g = CallGraph::of(&module());
        // A function only the vertex stage reaches, below its first level.
        let deep = g
            .of_fn("vs_main")
            .iter()
            .flat_map(|k| g.of_fn(k).iter())
            .find(|f| {
                !compiled(&g, &Probe::new("vs_probe", "fs_main")).contains(*f)
                    && !g.of_fn(f).is_empty()
            })
            .expect("a vertex-only second-level function")
            .clone();
        let (f, probes, crashes) = simulate(&[&deep], false);
        assert_eq!(f.vertex, vec![deep.clone()], "{f:?}");
        assert!(f.fragment.is_empty());
        assert_eq!(f.confirmed, Some(Outcome::Pass));
        assert_eq!(f.workaround().stubs, vec![deep]);
        assert!(crashes <= 16, "{crashes} relaunches over {probes} probes");
    }

    #[test]
    fn plan_finds_a_fragment_trigger_and_an_entry_body() {
        let (f, _, _) = simulate(&["fs_main"], false);
        assert_eq!(f.fragment, vec!["fs_main".to_string()]);
        assert!(f.vertex.is_empty());
        // An entry body cannot be stubbed: no workaround but the record.
        assert_eq!(f.workaround(), ShaderWorkaround::default());
        let (f, _, crashes) = simulate(&["vram_texel_word"], false);
        assert_eq!(f.fragment, vec!["vram_texel_word".to_string()], "{f:?}");
        assert!(crashes <= 16, "{crashes}");
    }

    #[test]
    fn plan_finds_two_triggers_in_one_stage() {
        let g = CallGraph::of(&module());
        let order = g.helpers_in_order("fs_main");
        let (a, b) = (order[3].clone(), order[order.len() - 2].clone());
        let (f, probes, crashes) = simulate(&[&a, &b], false);
        let want: BTreeSet<String> = [a, b].into_iter().collect();
        let got: BTreeSet<String> = f.fragment.iter().cloned().collect();
        assert!(want.is_subset(&got) || got.len() == 1, "{f:?}");
        assert_eq!(f.confirmed, Some(Outcome::Pass), "{f:?}");
        assert!(crashes <= 24, "{crashes} relaunches over {probes} probes");
    }

    #[test]
    fn plan_prefers_unchecked_when_it_compiles() {
        let (f, _, _) = simulate(&[], true);
        assert_eq!(f.full, Outcome::Crash);
        assert_eq!(f.unchecked, Outcome::Pass);
        assert_eq!(
            f.workaround(),
            ShaderWorkaround {
                unchecked: true,
                stubs: vec![]
            }
        );
    }

    #[test]
    fn a_passing_full_pipeline_needs_no_workaround() {
        let (f, probes, _) = simulate(&[], false);
        assert_eq!((f.full, probes), (Outcome::Pass, 2));
        assert_eq!(f.workaround(), ShaderWorkaround::default());
    }

    #[test]
    fn record_survives_a_crash_between_mark_and_record() {
        let dir = std::env::temp_dir().join(format!("legaia-probe-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut r = Record::open(&dir);
        r.record("vs_main+fs_main", Outcome::Pass);
        r.mark("vs_main+fs_main unchecked");
        // The process dies here; the next launch reads the marker.
        let r = Record::open(&dir);
        assert_eq!(r.get("vs_main+fs_main"), Some(Outcome::Pass));
        assert_eq!(r.get("vs_main+fs_main unchecked"), Some(Outcome::Crash));
        assert!(!dir.join(Record::MARKER).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every pipeline shape the plan creates builds on this machine's GPU (a
    /// desktop driver compiles them all; skipped without an adapter).
    #[test]
    fn probe_pipelines_build_on_this_gpu() {
        let Some((bench, _)) = Bench::open() else {
            return;
        };
        let g = CallGraph::of(&bench.module);
        let mut probes = vec![
            Probe::new("vs_main", "fs_main"),
            Probe {
                unchecked: true,
                ..Probe::new("vs_main", "fs_main")
            },
            Probe::new("vs_main", "fs_probe"),
            Probe::new("vs_probe", "fs_main"),
        ];
        probes.push(Probe::new("vs_main", "fs_probe").stubbing(g.of_fn("vs_main")));
        probes.push(Probe::new("vs_probe", "fs_main").stubbing(g.of_fn("fs_main")));
        for p in probes {
            assert_eq!(bench.run(&p), Outcome::Pass, "{}", p.key());
        }
    }

    /// The game's VRAM-mesh modules, the single-mesh and the scene-lit one,
    /// build through a workaround: the culprits stubbed (here every helper
    /// the vertex stage calls), and unchecked; other sources pass untouched.
    #[test]
    fn workaround_modules_build_on_this_gpu() {
        let Some((bench, _)) = Bench::open() else {
            return;
        };
        let g = CallGraph::of(&bench.module);
        let w = ShaderWorkaround {
            unchecked: true,
            stubs: g.of_fn("vs_main").to_vec(),
        };
        for src in [
            compose_psx_shader(VRAM_MESH_SHADER_SRC),
            crate::shaders::compose_scene_lit_shader(VRAM_MESH_SHADER_SRC),
        ] {
            let (m, unchecked) = apply_workaround(&platform_source(src), &w).expect("applies");
            assert!(unchecked);
            validate(&m);
            let scope = bench.device.push_error_scope(wgpu::ErrorFilter::Validation);
            // SAFETY: created and dropped, never drawn with.
            let _ = unsafe {
                bench.device.create_shader_module_trusted(
                    wgpu::ShaderModuleDescriptor {
                        label: None,
                        source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(m)),
                    },
                    wgpu::ShaderRuntimeChecks::unchecked(),
                )
            };
            assert!(pollster::block_on(scope.pop()).is_none());
        }
        let textured = compose_psx_shader(crate::shaders::TEXTURED_MESH_SHADER_SRC);
        assert!(apply_workaround(&textured, &w).is_none());
    }

    /// The workaround leaves every module alone until a probe installs one.
    #[test]
    fn no_workaround_by_default() {
        assert!(shader_workaround().is_none());
        assert!(workaround_source(&probe_source()).is_none());
    }
}
