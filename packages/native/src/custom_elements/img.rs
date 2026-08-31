/// Image custom elements for raster images and tintable SVG icons.
///
/// This provides a native `<img>` for GPUIX React apps while keeping the same
/// custom-element prop pipeline (`setCustomProp`/`custom_props`).
use super::{CustomElement, CustomElementFactory, CustomRenderContext};

pub struct ImgFactory;

pub struct SvgFactory;

impl CustomElementFactory for SvgFactory {
    fn element_type(&self) -> &str {
        "svg"
    }

    fn create(&self, _id: u64) -> Box<dyn CustomElement> {
        Box::new(SvgElement::default())
    }
}

impl CustomElementFactory for ImgFactory {
    fn element_type(&self) -> &str {
        "img"
    }

    fn create(&self, _id: u64) -> Box<dyn CustomElement> {
        Box::new(ImgElement::default())
    }
}

#[derive(Debug, Clone)]
enum ImgObjectFit {
    Fill,
    Contain,
    Cover,
    ScaleDown,
    None,
}

impl Default for ImgObjectFit {
    fn default() -> Self {
        Self::Contain
    }
}

impl ImgObjectFit {
    fn from_str(value: &str) -> Self {
        match value {
            "fill" => Self::Fill,
            "cover" => Self::Cover,
            "scaleDown" => Self::ScaleDown,
            "none" => Self::None,
            _ => Self::Contain,
        }
    }

