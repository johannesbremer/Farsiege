//! Native text inputs provide system selection, paste and soft keyboards on the web.
use crate::session::{Action, Field, Session};
use bevy::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::HtmlInputElement;

fn field(id: &str) -> Option<HtmlInputElement> {
    web_sys::window()?.document()?.get_element_by_id(id)?.dyn_into().ok()
}

pub fn read(g: &mut Session) -> bool {
    let mut join = false;
    for (name, value) in [("room", &mut g.room), ("server", &mut g.server), ("playerName", &mut g.name_text)]
    {
        let Some(input) = field(name) else { continue };
        if input.has_attribute("data-edited") {
            *value = input.value();
            let _ = input.remove_attribute("data-edited");
        }
        if input.has_attribute("data-submit") {
            let _ = input.remove_attribute("data-submit");
            join = if name == "playerName" {
                g.name_dialog.is_some()
            } else {
                g.name_dialog.is_none()
                    && g.page == crate::session::Page::Menu
                    && g.kind == crate::session::Kind::Online
            };
        }
    }
    join
}

pub fn show(g: &Session, size: Vec2, spots: &[(Rect, Action)]) {
    for (name, kind, value) in [
        ("room", Field::Room, &g.room),
        ("server", Field::Server, &g.server),
        ("playerName", Field::Name, &g.name_text),
    ] {
        let Some(input) = field(name) else { continue };
        let Some(row) = input.parent_element() else { continue };
        let Some((r, _)) = spots.iter().find(|(_, a)| *a == Action::Edit(kind)) else {
            if !row.has_attribute("hidden") {
                let _ = row.set_attribute("hidden", "");
            }
            continue;
        };
        let min = r.min / size * 100.;
        let dim = r.size() / size * 100.;
        let style = format!(
            "left:{}%;top:{}%;width:{}%;height:{}%;font-size:{}vh",
            min.x,
            min.y,
            dim.x,
            dim.y,
            dim.y * 0.49
        );
        if row.get_attribute("style").as_ref() != Some(&style) {
            let _ = row.set_attribute("style", &style);
        }
        if input.value() != *value && !input.has_attribute("data-edited") {
            input.set_value(value);
        }
        if row.has_attribute("hidden") {
            let _ = row.remove_attribute("hidden");
        }
    }
}

pub fn focus_room() {
    if let Some(input) = field("room") {
        let _ = input.focus();
    }
}
