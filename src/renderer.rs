use std::num::NonZeroIsize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use anyrender_vello_hybrid::{ImageCache, ImageManager, VelloHybridScenePainter};
use blitz_html::HtmlDocument;
use vello_gpu::{
    ClearSettings, RenderSettings, RenderSize, RenderTargetConfig, Renderer, Scene, TargetInit,
    TextureBindings,
};
use wgpu::rwh::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use wgpu::{
    Backends, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, CompositeAlphaMode,
    DeviceDescriptor, Extent3d, Instance, InstanceDescriptor, MapMode, Origin3d, PollType,
    PresentMode, RequestAdapterOptions, Surface, SurfaceTargetUnsafe, TexelCopyBufferInfo,
    TexelCopyBufferLayout, TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor,
    TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
};
use wgpu_context::{
    DeviceHandle, SurfaceRenderer, SurfaceRendererConfiguration, TextureConfiguration,
};

use crate::handles::{Owner, SlotTable};
use crate::{
    CoreError, Diagnostic, DiagnosticCode, DiagnosticContext, DiagnosticSeverity, PowerPreference,
    RenderTargetHandle, SurfaceHandle,
};

const TARGET_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;
const BYTES_PER_PIXEL: u32 = 4;
const COPY_BYTES_PER_ROW_ALIGNMENT: u32 = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RenderResult {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rgba8Readback {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub(crate) struct RendererState {
    targets: SlotTable<OffscreenTarget>,
    surfaces: SlotTable<PresentationSurface>,
    gpu: Option<GpuState>,
    power_preference: PowerPreference,
    diagnostics: Vec<Diagnostic>,
}

struct PresentationSurface {
    /// The caller keeps this window alive until the surface is destroyed.
    window: NonZeroIsize,
    renderer: SurfaceRenderer<'static>,
    width: u32,
    height: u32,
}

struct OffscreenTarget {
    texture: Texture,
    width: u32,
    height: u32,
    rendered: bool,
}

struct GpuState {
    renderer: Renderer,
    resources: vello_gpu::Resources,
    image_cache: ImageCache,
    device_handle: DeviceHandle,
    device_lost: Arc<AtomicBool>,
    uncaptured_errors: Arc<Mutex<Vec<String>>>,
    scene: Scene,
    depth: Option<(u16, u16, TextureView)>,
}

impl RendererState {
    pub(crate) fn new(power_preference: PowerPreference) -> Self {
        Self {
            targets: SlotTable::default(),
            surfaces: SlotTable::default(),
            gpu: None,
            power_preference,
            diagnostics: Vec::new(),
        }
    }

    /// Takes the diagnostics recorded while recovering from device loss.
    pub(crate) fn take_diagnostics(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }

    pub(crate) fn create_target(
        &mut self,
        owner: Owner,
        width: u32,
        height: u32,
    ) -> Result<(RenderTargetHandle, Option<Diagnostic>), CoreError> {
        validate_requested_dimensions(width, height)?;
        let initialization = self.ensure_gpu(None)?;
        self.validate_device_dimensions(width, height)?;
        let texture = create_texture(&self.gpu()?.device_handle.device, width, height);
        self.check_gpu_state("render target creation")?;
        let target = OffscreenTarget {
            texture,
            width,
            height,
            rendered: false,
        };
        let (slot, generation) = self.targets.insert(target, "render target")?;
        Ok((
            RenderTargetHandle::new(owner, slot, generation),
            initialization,
        ))
    }

    pub(crate) fn resize_target(
        &mut self,
        owner: Owner,
        handle: RenderTargetHandle,
        width: u32,
        height: u32,
    ) -> Result<(), CoreError> {
        validate_requested_dimensions(width, height)?;
        let (slot, generation) = handle.decode(owner)?;
        self.targets.get(slot, generation)?;
        self.ensure_gpu(None)?;
        self.validate_device_dimensions(width, height)?;
        let texture = create_texture(&self.gpu()?.device_handle.device, width, height);
        let target = self.targets.get_mut(slot, generation)?;
        target.texture = texture;
        target.width = width;
        target.height = height;
        target.rendered = false;
        Ok(())
    }

    pub(crate) fn destroy_target(
        &mut self,
        owner: Owner,
        handle: RenderTargetHandle,
    ) -> Result<(), CoreError> {
        let (slot, generation) = handle.decode(owner)?;
        self.targets.remove(slot, generation)?;
        Ok(())
    }

    /// # Safety
    ///
    /// `window` must be a valid `HWND` that stays valid until the surface is destroyed.
    #[allow(unsafe_code)]
    pub(crate) unsafe fn create_win32_surface(
        &mut self,
        owner: Owner,
        window: NonZeroIsize,
        width: u32,
        height: u32,
    ) -> Result<(SurfaceHandle, Option<Diagnostic>), CoreError> {
        validate_requested_dimensions(width, height)?;
        let instance = match &self.gpu {
            Some(gpu) => gpu.device_handle.instance.clone(),
            None => dx12_instance(),
        };
        // SAFETY: forwarded from this function's contract.
        let surface = unsafe { create_surface(&instance, window)? };
        let initialization = self.ensure_gpu(Some((&instance, &surface)))?;
        self.validate_device_dimensions(width, height)?;
        let renderer = configure_surface(self.gpu()?, surface, width, height)?;
        self.check_gpu_state("surface creation")?;
        let surface = PresentationSurface {
            window,
            renderer,
            width,
            height,
        };
        let (slot, generation) = self.surfaces.insert(surface, "presentation surface")?;
        Ok((SurfaceHandle::new(owner, slot, generation), initialization))
    }

    pub(crate) fn resize_surface(
        &mut self,
        owner: Owner,
        handle: SurfaceHandle,
        width: u32,
        height: u32,
    ) -> Result<(), CoreError> {
        validate_requested_dimensions(width, height)?;
        self.validate_device_dimensions(width, height)?;
        let (slot, generation) = handle.decode(owner)?;
        let surface = self.surfaces.get_mut(slot, generation)?;
        surface.renderer.resize(width, height);
        surface.width = width;
        surface.height = height;
        Ok(())
    }

    pub(crate) fn destroy_surface(
        &mut self,
        owner: Owner,
        handle: SurfaceHandle,
    ) -> Result<(), CoreError> {
        let (slot, generation) = handle.decode(owner)?;
        self.surfaces.remove(slot, generation)?;
        Ok(())
    }

    /// Renders and presents one frame, or returns `None` when the window has no frame to show.
    pub(crate) fn render_surface(
        &mut self,
        owner: Owner,
        handle: SurfaceHandle,
        document: &mut HtmlDocument,
    ) -> Result<Option<RenderResult>, CoreError> {
        let (slot, generation) = handle.decode(owner)?;
        self.surfaces.get(slot, generation)?;
        self.recover_lost_device()?;
        let surface = self.surfaces.get_mut(slot, generation)?;
        let (width, height) = (surface.width, surface.height);
        // A minimized, occluded or outdated window has no texture; the next paint retries.
        let Ok(view) = surface.renderer.target_texture_view() else {
            return Ok(None);
        };
        self.render_to_view(document, width, height, &view)?;
        let presented = self
            .surfaces
            .get_mut(slot, generation)?
            .renderer
            .maybe_blit_and_present()
            .is_ok();
        self.check_gpu_state("surface presentation")?;
        Ok(presented.then_some(RenderResult { width, height }))
    }

    pub(crate) fn render(
        &mut self,
        owner: Owner,
        handle: RenderTargetHandle,
        document: &mut HtmlDocument,
    ) -> Result<RenderResult, CoreError> {
        let (slot, generation) = handle.decode(owner)?;
        self.targets.get(slot, generation)?;
        self.recover_lost_device()?;
        let target = self.targets.get(slot, generation)?;
        let (width, height) = (target.width, target.height);
        let view = target
            .texture
            .create_view(&TextureViewDescriptor::default());
        self.render_to_view(document, width, height, &view)?;
        self.targets.get_mut(slot, generation)?.rendered = true;
        Ok(RenderResult { width, height })
    }

    fn render_to_view(
        &mut self,
        document: &mut HtmlDocument,
        width: u32,
        height: u32,
        view: &TextureView,
    ) -> Result<(), CoreError> {
        let render_size = RenderSize {
            width: dimension_u16(width)?,
            height: dimension_u16(height)?,
        };
        let gpu = self.gpu_mut()?;
        let depth = match &gpu.depth {
            Some((depth_width, depth_height, depth))
                if (*depth_width, *depth_height) == (render_size.width, render_size.height) =>
            {
                depth.clone()
            }
            _ => {
                let depth =
                    Renderer::create_depth_texture_view(&gpu.device_handle.device, &render_size);
                gpu.depth = Some((render_size.width, render_size.height, depth.clone()));
                depth
            }
        };
        gpu.scene
            .reset_and_resize(render_size.width, render_size.height);
        let mut encoder =
            gpu.device_handle
                .device
                .create_command_encoder(&CommandEncoderDescriptor {
                    label: Some("document render"),
                });
        let image_manager = ImageManager::new(
            &mut gpu.renderer,
            &mut gpu.resources,
            &gpu.device_handle.device,
            &gpu.device_handle.queue,
            &mut encoder,
            &mut gpu.image_cache,
        );
        let mut resource_views = Default::default();
        let mut painter = VelloHybridScenePainter::new(
            &mut gpu.scene,
            image_manager,
            &mut resource_views,
            &gpu.device_handle,
        );
        let scale = document.viewport().scale_f64();
        blitz_paint::paint_scene(&mut painter, document, scale, width, height, 0, 0);
        drop(painter);
        gpu.renderer
            .render(
                &gpu.scene,
                &mut gpu.resources,
                &gpu.device_handle.device,
                &gpu.device_handle.queue,
                &mut encoder,
                &render_size,
                view,
                Some(&depth),
                &TextureBindings::new(),
                TargetInit::Clear(ClearSettings::default()),
            )
            .map_err(|error| CoreError::GpuExecution {
                stage: "render",
                reason: error.to_string(),
            })?;
        ImageManager::new(
            &mut gpu.renderer,
            &mut gpu.resources,
            &gpu.device_handle.device,
            &gpu.device_handle.queue,
            &mut encoder,
            &mut gpu.image_cache,
        )
        .finish_frame();
        gpu.device_handle.queue.submit([encoder.finish()]);
        let _ = gpu.device_handle.device.poll(PollType::Poll);
        self.check_gpu_state("render submission")
    }

    pub(crate) fn readback(
        &mut self,
        owner: Owner,
        handle: RenderTargetHandle,
    ) -> Result<Rgba8Readback, CoreError> {
        let (slot, generation) = handle.decode(owner)?;
        let target = self.targets.get(slot, generation)?;
        if !target.rendered {
            return Err(CoreError::GpuReadback {
                reason: "render target has no submitted frame".to_owned(),
            });
        }
        let width = target.width;
        let height = target.height;
        self.check_gpu_state("readback")?;
        let row_bytes = width
            .checked_mul(BYTES_PER_PIXEL)
            .ok_or_else(|| readback_size_error(width, height))?;
        let padded_row_bytes = row_bytes
            .checked_add(COPY_BYTES_PER_ROW_ALIGNMENT - 1)
            .map(|value| value / COPY_BYTES_PER_ROW_ALIGNMENT * COPY_BYTES_PER_ROW_ALIGNMENT)
            .ok_or_else(|| readback_size_error(width, height))?;
        let buffer_size = u64::from(padded_row_bytes)
            .checked_mul(u64::from(height))
            .ok_or_else(|| readback_size_error(width, height))?;
        let expected_size = usize::try_from(
            u64::from(row_bytes)
                .checked_mul(u64::from(height))
                .ok_or_else(|| readback_size_error(width, height))?,
        )
        .map_err(|_| readback_size_error(width, height))?;

        let gpu = self.gpu()?;
        let max_buffer_size = gpu.device_handle.device.limits().max_buffer_size;
        if buffer_size > max_buffer_size {
            return Err(CoreError::ResourceLimit {
                resource: format!("RGBA8 readback {width}x{height}"),
                limit: format!("GPU max_buffer_size={max_buffer_size}"),
            });
        }
        let buffer = gpu.device_handle.device.create_buffer(&BufferDescriptor {
            label: Some("RGBA8 readback"),
            size: buffer_size,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder =
            gpu.device_handle
                .device
                .create_command_encoder(&CommandEncoderDescriptor {
                    label: Some("RGBA8 readback copy"),
                });
        encoder.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row_bytes),
                    rows_per_image: None,
                },
            },
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        gpu.device_handle.queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(MapMode::Read, move |result| {
            // The receiver outlives the wait below, so a failed send cannot happen.
            let _ = sender.send(result);
        });
        gpu.device_handle
            .device
            .poll(PollType::wait_indefinitely())
            .map_err(|error| CoreError::GpuReadback {
                reason: error.to_string(),
            })?;
        receiver
            .recv()
            .map_err(|error| CoreError::GpuReadback {
                reason: format!("mapping callback failed: {error}"),
            })?
            .map_err(|error| CoreError::GpuReadback {
                reason: error.to_string(),
            })?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|error| CoreError::GpuReadback {
                reason: error.to_string(),
            })?;
        let mut pixels = Vec::with_capacity(expected_size);
        for row in mapped.chunks_exact(padded_row_bytes as usize) {
            pixels.extend_from_slice(&row[..row_bytes as usize]);
        }
        drop(mapped);
        buffer.unmap();
        self.check_gpu_state("readback")?;
        Ok(Rgba8Readback {
            width,
            height,
            pixels,
        })
    }

    /// Creates GPU state on first use; with a surface, the adapter must be able to present to it.
    fn ensure_gpu(
        &mut self,
        compatible_surface: Option<(&Instance, &Surface<'_>)>,
    ) -> Result<Option<Diagnostic>, CoreError> {
        self.recover_lost_device()?;
        if let Some(gpu) = &self.gpu {
            if let Some((_, surface)) = compatible_surface
                && !gpu.device_handle.adapter.is_surface_supported(surface)
            {
                return Err(CoreError::UnsupportedOperation {
                    operation: "surface creation",
                    reason: "the active GPU adapter cannot present to this window".to_owned(),
                });
            }
            return Ok(None);
        }
        let instance = compatible_surface
            .map(|(instance, _)| instance.clone())
            .unwrap_or_else(dx12_instance);
        let (gpu, diagnostic) = create_gpu(
            instance,
            self.power_preference,
            compatible_surface.map(|(_, surface)| surface),
        )?;
        self.gpu = Some(gpu);
        Ok(Some(diagnostic))
    }

    /// Recreates the device, offscreen targets and window surfaces after the device was lost.
    ///
    /// Offscreen targets lose their pixels; documents and handles stay valid.
    #[allow(unsafe_code)]
    fn recover_lost_device(&mut self) -> Result<(), CoreError> {
        let lost = self
            .gpu
            .as_ref()
            .is_some_and(|gpu| gpu.device_lost.load(Ordering::Acquire));
        if !lost {
            return Ok(());
        }
        self.gpu = None;
        let instance = dx12_instance();
        let first_window = self
            .surfaces
            .iter_mut()
            .next()
            .map(|(_, surface)| surface.window);
        let probe = match first_window {
            // SAFETY: the window belongs to a live surface, so its creator keeps it valid.
            Some(window) => Some(unsafe { create_surface(&instance, window)? }),
            None => None,
        };
        let (gpu, initialized) =
            create_gpu(instance.clone(), self.power_preference, probe.as_ref())?;
        drop(probe);
        for (_, target) in self.targets.iter_mut() {
            target.texture = create_texture(&gpu.device_handle.device, target.width, target.height);
            target.rendered = false;
        }
        for (_, surface) in self.surfaces.iter_mut() {
            // SAFETY: as above, the surface keeps its window valid.
            let raw = unsafe { create_surface(&instance, surface.window)? };
            surface.renderer = configure_surface(&gpu, raw, surface.width, surface.height)?;
        }
        self.gpu = Some(gpu);
        self.diagnostics.push(Diagnostic {
            code: DiagnosticCode::DeviceLost,
            severity: DiagnosticSeverity::Warning,
            document: None,
            node: None,
            message: "The GPU device was lost and has been recreated".to_owned(),
            context: Vec::new(),
        });
        self.diagnostics.push(initialized);
        Ok(())
    }

    fn validate_device_dimensions(&self, width: u32, height: u32) -> Result<(), CoreError> {
        let limit = self
            .gpu()?
            .device_handle
            .device
            .limits()
            .max_texture_dimension_2d;
        if width > limit || height > limit {
            return Err(device_dimension_error(width, height, limit));
        }
        Ok(())
    }

    fn check_gpu_state(&self, stage: &'static str) -> Result<(), CoreError> {
        let gpu = self.gpu()?;
        if gpu.device_lost.load(Ordering::Acquire) {
            return Err(CoreError::DeviceLost);
        }
        let mut errors = gpu
            .uncaptured_errors
            .lock()
            .map_err(|_| CoreError::GpuExecution {
                stage,
                reason: "GPU error state was poisoned by an earlier panic".to_owned(),
            })?;
        if errors.is_empty() {
            return Ok(());
        }
        let reason = errors.join("; ");
        errors.clear();
        Err(CoreError::GpuExecution { stage, reason })
    }

    fn gpu(&self) -> Result<&GpuState, CoreError> {
        self.gpu.as_ref().ok_or(CoreError::DeviceCreation {
            reason: "renderer is not initialized".to_owned(),
        })
    }

    fn gpu_mut(&mut self) -> Result<&mut GpuState, CoreError> {
        self.gpu.as_mut().ok_or(CoreError::DeviceCreation {
            reason: "renderer is not initialized".to_owned(),
        })
    }
}

/// Lavret renders through Direct3D 12 only, so every machine uses the same backend.
fn dx12_instance() -> Instance {
    let mut descriptor = InstanceDescriptor::new_without_display_handle();
    descriptor.backends = Backends::DX12;
    Instance::new(descriptor)
}

/// # Safety
///
/// `window` must be a valid `HWND` that outlives the returned surface.
#[allow(unsafe_code)]
unsafe fn create_surface(
    instance: &Instance,
    window: NonZeroIsize,
) -> Result<Surface<'static>, CoreError> {
    // SAFETY: forwarded from this function's contract.
    unsafe {
        instance.create_surface_unsafe(SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())),
            raw_window_handle: RawWindowHandle::Win32(Win32WindowHandle::new(window)),
        })
    }
    .map_err(|error| CoreError::GpuExecution {
        stage: "surface creation",
        reason: error.to_string(),
    })
}

