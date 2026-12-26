//! The desktop picture, laid over everything while all windows are shown at once.
use crate::glass::{fade, ui_color};
use crate::{Bitmap, Gfx, Layer};
use smooth_shapes::color::rgb;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::Vector2;

pub struct Cover {
    root: ContainerVisual,
    shade: SpriteVisual,
    _picture: Layer,
}

impl Cover {
    /// `size` in pixels.
    pub fn new(gfx: &Rc<Gfx>, size: (f32, f32), picture: &Bitmap) -> Result<Cover> {
        let c = &gfx.compositor;
        let (root, shade, l) = (c.CreateContainerVisual()?, c.CreateSpriteVisual()?, gfx.layer()?);
        l.paint(size.0, size.1, 1.0, |p| {
            // A picture may have holes.
            p.fill(p.area(), 0.0, rgb(0x14161e));
            p.image(picture, p.area(), 0.0, 1.0);
        })?;
        shade.SetBrush(&c.CreateColorBrushWithColor(ui_color(rgb(0)))?)?;
        shade.SetSize(Vector2 { X: size.0, Y: size.1 })?;
        shade.SetOpacity(0.0)?;
        root.Children()?.InsertAtTop(&l.visual)?;
        root.Children()?.InsertAtTop(&shade)?;
        root.SetOpacity(0.0)?;
        Ok(Cover { root, shade, _picture: l })
    }
    pub fn visual(&self) -> &ContainerVisual {
        &self.root
    }
    /// Lie down over the windows in `time`, then get darker by `dim` in `calm`. If it was leaving, it turns round.
    pub fn show(&self, dim: f32, time: Duration, calm: Duration) -> Result<()> {
        fade(&self.root, None, 1.0, time, Duration::ZERO)?;
        fade(&self.shade, None, dim, calm, Duration::ZERO)
    }
    /// Get light again, and go in the last `time` before `landed`.
    pub fn hide(&self, landed: Duration, time: Duration) -> Result<()> {
        let time = time.min(landed);
        fade(&self.shade, None, 0.0, landed, Duration::ZERO)?;
        fade(&self.root, None, 0.0, time, landed - time)
    }
}
