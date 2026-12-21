//! Turns a [`BubbleShape`] into vector outlines for Direct2D and the compositor.

use windows::Graphics::{IGeometrySource2D, IGeometrySource2D_Impl};
use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_SIZE_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_QUADRATIC_BEZIER_SEGMENT,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, ID2D1Factory, ID2D1Factory1, ID2D1Geometry,
    ID2D1GeometrySink,
};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGeometrySource2DInterop, IGeometrySource2DInterop_Impl,
};
use windows::UI::Composition::CompositionPath;
use windows::core::{Interface, Ref, Result, implement};
use windows::Foundation::Numerics::Vector2;

use crate::constants::layout_metrics::{PILL_ARROW_HALF_WIDTH_DIP, PILL_ARROW_HEIGHT_DIP};
use crate::domain::bubble_shape::{ArrowEdge, BubbleShape};

/// How much of the arrow's sides is straight before its tip is rounded off.
const ARROW_STRAIGHT_FRACTION: f32 = 0.78;

/// `inset_dip` shrinks the outline so a border stroke stays inside the bubble.
/// `origin_y_dip` is where the body starts; the result is multiplied by `scale`.
pub fn build_bubble_geometry(
    factory: &ID2D1Factory1,
    shape: &BubbleShape,
    inset_dip: f32,
    origin_y_dip: f32,
    scale: f32,
) -> Result<ID2D1Geometry> {
    let point = |x: f32, y: f32| Vector2 {
        x: x * scale,
        y: (y + origin_y_dip) * scale,
    };
    let (left, top) = (inset_dip, inset_dip);
    let right = shape.width_dip - inset_dip;
    let bottom = shape.body_height_dip - inset_dip;
    let radius = shape.corner_radius_dip - inset_dip;

    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink: ID2D1GeometrySink = path.Open()?;
        let add_corner = |x: f32, y: f32| {
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: point(x, y),
                size: D2D_SIZE_F {
                    width: radius * scale,
                    height: radius * scale,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
        };
        // `direction` is the travel direction along the edge, `outward` points
        // away from the body: the outline runs clockwise from the top left.
        let add_arrow = |tip_x: f32, edge_y: f32, direction: f32, outward: f32| {
            let height = PILL_ARROW_HEIGHT_DIP - inset_dip * 0.5;
            let base_offset = PILL_ARROW_HALF_WIDTH_DIP * direction;
            let shoulder_offset = base_offset * (1.0 - ARROW_STRAIGHT_FRACTION);
            let shoulder_y = edge_y + outward * height * ARROW_STRAIGHT_FRACTION;
            sink.AddLine(point(tip_x - base_offset, edge_y));
            sink.AddLine(point(tip_x - shoulder_offset, shoulder_y));
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: point(tip_x, edge_y + outward * height),
                point2: point(tip_x + shoulder_offset, shoulder_y),
            });
            sink.AddLine(point(tip_x + base_offset, edge_y));
        };

        sink.BeginFigure(point(left + radius, top), D2D1_FIGURE_BEGIN_FILLED);
        if let Some(arrow) = shape.arrow
            && arrow.edge == ArrowEdge::Top
        {
            add_arrow(arrow.tip_x_dip, top, 1.0, -1.0);
        }
        sink.AddLine(point(right - radius, top));
        add_corner(right, top + radius);
        sink.AddLine(point(right, bottom - radius));
        add_corner(right - radius, bottom);
        if let Some(arrow) = shape.arrow
            && arrow.edge == ArrowEdge::Bottom
        {
            add_arrow(arrow.tip_x_dip, bottom, -1.0, 1.0);
        }
        sink.AddLine(point(left + radius, bottom));
        add_corner(left, bottom - radius);
        sink.AddLine(point(left, top + radius));
        add_corner(left + radius, top);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        path.cast()
    }
}

pub fn create_composition_path(geometry: ID2D1Geometry) -> Result<CompositionPath> {
    let source: IGeometrySource2D = CompositionGeometrySource { geometry }.into();
    CompositionPath::Create(&source)
}

/// Lets the compositor read a Direct2D geometry.
#[implement(IGeometrySource2D, IGeometrySource2DInterop)]
struct CompositionGeometrySource {
    geometry: ID2D1Geometry,
}

impl IGeometrySource2D_Impl for CompositionGeometrySource_Impl {}

impl IGeometrySource2DInterop_Impl for CompositionGeometrySource_Impl {
    fn GetGeometry(&self) -> Result<ID2D1Geometry> {
        Ok(self.geometry.clone())
    }

    fn TryGetGeometryUsingFactory(&self, _factory: Ref<ID2D1Factory>) -> Result<ID2D1Geometry> {
        Err(E_NOTIMPL.into())
    }
}