fn configure_surface(
    gpu: &GpuState,
    surface: Surface<'static>,
    width: u32,
    height: u32,
) -> Result<SurfaceRenderer<'static>, CoreError> {
    let capabilities = surface.get_capabilities(&gpu.device_handle.adapter);
    let format = [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm]
        .into_iter()
        .find(|format| capabilities.formats.contains(format))
        .ok_or_else(|| CoreError::UnsupportedOperation {
            operation: "surface creation",
            reason: "the window surface has no 8-bit unorm color format".to_owned(),
        })?;
    let alpha_mode = if capabilities
        .alpha_modes
        .contains(&CompositeAlphaMode::Opaque)
    {
        CompositeAlphaMode::Opaque
    } else {
        capabilities.alpha_modes.first().copied().ok_or_else(|| {
            CoreError::UnsupportedOperation {
                operation: "surface creation",
                reason: "the window surface has no supported alpha mode".to_owned(),
            }
        })?
    };
    SurfaceRenderer::new(
        surface,
        SurfaceRendererConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            formats: vec![format],
            width,
            height,
            present_mode: PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: Vec::new(),
        },
        Some(TextureConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            format: TARGET_FORMAT,
            alpha_conversion: None,
        }),
        gpu.device_handle.clone(),
    )
    .map_err(|error| CoreError::GpuExecution {
        stage: "surface creation",
        reason: error.to_string(),
    })
}

