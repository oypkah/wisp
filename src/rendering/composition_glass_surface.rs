//! Windows.UI.Composition visual tree providing real frosted-glass blur and
//! GPU-driven spring entrance animations with zero per-frame CPU work.

use windows::Foundation::Numerics::{Vector2, Vector3};
use windows::Foundation::{IReference, TimeSpan};
use windows::UI::Color;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionColorBrush, CompositionDrawingSurface, CompositionPathGeometry, CompositionStretch,
    Compositor, ContainerVisual, SpriteVisual,
};
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::System::WinRT::Composition::{
    ICompositionDrawingSurfaceInterop, ICompositorDesktopInterop,
};
use windows::core::{HSTRING, Interface, Result};

use crate::constants::layout_metrics::{
    FADE_IN_DURATION_MS, SPRING_ANIMATION_DAMPING_RATIO, SPRING_ANIMATION_PERIOD_100NS,
};
use crate::constants::theme_palette::{DARK_THEME, RgbaColor};
use crate::domain::bubble_shape::BubbleShape;
use crate::domain::geometry::DpiScale;
use crate::rendering::bubble_geometry::{build_bubble_geometry, create_composition_path};
use crate::rendering::graphics_device::{DrawingFactories, GraphicsDevice};

const ENTRANCE_INITIAL_SCALE: f32 = 0.92;
const HUNDRED_NANOSECONDS_PER_MILLISECOND: i64 = 10_000;

pub struct CompositionGlassSurface {
    _window_target: DesktopWindowTarget,
    _root_visual: ContainerVisual,
    pill_container: ContainerVisual,
    outline_geometry: CompositionPathGeometry,
    tint_brush: CompositionColorBrush,
    drawing_surface: CompositionDrawingSurface,
    compositor: Compositor,
}

impl CompositionGlassSurface {
    pub fn attach_to_window(graphics: &GraphicsDevice, window_handle: HWND) -> Result<Self> {
        let compositor = &graphics.compositor;
        let desktop_interop: ICompositorDesktopInterop = compositor.cast()?;
        let window_target =
            unsafe { desktop_interop.CreateDesktopWindowTarget(window_handle, true)? };

        let root_visual = compositor.CreateContainerVisual()?;
        root_visual.SetRelativeSizeAdjustment(Vector2 { x: 1.0, y: 1.0 })?;
        window_target.SetRoot(&root_visual)?;

        let pill_container = compositor.CreateContainerVisual()?;
        let outline_geometry = compositor.CreatePathGeometry()?;
        let geometric_clip = compositor.CreateGeometricClipWithGeometry(&outline_geometry)?;
        pill_container.SetClip(&geometric_clip)?;
        root_visual.Children()?.InsertAtTop(&pill_container)?;

        let full_relative_size = Vector2 { x: 1.0, y: 1.0 };

        let backdrop_visual: SpriteVisual = compositor.CreateSpriteVisual()?;
        backdrop_visual.SetRelativeSizeAdjustment(full_relative_size)?;
        if let Ok(host_backdrop_brush) = compositor.CreateHostBackdropBrush() {
            backdrop_visual.SetBrush(&host_backdrop_brush)?;
        }

        let tint_visual: SpriteVisual = compositor.CreateSpriteVisual()?;
        tint_visual.SetRelativeSizeAdjustment(full_relative_size)?;
        let tint_brush =
            compositor.CreateColorBrushWithColor(convert_to_winrt_color(DARK_THEME.glass_tint))?;
        tint_visual.SetBrush(&tint_brush)?;

        let drawing_surface = graphics.create_drawing_surface(1.0, 1.0)?;
        let surface_brush = compositor.CreateSurfaceBrushWithSurface(&drawing_surface)?;
        surface_brush.SetStretch(CompositionStretch::None)?;
        surface_brush.SetHorizontalAlignmentRatio(0.0)?;
        surface_brush.SetVerticalAlignmentRatio(0.0)?;

        let content_visual: SpriteVisual = compositor.CreateSpriteVisual()?;
        content_visual.SetRelativeSizeAdjustment(full_relative_size)?;
        content_visual.SetBrush(&surface_brush)?;

        let children = pill_container.Children()?;
        children.InsertAtTop(&backdrop_visual)?;
        children.InsertAtTop(&tint_visual)?;
        children.InsertAtTop(&content_visual)?;

        Ok(Self {
            _window_target: window_target,
            _root_visual: root_visual,
            pill_container,
            outline_geometry,
            tint_brush,
            drawing_surface,
            compositor: compositor.clone(),
        })
    }

