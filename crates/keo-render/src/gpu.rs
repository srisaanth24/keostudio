//! Thin wgpu layer: fullscreen passes, a texture pool and pixel read-back. Metal on macOS, Direct3D 12 or Vulkan on Windows.
use keo_core::{KeoError, Result};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use wgpu::util::DeviceExt;

pub const FMT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const OUT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms { pub p: [f32; 96], pub res: [f32; 2], pub time: f32, pub mb: f32, pub dir: [f32; 2], pub k: f32, pub prog: f32 }
impl Uniforms { pub fn new(params: &[f32]) -> Self { let mut u: Self = bytemuck::Zeroable::zeroed(); u.p[..params.len().min(96)].copy_from_slice(&params[..params.len().min(96)]); u.k = 1.0; u } }

type Slot = (wgpu::Texture, wgpu::TextureView);
/// Textures waiting to be used again. Held memory is limited, because laptops share it with everything else.
#[derive(Default)]
struct Spare { map: HashMap<(u32, u32, wgpu::TextureFormat), Vec<Slot>>, bytes: u64 }
fn weigh(w: u32, h: u32, f: wgpu::TextureFormat) -> u64 { w as u64 * h as u64 * f.block_copy_size(None).unwrap_or(8) as u64 }
type Pool = Arc<Mutex<Spare>>;
/// Texture that returns to the pool when dropped.
pub struct Tex { inner: Option<(wgpu::Texture, wgpu::TextureView)>, pub w: u32, pub h: u32, fmt: wgpu::TextureFormat, pool: Option<Pool> }
impl Tex { pub fn view(&self) -> &wgpu::TextureView { &self.inner.as_ref().unwrap().1 } pub fn raw(&self) -> &wgpu::Texture { &self.inner.as_ref().unwrap().0 } }
impl Drop for Tex { fn drop(&mut self) { if let (Some(p), Some(t)) = (&self.pool, self.inner.take()) { 
    let (mut p, n) = (p.lock(), weigh(self.w, self.h, self.fmt));
    if p.bytes + n > if keo_core::machine::tight() { 96 << 20 } else { keo_core::machine::pick(160 << 20, 384 << 20, 768 << 20) } { p.map.clear(); p.bytes = 0; }
    p.bytes += n; p.map.entry((self.w, self.h, self.fmt)).or_default().push(t);
} } }
pub type Img = Arc<Tex>;

pub struct Gpu { pub device: wgpu::Device, pub queue: wgpu::Queue, pub name: String, bgl: wgpu::BindGroupLayout, layout: wgpu::PipelineLayout, sampler: wgpu::Sampler, pipes: Mutex<HashMap<(u64, wgpu::TextureFormat), Arc<wgpu::RenderPipeline>>>, blank: wgpu::TextureView, blank3: wgpu::TextureView, pool: Pool, lost: Arc<AtomicBool>, fault: Arc<Mutex<Option<String>>> }