fn create_gpu(
    instance: Instance,
    power_preference: PowerPreference,
    compatible_surface: Option<&Surface<'_>>,
) -> Result<(GpuState, Diagnostic), CoreError> {
    let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
        power_preference: match power_preference {
            PowerPreference::LowPower => wgpu::PowerPreference::LowPower,
            PowerPreference::HighPerformance => wgpu::PowerPreference::HighPerformance,
        },
        force_fallback_adapter: false,
        compatible_surface,
        ..RequestAdapterOptions::default()
    }))
    .map_err(|_| CoreError::AdapterUnavailable)?;
    let adapter_info = adapter.get_info();
    let (device, queue) = pollster::block_on(adapter.request_device(&DeviceDescriptor {
        label: Some("rendering device"),
        ..DeviceDescriptor::default()
    }))
    .map_err(|error| CoreError::DeviceCreation {
        reason: error.to_string(),
    })?;
    let dimension_limit = device.limits().max_texture_dimension_2d;
    let max_buffer_size = device.limits().max_buffer_size;

    let device_lost = Arc::new(AtomicBool::new(false));
    let callback_device_lost = Arc::clone(&device_lost);
    device.set_device_lost_callback(move |_, _| {
        callback_device_lost.store(true, Ordering::Release);
    });
    let uncaptured_errors = Arc::new(Mutex::new(Vec::new()));
    let callback_errors = Arc::clone(&uncaptured_errors);
    device.on_uncaptured_error(Arc::new(move |error| {
        // A poisoned lock means an earlier panic already failed the call that owns the state.
        if let Ok(mut errors) = callback_errors.lock() {
            errors.push(error.to_string());
        }
    }));

    let render_settings = RenderSettings::default();
    let atlas_config = render_settings.memory_settings.image_atlas_config;
    // Vello clamps the atlas to the device limit the same way when the renderer is created.
    let atlas_limit = dimension_limit.min(u32::from(u16::MAX)) as u16;
    let atlas_size = (
        atlas_config.atlas_size.0.clamp(1, atlas_limit),
        atlas_config.atlas_size.1.clamp(1, atlas_limit),
    );
    let target_config = RenderTargetConfig {
        format: TARGET_FORMAT,
        width: 1,
        height: 1,
    };
    let (renderer, resources) = Renderer::new_with(&device, &target_config, render_settings);
    let mut image_cache = ImageCache::default();
    image_cache.set_max_image_size(atlas_size);
    let diagnostic = Diagnostic {
        code: DiagnosticCode::RendererInitialized,
        severity: DiagnosticSeverity::Information,
        document: None,
        node: None,
        message: "The GPU renderer was initialized".to_owned(),
        context: vec![
            context("adapter", adapter_info.name),
            context("backend", format!("{:?}", adapter_info.backend)),
            context("device_type", format!("{:?}", adapter_info.device_type)),
            context("driver", adapter_info.driver),
            context("max_texture_dimension_2d", dimension_limit.to_string()),
            context("max_buffer_size", max_buffer_size.to_string()),
            context(
                "image_atlas_size",
                format!("{}x{}", atlas_size.0, atlas_size.1),
            ),
            context(
                "image_atlas_max_count",
                atlas_config.max_atlases.to_string(),
            ),
        ],
    };
    let gpu = GpuState {
        renderer,
        resources,
        image_cache,
        device_handle: DeviceHandle {
            instance,
            adapter,
            device,
            queue,
        },
        device_lost,
        uncaptured_errors,
        scene: Scene::new_with(1, 1, RenderSettings::default().level),
        depth: None,
    };
    Ok((gpu, diagnostic))
}