    pub fn drawing_surface(&self) -> &CompositionDrawingSurface {
        &self.drawing_surface
    }

    pub fn set_tint(&self, color: RgbaColor) -> Result<()> {
        self.tint_brush.SetColor(convert_to_winrt_color(color))
    }

    /// Resizes the visuals and the drawing surface to the bubble and clips them
    /// to its outline, before Direct2D draws onto the surface.
    pub fn apply_shape(
        &self,
        factories: &DrawingFactories,
        shape: &BubbleShape,
        dpi_scale: DpiScale,
    ) -> Result<()> {
        let width_px = dpi_scale.logical_to_physical_length(shape.width_dip).max(1);
        let height_px = dpi_scale
            .logical_to_physical_length(shape.total_height_dip())
            .max(1);

        let surface_interop: ICompositionDrawingSurfaceInterop = self.drawing_surface.cast()?;
        unsafe {
            surface_interop.Resize(SIZE {
                cx: width_px,
                cy: height_px,
            })?;
        }

        let scale = dpi_scale.factor();
        let outline =
            build_bubble_geometry(&factories.direct2d, shape, 0.0, shape.body_top_dip(), scale)?;
        self.outline_geometry
            .SetPath(&create_composition_path(outline)?)?;

        self.pill_container.SetSize(Vector2 {
            x: width_px as f32,
            y: height_px as f32,
        })?;
        let (origin_x, origin_y) = shape.animation_origin_dip();
        self.pill_container.SetCenterPoint(Vector3 {
            x: origin_x * scale,
            y: origin_y * scale,
            z: 0.0,
        })
    }
    /// Triggers GPU-only spring scale and opacity entrance animations.
    pub fn play_entrance_animation(&self) -> Result<()> {
        self.pill_container.SetScale(Vector3 {
            x: ENTRANCE_INITIAL_SCALE,
            y: ENTRANCE_INITIAL_SCALE,
            z: 1.0,
        })?;
        self.pill_container.SetOpacity(0.0)?;

        let spring_scale = self.compositor.CreateSpringVector3Animation()?;
        spring_scale.SetFinalValue(&IReference::from(Vector3 {
            x: 1.0,
            y: 1.0,
            z: 1.0,
        }))?;
        spring_scale.SetDampingRatio(SPRING_ANIMATION_DAMPING_RATIO)?;
        spring_scale.SetPeriod(TimeSpan {
            duration: SPRING_ANIMATION_PERIOD_100NS,
        })?;

        let opacity_fade = self.compositor.CreateScalarKeyFrameAnimation()?;
        opacity_fade.InsertKeyFrame(1.0, 1.0)?;
        opacity_fade.SetDuration(TimeSpan {
            duration: FADE_IN_DURATION_MS * HUNDRED_NANOSECONDS_PER_MILLISECOND,
        })?;

        self.pill_container
            .StartAnimation(&HSTRING::from("Scale"), &spring_scale)?;
        self.pill_container
            .StartAnimation(&HSTRING::from("Opacity"), &opacity_fade)?;

        Ok(())
    }
}

const fn convert_to_winrt_color(color: RgbaColor) -> Color {
    Color {
        A: color.alpha,
        R: color.red,
        G: color.green,
        B: color.blue,
    }
}