pub fn gpu() -> Result<&'static Gpu> {
    // A driver can restart or be updated while the app is open. The old device is then left behind and a new one made.
    static G: Mutex<Option<&'static Gpu>> = Mutex::new(None);
    static LOSSES: AtomicU32 = AtomicU32::new(0);
    let mut g = G.lock();
    if let Some(x) = *g { if !x.gone() { return Ok(x); } LOSSES.fetch_add(1, Relaxed); }
    let start = start::begin();
    let n = Gpu::new(start.max(if LOSSES.load(Relaxed) >= 4 { 2 } else { 0 }))?;
    *g = Some(Box::leak(Box::new(n)));
    Ok(g.unwrap())
}
/// Remembers a start that never finished. A graphics driver that takes the whole app down is not used the same way a third time.
mod start {
    use super::*;
    fn file() -> std::path::PathBuf { keo_core::data_dir().join("graphics-start") }
    static WAY: AtomicU32 = AtomicU32::new(0);
    /// 0 is the usual way, 1 the other graphics system, 2 drawing with the processor.
    pub fn way(fails: u32) -> u32 { (fails / 2).min(2) }
    pub fn read(s: &str, version: &str) -> u32 { s.split_once(' ').filter(|x| x.1.trim() == version).and_then(|x| x.0.parse().ok()).unwrap_or(0) }
    pub fn begin() -> u32 {
        match std::env::var("KEO_GRAPHICS").as_deref() { Ok("other") => return 1, Ok("software") => return 2, _ => {} }
        if !cfg!(windows) { return 0; }
        let v = env!("CARGO_PKG_VERSION");
        let n = read(&std::fs::read_to_string(file()).unwrap_or_default(), v);
        let _ = std::fs::write(file(), format!("{} {v}", n + 1));
        WAY.store(way(n), Relaxed);
        way(n)
    }
    /// The first picture arrived, so this way works.
    pub fn works() { static O: std::sync::Once = std::sync::Once::new(); if cfg!(windows) { O.call_once(|| { let _ = std::fs::write(file(), format!("{} {}", WAY.load(Relaxed) * 2, env!("CARGO_PKG_VERSION"))); }); } }
    #[test]
    fn a_driver_that_crashes_twice_is_avoided() { assert_eq!([0, 1, 2, 3, 4, 9].map(way), [0, 0, 1, 1, 2, 2]); assert_eq!(read("3 0.1.0", "0.1.0"), 3); assert_eq!(read("3 0.1.0", "0.2.0"), 0); assert_eq!(read("", "0.1.0"), 0); }
}
/// The adapters to try, best first. The last resort draws with the processor, which every Windows computer can do.
fn adapter(way: u32) -> Result<wgpu::Adapter> {
    use wgpu::Backends as B;
    let first = if cfg!(windows) { B::DX12 } else { B::PRIMARY };
    let tries: &[(B, bool)] = &match way { 0 => [(first, false), (B::PRIMARY, false), (B::all(), true), (B::all(), false)], 1 => [(B::VULKAN, false), (B::GL, false), (B::all(), true), (B::all(), false)], _ => [(first, true), (B::all(), true), (B::PRIMARY, false), (B::all(), false)] };
    let mut last = String::new();
    for (b, soft) in tries {
        let inst = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: *b, ..Default::default() });
        match pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: *soft, compatible_surface: None })) {
            Ok(a) if a.get_downlevel_capabilities().is_webgpu_compliant() || *b == B::all() => return Ok(a),
            Ok(a) => last = format!("{} is too old", a.get_info().name),
            Err(e) => last = e.to_string(),
        }
    }
    Err(rerr(format!("No supported graphics device: {last}")))
}
fn rerr(e: impl std::fmt::Display) -> KeoError { KeoError::Render(e.to_string()) }

