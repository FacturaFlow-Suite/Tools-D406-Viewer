use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub const APP_ICON_64_PATH: &str = "appicons/png/64x64.png";
pub const APP_ICON_128_PATH: &str = "appicons/png/128x128.png";

const ICON_64_PNG: &[u8] = include_bytes!("../../assets/appicons/png/64x64.png");
const ICON_128_PNG: &[u8] = include_bytes!("../../assets/appicons/png/128x128.png");
const ICON_VIEWER_SVG: &[u8] = include_bytes!("../../assets/appicons/svg/d406-viewer.svg");
const ICON_MENIU_SVG: &[u8] = include_bytes!("../../assets/appicons/svg/d406-meniu.svg");

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let bytes = match path {
            "appicons/png/64x64.png" => Some(ICON_64_PNG),
            "appicons/png/128x128.png" => Some(ICON_128_PNG),
            "appicons/svg/d406-viewer.svg" => Some(ICON_VIEWER_SVG),
            "appicons/svg/d406-meniu.svg" => Some(ICON_MENIU_SVG),
            _ => None,
        };
        Ok(bytes.map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![
            "appicons/png/64x64.png".into(),
            "appicons/png/128x128.png".into(),
            "appicons/svg/d406-viewer.svg".into(),
            "appicons/svg/d406-meniu.svg".into(),
        ])
    }
}
