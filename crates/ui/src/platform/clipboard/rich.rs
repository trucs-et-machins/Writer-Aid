//! The text selected outside fields, with its formatting: what a browser copies by itself,
//! without the app's own classes and ids. Bold and italic that come from a class (the reading
//! view) become `<b>` and `<i>`, so they survive a paste elsewhere.

use leptos::prelude::{document, window};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{Element, Node, Range};

use super::Taken;

/// The classes that mean a format, and the tag that says the same.
const LOOKS: [(&str, &str); 2] = [(".wa-read__b", "b"), (".wa-read__i", "i")];
/// Tags whose format reaches a selection made inside them.
const INLINE: [&str; 9] = ["SPAN", "A", "B", "I", "EM", "STRONG", "S", "DEL", "CODE"];

/// The selection as plain text and as HTML; `None` if nothing is selected.
pub(super) fn selection() -> Option<Taken> {
    let selection = window().get_selection().ok()??;
    let text = String::from(selection.to_string());
    if text.is_empty() {
        return None;
    }
    let html = selection.get_range_at(0).ok();
    let html = html.and_then(|range| markup(&range).ok());
    Some((text, html.filter(|html| !html.is_empty())))
}

fn markup(range: &Range) -> Result<String, JsValue> {
    let holder = document().create_element("div")?;
    holder.append_child(&wrapped(range)?)?;
    for (class, tag) in LOOKS {
        for element in elements(&holder, class)? {
            let look = document().create_element(tag)?;
            while let Some(child) = element.first_child() {
                look.append_child(&child)?;
            }
            element.append_child(&look)?;
        }
    }
    for element in elements(&holder, "*")? {
        for name in element.get_attribute_names() {
            if let Some(name) = name.as_string().filter(|name| name != "href") {
                element.remove_attribute(&name)?;
            }
        }
    }
    Ok(holder.inner_html())
}

/// A copy of the range, inside copies of the inline elements around it.
fn wrapped(range: &Range) -> Result<Node, JsValue> {
    let mut copy: Node = range.clone_contents()?.into();
    let mut around = Some(range.common_ancestor_container()?);
    while let Some(node) = around {
        if let Some(element) = node.dyn_ref::<Element>() {
            if !INLINE.contains(&element.tag_name().as_str()) {
                break;
            }
            let shell = element.clone_node()?;
            shell.append_child(&copy)?;
            copy = shell;
        }
        around = node.parent_node();
    }
    Ok(copy)
}

fn elements(holder: &Element, selector: &str) -> Result<Vec<Element>, JsValue> {
    let found = holder.query_selector_all(selector)?;
    let nodes = (0..found.length()).filter_map(|at| found.item(at));
    Ok(nodes.filter_map(|node| node.dyn_into().ok()).collect())
}