impl Gpu {
    fn new(way: u32) -> Result<Self> {
        let ad = adapter(way)?;
        let lim = ad.limits();
        let (device, queue) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { label: None, required_limits: wgpu::Limits { max_texture_dimension_2d: lim.max_texture_dimension_2d.min(16384), max_buffer_size: lim.max_buffer_size.min(1 << 30), ..if ad.get_downlevel_capabilities().is_webgpu_compliant() { wgpu::Limits::default() } else { wgpu::Limits::downlevel_defaults() } }, memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })).map_err(rerr)?;
        let i = ad.get_info();
        {
            use keo_core::machine::{set_graphics, Graphics as K};
            set_graphics(match i.device_type { wgpu::DeviceType::Cpu => K::Software, wgpu::DeviceType::DiscreteGpu => K::Dedicated, _ => K::Integrated });
        }
        let (lost, fault) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
        // Without these, a driver problem would close the app.
        { let l = lost.clone(); device.set_device_lost_callback(move |_, _| l.store(true, Relaxed)); }
        { let f: Arc<Mutex<Option<String>>> = fault.clone(); device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| { f.lock().get_or_insert(match e { wgpu::Error::OutOfMemory { .. } => "Not enough graphics memory. Close other apps or choose a smaller size.".into(), e => e.to_string().chars().take(300).collect() }); })); }
        let t = |b, d| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: d, multisampled: false }, count: None };
        use wgpu::TextureViewDimension::{D2, D3};
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[
            wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
            wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            t(2, D2), t(3, D2), t(4, D2), t(5, D3), t(6, D2)] });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&bgl], push_constant_ranges: &[] });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let mk = |dim| device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: dim, format: OUT, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default());
        let (blank, blank3) = (mk(wgpu::TextureDimension::D2), mk(wgpu::TextureDimension::D3));
        Ok(Self { name: format!("{} ({:?})", i.name, i.backend), bgl, layout, sampler, pipes: Default::default(), blank, blank3, pool: Default::default(), device, queue, lost, fault })
    }
    /// The driver restarted, so nothing made with this device works any more.
    pub fn gone(&self) -> bool { self.lost.load(Relaxed) }
    pub fn take_fault(&self) -> Option<String> { self.fault.lock().take() }
    /// Act as if the driver had restarted, to test recovery. `hard` also breaks the device, which only works while nothing else is drawing.
    #[doc(hidden)]
    pub fn lose(&self, hard: bool) { if hard { self.device.destroy(); } else { self.lost.store(true, Relaxed); } }
    /// Whether this shader is already compiled.
    pub fn has(&self, body: &str, entry: &str, fmt: wgpu::TextureFormat) -> bool { self.pipes.lock().contains_key(&(keo_core::hash64(body) ^ keo_core::hash64(entry), fmt)) }
    /// Compile `prelude + body`. Shader mistakes come back as readable errors, which matters for plugins.
    pub fn pipeline(&self, body: &str, entry: &str, fmt: wgpu::TextureFormat) -> Result<Arc<wgpu::RenderPipeline>> {
        let key = (keo_core::hash64(body) ^ keo_core::hash64(entry), fmt);
        if let Some(p) = self.pipes.lock().get(&key) { return Ok(p.clone()); }
        // Error scopes belong to the whole device, so two threads compiling at once would get each other's errors.
        static ONE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());
        let _one = ONE.lock();
        if let Some(p) = self.pipes.lock().get(&key) { return Ok(p.clone()); }
        let code = format!("{}\n{body}\n@fragment fn fs(v: V) -> @location(0) vec4f {{ return {entry}; }}", include_str!("prelude.wgsl"));
        self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let m = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(code.into()) });
        if let Some(e) = pollster::block_on(self.device.pop_error_scope()) { return Err(rerr(format!("Shader error: {e}"))); }
        self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: None, layout: Some(&self.layout), vertex: wgpu::VertexState { module: &m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }), multiview: None, cache: None });
        if let Some(e) = pollster::block_on(self.device.pop_error_scope()) { return Err(rerr(format!("Shader error: {e}"))); }
        let p = Arc::new(p);
        self.pipes.lock().insert(key, p.clone());
        Ok(p)
    }
    pub fn target(&self, w: u32, h: u32, fmt: wgpu::TextureFormat) -> Img {
        let t = { let mut p = self.pool.lock(); let t = p.map.get_mut(&(w, h, fmt)).and_then(|v| v.pop()); if t.is_some() { p.bytes = p.bytes.saturating_sub(weigh(w, h, fmt)); } t }.unwrap_or_else(|| {
            let t = self.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: fmt, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
            let v = t.create_view(&Default::default());
            (t, v)
        });
        Arc::new(Tex { inner: Some(t), w, h, fmt, pool: Some(self.pool.clone()) })
    }
    /// Upload pixels. The caller keeps the image alive until the frame is submitted.
    pub fn upload(&self, w: u32, h: u32, data: &[u8], fmt: wgpu::TextureFormat, pooled: bool) -> Img {
        let mut t = self.target(w, h, fmt);
        if !pooled { Arc::get_mut(&mut t).unwrap().pool = None; }
        let bpp = if fmt == wgpu::TextureFormat::R8Unorm { 1 } else { 4 };
        self.queue.write_texture(t.raw().as_image_copy(), &data[..(w * h * bpp) as usize], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: None }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
        t
    }
    pub fn upload3d(&self, n: u32, rgba: &[u8]) -> Img {
        let size = wgpu::Extent3d { width: n, height: n, depth_or_array_layers: n };
        let t = self.device.create_texture_with_data(&self.queue, &wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D3, format: OUT, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }, Default::default(), rgba);
        let v = t.create_view(&Default::default());
        Arc::new(Tex { inner: Some((t, v)), w: n, h: n, fmt: OUT, pool: None })
    }
    pub fn trim(&self) { *self.pool.lock() = Default::default(); }
}

