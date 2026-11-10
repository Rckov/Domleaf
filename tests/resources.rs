use std::time::Duration;

use engine_core::{
    Core, CoreError, CoreOptions, DiagnosticCode, DocumentSource, ResourceKind, ResourceSource,
    Viewport,
};

const PNG_2X2: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 1, 115, 82, 71, 66, 0, 174, 206, 28, 233, 0, 0, 0, 4, 103, 65,
    77, 65, 0, 0, 177, 143, 11, 252, 97, 5, 0, 0, 0, 9, 112, 72, 89, 115, 0, 0, 14, 195, 0, 0, 14,
    195, 1, 199, 111, 168, 100, 0, 0, 0, 17, 73, 68, 65, 84, 24, 87, 99, 248, 207, 192, 240, 31,
    132, 25, 96, 12, 0, 71, 202, 7, 249, 60, 228, 9, 10, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96,
    130,
];

#[test]
fn registered_stylesheet_raster_svg_and_font_are_loaded_in_memory() {
    let mut core = Core::new(CoreOptions::default()).unwrap();
    core.register_resource(ResourceSource::new(
        "memory:/style.css",
        ResourceKind::AuthorStylesheet,
        b"html,body{margin:0}#styled{width:73px;height:11px}",
    ))
    .unwrap();
    let raster_resource = core
        .register_resource(ResourceSource::new(
            "memory:/pixel.png",
            ResourceKind::RasterImage,
            PNG_2X2,
        ))
        .unwrap();
    core.register_resource(ResourceSource::new("memory:/shape.svg", ResourceKind::SvgDocument,
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="12" height="8"><rect width="12" height="8" fill="red"/></svg>"#,
    ))
    .unwrap();
    core.register_resource(ResourceSource::new(
        "memory:/font.woff2",
        ResourceKind::Font,
        include_bytes!("fixtures/DejaVuSans.woff2"),
    ))
    .unwrap();

    let html = r#"
        <link rel="stylesheet" href="memory:/style.css">
        <style>@font-face{font-family:Fixture;src:url('memory:/font.woff2') format('woff2')}#text{font:20px Fixture}</style>
        <div id="styled"></div>
        <img id="raster" src="memory:/pixel.png">
        <img id="svg" src="memory:/shape.svg">
        <div id="text">Engine مرحبا</div>
    "#;
    let document = core
        .create_document(DocumentSource::new(html), Viewport::new(300.0, 200.0, 1.0))
        .unwrap();
    core.resolve(document, Duration::ZERO).unwrap();

    let styled = core
        .find_element_by_id(document, "styled")
        .unwrap()
        .unwrap();
    let raster = core
        .find_element_by_id(document, "raster")
        .unwrap()
        .unwrap();
    let svg = core.find_element_by_id(document, "svg").unwrap().unwrap();
    let text = core.find_element_by_id(document, "text").unwrap().unwrap();
    assert_eq!(core.border_box(document, styled).unwrap().size.width, 73.0);
    assert_eq!(core.border_box(document, raster).unwrap().size.width, 2.0);
    assert_eq!(core.border_box(document, svg).unwrap().size.width, 12.0);
    assert!(core.border_box(document, text).unwrap().size.height > 20.0);
    assert!(core.drain_diagnostics().unwrap().is_empty());

    core.replace_resource(
        raster_resource,
        ResourceSource::new("memory:/pixel.png", ResourceKind::RasterImage, PNG_2X2),
    )
    .unwrap();
    assert!(
        core.drain_diagnostics()
            .unwrap()
            .iter()
            .any(|item| item.code == DiagnosticCode::CapabilityUnavailable)
    );

    core.remove_resource(raster_resource).unwrap();
    let diagnostics = core.drain_diagnostics().unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::MissingResource)
    );
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::CapabilityUnavailable)
    );
}

#[test]
fn replacing_and_removing_resources_invalidate_documents() {
    let mut core = Core::new(CoreOptions::default()).unwrap();
    let stylesheet = core
        .register_resource(ResourceSource::new(
            "memory:/style.css",
            ResourceKind::AuthorStylesheet,
            b"#box{width:40px;height:10px}",
        ))
        .unwrap();
    let document = core
        .create_document(
            DocumentSource::new(
                "<link rel='stylesheet' href='memory:/style.css'><div id='box'></div>",
            ),
            Viewport::new(200.0, 100.0, 1.0),
        )
        .unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    let box_node = core.find_element_by_id(document, "box").unwrap().unwrap();
    assert_eq!(
        core.border_box(document, box_node).unwrap().size.width,
        40.0
    );

    core.replace_resource(
        stylesheet,
        ResourceSource::new(
            "memory:/style.css",
            ResourceKind::AuthorStylesheet,
            b"#box{width:90px;height:10px}",
        ),
    )
    .unwrap();
    assert_eq!(
        core.border_box(document, box_node),
        Err(CoreError::UnresolvedDocument)
    );
    core.resolve(document, Duration::ZERO).unwrap();
    assert_eq!(
        core.border_box(document, box_node).unwrap().size.width,
        90.0
    );

    core.remove_resource(stylesheet).unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    let diagnostics = core.drain_diagnostics().unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.code == DiagnosticCode::MissingResource)
    );
}

#[test]
fn external_and_filesystem_resource_schemes_are_rejected() {
    let mut core = Core::new(CoreOptions::default()).unwrap();
    for uri in ["https://example.com/a.css", "file:///C:/a.css", "C:/a.css"] {
        assert!(matches!(
            core.register_resource(ResourceSource::new(
                uri,
                ResourceKind::AuthorStylesheet,
                b""
            )),
            Err(CoreError::UnsupportedResourceScheme { .. })
        ));
    }
}

#[test]
fn registering_a_resource_keeps_relative_references_and_other_documents_resolved() {
    let mut core = Core::new(CoreOptions::default()).unwrap();
    let mut source = DocumentSource::new("<img id='icon' src='icons/a.png'>");
    source.base_resource_uri = Some("memory:/views/page.html".to_owned());
    let document = core
        .create_document(source, Viewport::new(100.0, 100.0, 1.0))
        .unwrap();
    let other = core
        .create_document(
            DocumentSource::new("<div id='box'></div>"),
            Viewport::new(100.0, 100.0, 1.0),
        )
        .unwrap();
    core.resolve(document, Duration::ZERO).unwrap();
    core.resolve(other, Duration::ZERO).unwrap();
    let icon = core.find_element_by_id(document, "icon").unwrap().unwrap();
    let other_box = core.find_element_by_id(other, "box").unwrap().unwrap();

    core.register_resource(ResourceSource::new(
        "memory:/views/icons/a.png",
        ResourceKind::RasterImage,
        PNG_2X2,
    ))
    .unwrap();

    let attributes = core.snapshot_node(document, icon).unwrap().attributes;
    assert!(
        attributes
            .iter()
            .any(|attribute| attribute.name == "src" && attribute.value == "icons/a.png")
    );
    assert!(core.border_box(other, other_box).is_ok());
    core.resolve(document, Duration::ZERO).unwrap();
    assert_eq!(core.border_box(document, icon).unwrap().size.width, 2.0);
}
