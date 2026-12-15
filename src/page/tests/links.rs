use super::*;

struct Assets;

impl ResourceLoader for Assets {
    fn load(&self, uri: &str) -> Result<Option<Vec<u8>>, String> {
        let content = match uri {
            "memory:/hide.css" => "button { display: none }",
            "memory:/one.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#
            }
            "memory:/two.svg" => {
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"/>"#
            }
            _ => return Ok(None),
        };
        Ok(Some(content.as_bytes().to_vec()))
    }
}

fn page(markup: &str) -> Page {
    let mut page = Page::new(
        1,
        markup,
        "memory:/index.html",
        Arc::new(Assets),
        Rc::new(UnboundHost),
        None,
    );
    page.html.resolve(0.0);
    page
}

#[test]
fn removing_href_without_a_loaded_stylesheet_is_safe() {
    for rel in ["icon", "stylesheet"] {
        let mut page = page(&format!(r#"<link id="link" rel="{rel}" href="missing">"#));
        let link = page.html.get_element_by_id("link").unwrap();
        page.update_dom(|dom| dom.set_attribute(link.as_u64(), "href", None).unwrap());
        page.html.resolve(0.0);
        assert!(!page.html.has_pending_critical_resources());
        assert!(!page.html.node_has_stylesheet(link));
    }
}

#[test]
fn removing_a_link_before_its_response_releases_the_render_block() {
    let mut page = page(r#"<link id="link" rel="stylesheet"><button id="button"></button>"#);
    let link = page.html.get_element_by_id("link").unwrap();
    page.update_dom(|dom| {
        dom.set_attribute(link.as_u64(), "href", Some("hide.css"))
            .unwrap()
    });
    assert!(page.html.has_pending_critical_resources());
    page.update_dom(|dom| dom.remove(link.as_u64()).unwrap());
    assert!(!page.html.has_pending_critical_resources());
    page.html.resolve(0.0);
    assert!(!page.html.has_pending_critical_resources());
    assert!(!page.html.node_has_stylesheet(link));
    assert!(
        page.html
            .can_receive_focus(page.html.get_element_by_id("button").unwrap())
    );
}

#[test]
fn only_the_current_link_can_apply_styles() {
    let mut page = page(r#"<link id="link" rel="stylesheet"><button id="button"></button>"#);
    let link = page.html.get_element_by_id("link").unwrap();
    let button = page.html.get_element_by_id("button").unwrap();
    page.update_dom(|dom| {
        dom.set_attribute(link.as_u64(), "href", Some("hide.css"))
            .unwrap();
        dom.set_attribute(link.as_u64(), "href", Some("missing.css"))
            .unwrap();
    });
    page.html.resolve(0.0);
    assert!(!page.html.has_pending_critical_resources());
    assert!(page.html.can_receive_focus(button));
    page.update_dom(|dom| {
        dom.set_attribute(link.as_u64(), "href", Some("hide.css"))
            .unwrap()
    });
    page.html.resolve(0.0);
    assert!(!page.html.can_receive_focus(button));
    page.html.reload_resource_by_href("hide.css");
    page.update_dom(|dom| {
        dom.set_attribute(link.as_u64(), "rel", Some("icon"))
            .unwrap()
    });
    page.html.resolve(0.0);
    assert!(page.html.can_receive_focus(button));
}

#[test]
fn an_unresolvable_import_does_not_discard_the_rest_of_the_sheet() {
    let page = page(
        r#"<style>@import "https://[bad"; @import "hide.css"; input { display: none }</style>
        <button id="button"></button><input id="input">"#,
    );
    assert!(
        !page
            .html
            .can_receive_focus(page.html.get_element_by_id("button").unwrap())
    );
    assert!(
        !page
            .html
            .can_receive_focus(page.html.get_element_by_id("input").unwrap())
    );
}

#[test]
fn removed_inline_styles_and_titles_are_not_flushed() {
    for tag in ["style", "title"] {
        let mut page = page("<button></button>");
        page.update_dom(|dom| {
            let head = dom.query(0, "head", true).unwrap()[0];
            let node = dom.create_element(tag).unwrap();
            dom.insert(head, node, 0).unwrap();
            dom.set_text(node, "button {display: none}").unwrap();
            dom.remove(node).unwrap();
        });
        page.html.resolve(0.0);
        assert_eq!(page.html.author_stylesheets().count(), 0);
    }
}

#[test]
fn clearing_or_failing_to_replace_an_image_drops_the_old_content() {
    for replacement in [None, Some(""), Some("missing.svg")] {
        let mut page = page(r#"<img id="avatar" src="one.svg">"#);
        let id = page.html.get_element_by_id("avatar").unwrap();
        let image = |page: &Page| {
            page.html
                .get_node(id)
                .unwrap()
                .element_data()
                .unwrap()
                .image_data()
                .is_some()
        };
        assert!(image(&page));
        page.update_dom(|dom| dom.set_attribute(id.as_u64(), "src", replacement).unwrap());
        page.html.resolve(0.0);
        assert!(!image(&page), "{replacement:?}");
    }
}

#[test]
fn queued_image_cannot_overwrite_a_newer_cached_source() {
    let mut page = page(r#"<img id="avatar" src="one.svg"><img id="other">"#);
    let avatar = page.html.get_element_by_id("avatar").unwrap();
    let other = page.html.get_element_by_id("other").unwrap();
    page.update_dom(|dom| {
        dom.set_attribute(avatar.as_u64(), "src", Some("two.svg"))
            .unwrap();
        dom.set_attribute(other.as_u64(), "src", Some("two.svg"))
            .unwrap();
        dom.set_attribute(avatar.as_u64(), "src", Some("one.svg"))
            .unwrap();
    });
    page.html.resolve(0.0);
    assert_eq!(
        page.html.get_client_bounding_rect(avatar).unwrap().width,
        10.0
    );
    assert_eq!(
        page.html.get_client_bounding_rect(other).unwrap().width,
        20.0
    );
}

#[test]
fn a_missing_image_can_be_requested_again() {
    let loader = Arc::new(Loader::default());
    let mut page = Page::new(
        1,
        "<img>",
        "memory:/index.html",
        loader.clone(),
        Rc::new(UnboundHost),
        None,
    );
    for _ in 0..2 {
        page.update_dom(|dom| {
            let id = dom.query(0, "img", true).unwrap()[0];
            dom.set_attribute(id, "src", Some("missing.svg")).unwrap();
        });
        page.html.resolve(0.0);
    }
    assert_eq!(*loader.0.lock().unwrap(), ["memory:/missing.svg"; 2]);
}

#[test]
fn list_numbers_and_table_columns_follow_html_attributes() {
    use blitz_dom::node::{Marker, SpecialElementData};

    let columns = |markup: &str| {
        let page = page(markup);
        let id = page.html.get_element_by_id("table").unwrap();
        let element = page.html.get_node(id).unwrap().element_data().unwrap();
        let SpecialElementData::TableRoot(table) = &element.special_data else {
            panic!("expected a table");
        };
        table
            .cells
            .iter()
            .map(|cell| cell.column)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        columns("<table id=table><tr><td rowspan=2>A<td>B<tr><td>C<tr><td>D</table>"),
        [0, 1, 1, 0],
    );
    assert_eq!(
        columns("<table id=table><tr><td>A<td rowspan=2>B<tr><td colspan=2>C<td>D</table>"),
        [0, 1, 2, 0],
    );
    assert_eq!(
        columns("<table id=table><tr><td colspan=65535>A<td colspan=0>B<td>C</table>"),
        [0, 1000, 1001],
    );

    for (attrs, expected) in [
        ("start=0", ["0. ", "1. "]),
        ("start=-2", ["-2. ", "-1. "]),
        ("reversed", ["2. ", "1. "]),
        ("reversed start=0", ["0. ", "-1. "]),
        ("reversed start=5", ["5. ", "4. "]),
    ] {
        let page = page(&format!("<ol {attrs}><li id=a>A<li id=b>B</ol>"));
        for (id, number) in ["a", "b"].into_iter().zip(expected) {
            let id = page.html.get_element_by_id(id).unwrap();
            let element = page.html.get_node(id).unwrap().element_data().unwrap();
            let item = element.list_item_data.as_ref().unwrap();
            assert_eq!(item.marker, Marker::String(number.to_owned()), "{attrs}");
        }
    }
}
