//! Lifecycle owner for Direct3D11, Direct2D, DirectWrite, and WinRT Compositor.

use std::cell::Cell;
use std::rc::Rc;

use windows::Graphics::DirectX::{DirectXAlphaMode, DirectXPixelFormat};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::{CompositionDrawingSurface, CompositionGraphicsDevice, Compositor};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct2D::{
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1CreateFactory, ID2D1Device, ID2D1Factory1,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::WinRT::Composition::ICompositorInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
};
use windows::core::{Interface, PCWSTR, Result, w};

/// Device-independent factories, cheap to clone and shared by every window.
#[derive(Clone)]
pub struct DrawingFactories {
    pub direct2d: ID2D1Factory1,
    pub directwrite: IDWriteFactory,
    text_locale: Rc<Cell<PCWSTR>>,
}

impl DrawingFactories {
    pub fn create() -> Result<Self> {
        unsafe {
            Ok(Self {
                direct2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                directwrite: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                text_locale: Rc::new(Cell::new(w!(""))),
            })
        }
    }

    pub fn text_locale(&self) -> PCWSTR {
        self.text_locale.get()
    }

    /// Applies to every window, because all clones share the locale.
    pub fn set_text_locale(&self, locale_name: PCWSTR) {
        self.text_locale.set(locale_name);
    }
}

pub struct GraphicsDevice {
    _dispatcher_queue_controller: DispatcherQueueController,
    _d3d11_device: ID3D11Device,
    _d2d_device: ID2D1Device,
    pub factories: DrawingFactories,
    pub compositor: Compositor,
    pub composition_graphics: CompositionGraphicsDevice,
}

impl GraphicsDevice {
    pub fn initialize() -> Result<Self> {
        unsafe {
            let queue_options = DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            };
            let dispatcher_queue_controller = CreateDispatcherQueueController(queue_options)?;

            // The software renderer is fast enough for a few icons. The driver of a
            // graphics card would need several times the memory and dozens of threads.
            let d3d11_device = Self::create_d3d11_device(D3D_DRIVER_TYPE_WARP)
                .or_else(|_| Self::create_d3d11_device(D3D_DRIVER_TYPE_HARDWARE))?;
            let dxgi_device: IDXGIDevice = d3d11_device.cast()?;

            let factories = DrawingFactories::create()?;
            let d2d_device = factories.direct2d.CreateDevice(&dxgi_device)?;

            let compositor = Compositor::new()?;
            let compositor_interop: ICompositorInterop = compositor.cast()?;
            let composition_graphics =
                compositor_interop.CreateGraphicsDevice(&d2d_device)?;

            Ok(Self {
                _dispatcher_queue_controller: dispatcher_queue_controller,
                _d3d11_device: d3d11_device,
                _d2d_device: d2d_device,
                factories,
                compositor,
                composition_graphics,
            })
        }
    }

    pub fn create_drawing_surface(
        &self,
        initial_width_px: f32,
        initial_height_px: f32,
    ) -> Result<CompositionDrawingSurface> {
        let initial_size = windows::Foundation::Size {
            Width: initial_width_px.max(1.0),
            Height: initial_height_px.max(1.0),
        };
        self.composition_graphics.CreateDrawingSurface(
            initial_size,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            DirectXAlphaMode::Premultiplied,
        )
    }

    unsafe fn create_d3d11_device(driver_type: D3D_DRIVER_TYPE) -> Result<ID3D11Device> {
        let feature_levels = [
            D3D_FEATURE_LEVEL_11_1,
            D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_10_0,
        ];
        let mut device: Option<ID3D11Device> = None;
        unsafe {
            D3D11CreateDevice(
                None,
                driver_type,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
        }
        device.ok_or_else(windows::core::Error::from_thread)
    }
}