    fn as_gpui(&self) -> gpui::ObjectFit {
        match self {
            Self::Fill => gpui::ObjectFit::Fill,
            Self::Contain => gpui::ObjectFit::Contain,
            Self::Cover => gpui::ObjectFit::Cover,
            Self::ScaleDown => gpui::ObjectFit::ScaleDown,
            Self::None => gpui::ObjectFit::None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ImgElement {
    src: String,
    /// Set when `src` is a `data:` URL. Decoded once in `set_prop`, not per
    /// frame; GPUI caches the rasterized frames by the image's content hash.
    image: Option<std::sync::Arc<gpui::Image>>,
    object_fit: ImgObjectFit,
}

/// Parse a `data:` URL into an image GPUI can decode in-memory.
///
/// Returns `None` for non-data src values (treated as file paths) and for
/// data URLs with an unsupported mime type or invalid base64. In both cases
/// the caller falls through to the path-based source, so a bad data URL
/// surfaces as the ordinary "img: load failed" fallback.
fn image_from_data_url(src: &str) -> Option<gpui::Image> {
    let payload = src.strip_prefix("data:")?;
    let (meta, data) = payload.split_once(',')?;
    let mut params = meta.split(';');
    let format = gpui::ImageFormat::from_mime_type(params.next().unwrap_or(""))?;
    let bytes = if params.any(|param| param == "base64") {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(data.trim())
            .ok()?
    } else {
        percent_decode(data)
    };
    Some(gpui::Image::from_bytes(format, bytes))
}

impl CustomElement for ImgElement {
    fn render(
        &mut self,
        ctx: CustomRenderContext,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<crate::renderer::GpuixView>,
    ) -> gpui::AnyElement {
        use gpui::prelude::*;

        if self.src.trim().is_empty() {
            let fallback = super::custom_surface(
                gpui::div()
                    .id(gpui::SharedString::from(format!("__gpuix_img_{}", ctx.id)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(gpui::rgba(0x1f2230ff))
                    .border(gpui::px(1.0))
                    .border_color(gpui::rgba(0x5d6481ff))
                    .text_color(gpui::rgba(0xa4accdff)),
                &ctx,
            );
            // `chrome_text`, not a raw string: a raw child is invisible to
            // `getPaintedText()`, so this state could only be tested by
            // screenshot.
            return fallback
                .child(ctx.chrome_text("img: no src", None))
                .into_any_element();
        }

        let source: gpui::ImageSource = match &self.image {
            Some(image) => image.clone().into(),
            None => std::path::PathBuf::from(self.src.clone()).into(),
        };
        // The id is what makes gpui's `ImgState` persist. Without it `Img` has no
        // `GlobalElementId`, so the animated-GIF frame index and the delayed
        // loading state are rebuilt from scratch on every frame and an animation
        // never advances past frame zero.
        let mut el = gpui::img(source)
            .object_fit(self.object_fit.as_gpui())
            .with_fallback(|| {
                gpui::div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(gpui::rgba(0x1f2230ff))
                    .border(gpui::px(1.0))
                    .border_color(gpui::rgba(0x5d6481ff))
                    .text_color(gpui::rgba(0xa4accdff))
                    .child("img: load failed")
                    .into_any_element()
            })
            .id(gpui::SharedString::from(format!("__gpuix_img_{}", ctx.id)));

        if let Some(style) = ctx.style {
            el = crate::renderer::apply_interactive_styles(el, style);
        }

        let el = super::wire_standard_events(el, &ctx);
        crate::automation::track_own_bounds(el, ctx.id).into_any_element()
    }

    fn set_prop(&mut self, key: &str, value: serde_json::Value) {
        match key {
            "src" => {
                self.src = value.as_str().unwrap_or("").to_string();
                self.image = image_from_data_url(&self.src).map(std::sync::Arc::new);
            }
            "objectFit" => {
                self.object_fit = value
                    .as_str()
                    .map(ImgObjectFit::from_str)
                    .unwrap_or_default()
            }
            _ => {}
        }
    }

    fn supported_props(&self) -> &'static [&'static str] {
        &["src", "objectFit"]
    }

    fn supported_events(&self) -> &'static [&'static str] {
        &["click", "mouseEnter", "mouseLeave"]
    }

    fn destroy(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::image_from_data_url;

    // A 1x1 red PNG.
    const PNG_DATA_URL: &str = "data:image/png;base64,\
        iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/q842\
        iQAAAABJRU5ErkJggg==";

    #[test]
    fn decodes_a_base64_png_data_url() {
        let image = image_from_data_url(PNG_DATA_URL).expect("valid data URL");
        assert_eq!(image.format, gpui::ImageFormat::Png);
        assert_eq!(&image.bytes[..4], b"\x89PNG");
    }

    #[test]
    fn decodes_a_percent_encoded_svg_data_url() {
        let image = image_from_data_url("data:image/svg+xml,%3Csvg%3E%3C/svg%3E")
            .expect("valid data URL");
        assert_eq!(image.format, gpui::ImageFormat::Svg);
        assert_eq!(image.bytes, b"<svg></svg>");
    }

    #[test]
    fn rejects_paths_and_malformed_data_urls() {
        assert!(image_from_data_url("/tmp/picture.png").is_none());
        assert!(image_from_data_url("data:image/png;base64").is_none()); // no comma
        assert!(image_from_data_url("data:text/plain;base64,aGk=").is_none());
        assert!(image_from_data_url("data:image/png;base64,not!!base64").is_none());
    }
}

#[derive(Debug, Clone, Default)]
pub struct SvgElement {
    src: String,
    bytes: Option<std::sync::Arc<[u8]>>,
    source: String,
}

impl SvgElement {
    fn load_src(&mut self, src: String) {
        self.bytes = svg_bytes(&src).map(std::sync::Arc::from);
        self.src = src;
    }
}

fn svg_bytes(src: &str) -> Option<Vec<u8>> {
    if let Some(payload) = src.strip_prefix("data:") {
        let (meta, data) = payload.split_once(',')?;
        if !meta.starts_with("image/svg+xml") {
            return None;
        }
        return Some(percent_decode(data));
    }
    #[cfg(target_family = "wasm")]
    return None;
    #[cfg(not(target_family = "wasm"))]
    std::fs::read(src).ok()
}

fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            if let Ok(value) = u8::from_str_radix(
                std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or(""),
                16,
            ) {
                out.push(value);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    out
}

impl CustomElement for SvgElement {
    fn render(
        &mut self,
        ctx: CustomRenderContext,
        _window: &mut gpui::Window,
        _cx: &mut gpui::Context<crate::renderer::GpuixView>,
    ) -> gpui::AnyElement {
        use gpui::prelude::*;

        let bytes = if self.source.trim().is_empty() {
            self.bytes.as_deref()
        } else {
            Some(self.source.as_bytes())
        };
        let element_id = gpui::SharedString::from(format!("__gpuix_svg_{}", ctx.id));
        let Some(bytes) = bytes else {
            let empty = super::custom_surface(gpui::div().id(element_id), &ctx);
            return empty.into_any_element();
        };

        let tint = ctx
            .style
            .and_then(|style| style.color.as_deref())
            .and_then(crate::color::parse_color_rgba)
            .unwrap_or_else(|| gpui::rgb(0xe2e2e2).into());
        let mut icon = gpui::svg()
            .data(bytes)
            .flex_none()
            .text_color(tint)
            .id(element_id);
        if let Some(style) = ctx.style {
            icon = crate::renderer::apply_interactive_styles(icon, style);
        }
        let icon = super::wire_standard_events(icon, &ctx);
        crate::automation::track_own_bounds(icon, ctx.id).into_any_element()
    }

    fn set_prop(&mut self, key: &str, value: serde_json::Value) {
        match key {
            "src" => self.load_src(value.as_str().unwrap_or_default().to_string()),
            "source" => self.source = value.as_str().unwrap_or_default().to_string(),
            _ => {}
        }
    }

    fn supported_props(&self) -> &'static [&'static str] {
        &["src", "source"]
    }

    fn supported_events(&self) -> &'static [&'static str] {
        &["click", "mouseEnter", "mouseLeave"]
    }

    fn destroy(&mut self) {}
}
