use winit::icon::Icon;
use winit::platform::windows::{WinIcon, WindowAttributesWindows};
use winit::window::WindowAttributes;

pub(crate) fn load_icon(path: &str) -> Result<Icon, String> {
    WinIcon::from_path(path, None)
        .map(Icon::from)
        .map_err(|error| format!("icon '{path}' failed to load: {error}"))
}

pub(crate) fn window_attributes(
    attributes: WindowAttributes,
    custom_chrome: bool,
    icon: Option<Icon>,
) -> WindowAttributes {
    attributes.with_platform_attributes(Box::new(
        WindowAttributesWindows::default()
            .with_undecorated_shadow(custom_chrome)
            .with_taskbar_icon(icon),
    ))
}
