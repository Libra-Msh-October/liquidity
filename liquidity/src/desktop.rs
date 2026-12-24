//! Desktop integration helpers.
//!
//! Liquid Glass is a screen-space effect, so most of the portability work is
//! in choosing a surface configuration that every desktop backend can present
//! and in scaling points to pixels consistently. This module centralises those
//! choices so a host does not have to rediscover them per platform.
//!
//! ```no_run
//! use liquidity::desktop;
//!
//! let instance = desktop::create_instance();
//! let bundle = pollster::block_on(desktop::init_device(&instance, None, "liquidity"))
//!     .expect("device");
//! let config = desktop::surface_config(
//!     (1280, 800),
//!     wgpu::TextureFormat::Bgra8UnormSrgb,
//!     wgpu::PresentMode::AutoVsync,
//! );
//! assert_eq!(config.width, 1280);
//! let _ = bundle.device;
//! ```

use wgpu::{Backends, SurfaceCapabilities, SurfaceConfiguration, TextureFormat};

/// Backends to try, in the order that tends to work best per platform.
///
/// Desktop Linux and Windows fall back to OpenGL when Vulkan/DX12 is
/// unavailable; macOS prefers Metal but still allows Vulkan via MoltenVK.
pub fn preferred_backends() -> Backends {
    #[cfg(target_os = "macos")]
    {
        Backends::METAL | Backends::VULKAN
    }
    #[cfg(target_os = "windows")]
    {
        Backends::DX12 | Backends::VULKAN | Backends::GL
    }
    #[cfg(target_os = "linux")]
    {
        Backends::VULKAN | Backends::GL
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        Backends::all()
    }
}

/// Create a wgpu instance with the preferred desktop backends.
pub fn create_instance() -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = preferred_backends();
    wgpu::Instance::new(descriptor)
}

/// Pick a surface format, preferring sRGB-capable formats so the glass
/// composites in the same colour space as the content it refracts.
pub fn pick_surface_format(formats: &[TextureFormat]) -> TextureFormat {
    for f in formats {
        if matches!(
            f,
            TextureFormat::Bgra8UnormSrgb | TextureFormat::Rgba8UnormSrgb
        ) {
            return *f;
        }
    }
    formats
        .first()
        .copied()
        .unwrap_or(TextureFormat::Bgra8Unorm)
}

/// A surface configuration that works across desktop backends.
pub fn surface_config(
    size: (u32, u32),
    format: TextureFormat,
    present_mode: wgpu::PresentMode,
) -> SurfaceConfiguration {
    SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: size.0.max(1),
        height: size.1.max(1),
        desired_maximum_frame_latency: 2,
        present_mode,
        alpha_mode: wgpu::CompositeAlphaMode::Auto,
        view_formats: vec![format],
    }
}

/// Convert a window scale factor to a render scale, clamped to a sane range.
///
/// Glass is authored in points; the renderer expects pixels-per-point. Clamping
/// keeps a misreported scale factor from exploding the blur radius.
pub fn render_scale(scale_factor: f64) -> f32 {
    (scale_factor as f32).clamp(1.0, 3.0)
}

/// Resize a surface configuration in place, keeping the format and present
/// mode. Returns `true` when the size actually changed.
pub fn resize(config: &mut SurfaceConfiguration, width: u32, height: u32) -> bool {
    let width = width.max(1);
    let height = height.max(1);
    if config.width == width && config.height == height {
        return false;
    }
    config.width = width;
    config.height = height;
    true
}

/// A wgpu adapter, device and queue ready to render.
pub struct DeviceBundle {
    pub adapter: wgpu::Adapter,
    pub downlevel: wgpu::DownlevelCapabilities,
    pub info: wgpu::AdapterInfo,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Why device initialisation failed.
#[derive(Debug)]
pub enum InitError {
    /// No adapter matched the request.
    Adapter(wgpu::RequestAdapterError),
    /// The adapter could not create a device.
    Device(wgpu::RequestDeviceError),
}

impl std::fmt::Display for InitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InitError::Adapter(e) => write!(f, "no suitable wgpu adapter found: {e}"),
            InitError::Device(e) => write!(f, "wgpu device request failed: {e}"),
        }
    }
}

impl std::error::Error for InitError {}

/// Create an adapter, device and queue. Pass a surface to require compatibility.
///
/// This is the boilerplate every desktop host needs; centralising it keeps the
/// backend fallback and device descriptor in one place.
pub async fn init_device(
    instance: &wgpu::Instance,
    compatible_surface: Option<&wgpu::Surface<'_>>,
    label: &str,
) -> Result<DeviceBundle, InitError> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface,
            force_fallback_adapter: false,
            ..Default::default()
        })
        .await
        .map_err(InitError::Adapter)?;
    let downlevel = adapter.get_downlevel_capabilities();
    let info = adapter.get_info();
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some(label),
            ..Default::default()
        })
        .await
        .map_err(InitError::Device)?;
    Ok(DeviceBundle {
        adapter,
        downlevel,
        info,
        device,
        queue,
    })
}

/// Pick a format from the surface capabilities and build a configuration.
pub fn configure_surface(
    capabilities: &SurfaceCapabilities,
    size: (u32, u32),
    present_mode: wgpu::PresentMode,
) -> SurfaceConfiguration {
    let format = pick_surface_format(&capabilities.formats);
    surface_config(size, format, present_mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_prefers_srgb() {
        let formats = [
            TextureFormat::Bgra8Unorm,
            TextureFormat::Bgra8UnormSrgb,
        ];
        assert_eq!(pick_surface_format(&formats), TextureFormat::Bgra8UnormSrgb);
    }

    #[test]
    fn format_falls_back_to_first() {
        let formats = [TextureFormat::Rgba8Unorm];
        assert_eq!(pick_surface_format(&formats), TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn scale_is_clamped() {
        assert_eq!(render_scale(0.5), 1.0);
        assert_eq!(render_scale(2.0), 2.0);
        assert_eq!(render_scale(9.0), 3.0);
    }

    #[test]
    fn resize_reports_change() {
        let mut config = surface_config((800, 600), TextureFormat::Bgra8Unorm, wgpu::PresentMode::AutoVsync);
        assert!(!resize(&mut config, 800, 600));
        assert!(resize(&mut config, 1024, 768));
        assert_eq!((config.width, config.height), (1024, 768));
    }

    #[test]
    fn init_device_headless() {
        let instance = create_instance();
        let bundle = pollster::block_on(init_device(&instance, None, "liquidity-test"))
            .expect("headless device");
        let _ = bundle.device;
        let _ = bundle.queue;
    }
}