fn context(key: &str, value: String) -> DiagnosticContext {
    DiagnosticContext {
        key: key.to_owned(),
        value,
    }
}

fn validate_requested_dimensions(width: u32, height: u32) -> Result<(), CoreError> {
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidArgument {
            name: "render target dimensions",
            reason: "width and height must be positive".to_owned(),
        });
    }
    dimension_u16(width)?;
    dimension_u16(height)?;
    Ok(())
}

fn dimension_u16(value: u32) -> Result<u16, CoreError> {
    u16::try_from(value).map_err(|_| CoreError::ResourceLimit {
        resource: format!("render target dimension {value}"),
        limit: "Vello GPU u16 render dimension".to_owned(),
    })
}

fn create_texture(device: &wgpu::Device, width: u32, height: u32) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some("offscreen render target"),
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn device_dimension_error(width: u32, height: u32, limit: u32) -> CoreError {
    CoreError::ResourceLimit {
        resource: format!("render target {width}x{height}"),
        limit: format!("GPU max_texture_dimension_2d={limit}"),
    }
}

fn readback_size_error(width: u32, height: u32) -> CoreError {
    CoreError::ResourceLimit {
        resource: format!("RGBA8 readback {width}x{height}"),
        limit: "addressable tightly packed pixel buffer".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::resources::ResourceStore;
    use crate::{DocumentSource, Viewport, upstream};

    #[test]
    fn rendering_recreates_a_lost_device_and_keeps_the_target_usable() {
        let owner = Owner::allocate().unwrap();
        let store = Arc::new(ResourceStore::new(owner));
        let mut document = upstream::create_document(
            &DocumentSource::new("<div style='width:8px;height:8px;background:red'></div>"),
            Viewport::new(16.0, 16.0, 1.0),
            store.provider(),
            Arc::default(),
        )
        .unwrap();
        document.resolve(0.0);
        let mut renderer = RendererState::new(PowerPreference::default());
        let (target, _) = renderer.create_target(owner, 16, 16).unwrap();
        renderer.render(owner, target, &mut document).unwrap();

        let device = renderer.gpu().unwrap().device_handle.device.clone();
        device.destroy();
        let _ = device.poll(PollType::wait_indefinitely());

        renderer.render(owner, target, &mut document).unwrap();
        let pixels = renderer.readback(owner, target).unwrap().pixels;
        // The div starts at the 8px body margin, so (10, 10) lies inside it.
        let index = (10 * 16 + 10) * 4;
        assert_eq!(&pixels[index..index + 4], &[255, 0, 0, 255]);
        assert!(
            renderer
                .take_diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == DiagnosticCode::DeviceLost)
        );
    }
}