#[derive(Default)]
pub struct Inputs<'a> { pub src: Option<&'a Img>, pub aux: Option<&'a Img>, pub matte: Option<&'a Img>, pub lut: Option<&'a Img>, pub curve: Option<&'a Img> }

/// Records the passes of one frame.
pub struct Recorder { pub g: &'static Gpu, enc: wgpu::CommandEncoder, /// Uploaded images must outlive the submit.
    pub keep: Vec<Img> }
impl Recorder {
    pub fn new(g: &'static Gpu) -> Self { Self { g, enc: g.device.create_command_encoder(&Default::default()), keep: vec![] } }
    pub fn pass(&mut self, body: &str, entry: &str, mut u: Uniforms, i: Inputs, w: u32, h: u32, fmt: wgpu::TextureFormat) -> Result<Img> {
        let g = self.g;
        let pipe = g.pipeline(body, entry, fmt)?;
        u.res = [w as f32, h as f32];
        let ub = g.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<Uniforms>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        g.queue.write_buffer(&ub, 0, bytemuck::bytes_of(&u));
        let v = |x: Option<&'_ Img>| x.map(|t| t.view().clone()).unwrap_or_else(|| g.blank.clone());
        let (a, b, c, d, e) = (v(i.src), v(i.aux), v(i.matte), i.lut.map(|t| t.view().clone()).unwrap_or_else(|| g.blank3.clone()), v(i.curve));
        let bv = wgpu::BindingResource::TextureView;
        let bg = g.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &g.bgl, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&g.sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: bv(&a) }, wgpu::BindGroupEntry { binding: 3, resource: bv(&b) }, wgpu::BindGroupEntry { binding: 4, resource: bv(&c) }, wgpu::BindGroupEntry { binding: 5, resource: bv(&d) }, wgpu::BindGroupEntry { binding: 6, resource: bv(&e) }] });
        let out = g.target(w, h, fmt);
        {
            let mut p = self.enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out.view(), depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })], ..Default::default() });
            p.set_pipeline(&pipe); p.set_bind_group(0, &bg, &[]); p.draw(0..3, 0..1);
        }
        Ok(out)
    }
    /// Submit everything and return tightly packed RGBA.
    pub fn read(mut self, t: &Img) -> Result<Vec<u8>> {
        let g = self.g;
        let row = (t.w * 4).div_ceil(256) * 256;
        let buf = g.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * t.h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        self.enc.copy_texture_to_buffer(t.raw().as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 });
        g.queue.submit([self.enc.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| { let _ = tx.send(r); });
        // A driver that has stopped answering counts as lost, so the preview recovers instead of freezing.
        if let Err(e) = g.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(40)) }) { g.lost.store(true, Relaxed); return Err(rerr(e)); }
        if let Some(e) = g.take_fault() { return Err(rerr(e)); }
        // Reading fails when the driver restarted during this frame. The library stops with a panic there, so it is caught and reported.
        let lost = || { g.lost.store(true, Relaxed); rerr("The graphics driver restarted") };
        if !matches!(rx.recv(), Ok(Ok(()))) || g.gone() { return Err(lost()); }
        let Ok(m) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| buf.slice(..).get_mapped_range())) else { return Err(lost()) };
        let n = (t.w * 4) as usize;
        let mut out = Vec::with_capacity(n * t.h as usize);
        for r in m.chunks(row as usize) { out.extend_from_slice(&r[..n]); }
        start::works();
        Ok(out)
    }
}
