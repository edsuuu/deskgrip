use super::translate;
use crate::error::Error;
use crate::platform::{Bitmap, Rect};

/// O que está na tela no retângulo, em pixels físicos.
pub fn area(area: Rect) -> Result<Bitmap, Error> {
    let region =
        xa11y::CaptureRegion::new(area.x, area.y, area.width, area.height).map_err(translate)?;
    let shot = xa11y::screenshot_region(region).map_err(translate)?;
    Ok(Bitmap {
        width: shot.width,
        height: shot.height,
        rgba: shot.pixels,
    })
}
