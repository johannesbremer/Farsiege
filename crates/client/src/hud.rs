mod art;
mod battle;
mod craft;
mod menu;
mod mobile;

use crate::{
    scene::View,
    session::{Action, Page, Session},
    tiles::color,
};
use art::{ICONS, Icon};
use bevy::{
    prelude::*,
    text::{LineBreak, LineHeight},
};

const NAVY: u32 = 0x0b172a;
const PANEL: u32 = 0x162942;
const SOFT: u32 = 0x9caec2;
const WHITE: u32 = 0xf4f8fc;
const GOLD: u32 = 0xffc550;
const TIDE: u32 = 0x4fe0ff;
const FLARE: u32 = 0xff8664;

#[derive(Resource, Default)]
pub struct Hotspots(Vec<(Rect, Action)>);

impl Hotspots {
    pub fn at(&self, pos: Vec2) -> Option<Action> {
        self.0.iter().rev().find(|(r, _)| r.contains(pos)).map(|(_, a)| *a)
    }
}

#[derive(Resource)]
pub struct Art {
    fonts: [Handle<Font>; 3],
    icons: Vec<Handle<Image>>,
}

pub fn init(mut commands: Commands, mut fonts: ResMut<Assets<Font>>, mut images: ResMut<Assets<Image>>) {
    let faces = [
        include_bytes!("../../../assets/fonts/Barlow-SemiBold.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/BarlowCondensed-Bold.ttf").as_slice(),
        include_bytes!("../../../assets/fonts/BarlowCondensed-ExtraBoldItalic.ttf").as_slice(),
    ];
    commands.insert_resource(Art {
        fonts: faces
            .map(|bytes| fonts.add(Font::try_from_bytes(bytes.to_vec()).expect("Embedded Barlow font"))),
        icons: ICONS
            .into_iter()
            .map(|icon| {
                let (w, h, bytes) = art::rgba(icon);
                let mut image = crate::tiles::pixels(w, h, bytes);
                if matches!(icon, Icon::Shade | Icon::Fade) {
                    image.sampler = bevy::image::ImageSampler::linear();
                }
                images.add(image)
            })
            .collect(),
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Face {
    Body,
    Bold,
    Display,
}

#[derive(PartialEq)]
enum Graphic {
    Block,
    Image(Icon),
    Text(String, Face, f32, Justify),
}

#[derive(PartialEq)]
pub struct Element {
    rect: Rect,
    color: Color,
    kind: Graphic,
}

pub type RenderCache = Vec<(Element, Entity)>;

struct Screen {
    w: f32,
    h: f32,
    scale: f32,
    mouse: Option<Vec2>,
    elements: Vec<Element>,
    spots: Vec<(Rect, Action)>,
}

pub fn scale(window: &Window) -> f32 {
    (window.width() / 1280.).min(window.height() / 760.).max(0.1)
}

impl Screen {
    fn new(window: &Window, cursor: Option<Vec2>) -> Self {
        let scale = scale(window);
        Self {
            w: window.width() / scale,
            h: window.height() / scale,
            scale,
            mouse: cursor.map(|p| p / scale),
            elements: Vec::with_capacity(150),
            spots: vec![],
        }
    }
    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let k = self.scale;
        Rect::new((x * k).round(), (y * k).round(), ((x + w) * k).round(), ((y + h) * k).round())
    }
    fn button(&mut self, a: Action, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.spots.push((self.area(x, y, w, h), a));
        self.mouse.is_some_and(|p| Rect::new(x, y, x + w, y + h).contains(p))
    }
    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32, alpha: f32) {
        if w <= 0. || h <= 0. || alpha <= 0. {
            return;
        }
        self.elements.push(Element {
            rect: self.area(x, y, w, h),
            color: color(c).with_alpha(alpha),
            kind: Graphic::Block,
        });
    }
    fn plate(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.fill(x, y, w, h, c, 1.);
    }
    fn icon(&mut self, icon: Icon, x: f32, y: f32, size: f32) {
        self.image(icon, x, y, size, size, Color::WHITE);
    }
    fn image(&mut self, icon: Icon, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.elements.push(Element { rect: self.area(x, y, w, h), color: c, kind: Graphic::Image(icon) });
    }
    #[allow(clippy::too_many_arguments)]
    fn label(
        &mut self,
        msg: impl Into<String>,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        face: Face,
        c: u32,
        justify: Justify,
    ) {
        self.elements.push(Element {
            rect: self.area(x, y, w, size * 1.22),
            color: color(c),
            kind: Graphic::Text(msg.into(), face, (size * self.scale).round(), justify),
        });
    }
    fn text(&mut self, msg: impl Into<String>, x: f32, y: f32, size: f32, c: u32) {
        self.label(msg, x, y, self.w - x, size, Face::Body, c, Justify::Left);
    }
    fn bold(&mut self, msg: impl Into<String>, x: f32, y: f32, size: f32, c: u32) {
        self.label(msg, x, y, self.w - x, size, Face::Bold, c, Justify::Left);
    }
    fn center(&mut self, msg: impl Into<String>, x: f32, y: f32, w: f32, size: f32, c: u32) {
        self.label(msg, x, y, w, size, Face::Bold, c, Justify::Center);
    }
    fn title(&mut self, msg: impl Into<String>, x: f32, y: f32, size: f32, c: u32) {
        self.label(msg, x, y, self.w - x, size, Face::Display, c, Justify::Left);
    }
    fn key(&mut self, msg: &str, x: f32, y: f32, w: f32) {
        self.fill(x, y + 2., w, 25., 0x54708a, 0.93);
        self.plate(x, y, w, 24., 0x2a405a);
        self.center(msg, x, y + 1., w, 17., WHITE);
    }
    fn button_label(&mut self, action: Action, msg: &str, x: f32, y: f32, w: f32) {
        let on = self.button(action, x, y, w, 44.);
        self.fill(x, y, w, 44., if on { 0x335675 } else { PANEL }, 0.98);
        self.center(msg, x, y + 8., w, 21., if on { GOLD } else { WHITE });
    }
}

fn spawn(commands: &mut Commands, art: &Art, e: &Element, index: usize) -> Entity {
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(e.rect.min.x),
        top: px(e.rect.min.y),
        width: px(e.rect.width()),
        height: px(e.rect.height()),
        ..default()
    };
    let mut node = node;
    if let Graphic::Text(_, _, _, justify) = &e.kind {
        node.justify_content = match justify {
            Justify::Center => JustifyContent::Center,
            Justify::Right => JustifyContent::FlexEnd,
            _ => JustifyContent::FlexStart,
        };
        node.align_items = AlignItems::FlexStart;
    }
    let mut entity = commands.spawn((node, GlobalZIndex(index as i32)));
    match &e.kind {
        Graphic::Block => {
            entity.insert(BackgroundColor(e.color));
        }
        Graphic::Image(icon) => {
            entity.insert(ImageNode {
                image: art.icons[*icon as usize].clone(),
                color: e.color,
                ..default()
            });
        }
        Graphic::Text(s, face, size, _) => {
            entity.with_child((
                Node { flex_shrink: 0., ..default() },
                Text::new(s.clone()),
                TextColor(e.color),
                TextFont { font: art.fonts[*face as usize].clone(), font_size: *size, ..default() },
                LineHeight::Px(size * 1.15),
                TextLayout::new(Justify::Left, LineBreak::NoWrap),
            ));
        }
    }
    entity.id()
}

// Keep stable UI entities alive. Only changed elements are submitted to Bevy's layout engine.
pub fn draw(
    mut commands: Commands,
    art: Res<Art>,
    g: Res<Session>,
    window: Single<&Window>,
    view: Single<(&Transform, &Projection), With<View>>,
    mut spots: ResMut<Hotspots>,
    mut previous: Local<RenderCache>,
) {
    let mut ui = Screen::new(&window, g.cursor);
    let (eye, lens) = view.into_inner();
    if g.on_map() {
        battle::hud(&mut ui, &g, eye, lens);
    }
    match g.page {
        Page::Menu => menu::lobby(&mut ui, &g),
        Page::Teams => menu::teams(&mut ui, &g),
        Page::Connecting => menu::connecting(&mut ui, &g),
        Page::Pause => menu::pause(&mut ui, &g),
        Page::Guide => menu::guide(&mut ui, g.touch.active),
        Page::Craft => craft::panel(&mut ui, &g),
        Page::Play => (),
    }
    if g.touch.active {
        mobile::overlay(&mut ui, &g);
    }
    #[cfg(target_arch = "wasm32")]
    crate::browser_fields::show(&g, window.size(), &ui.spots);
    spots.0 = ui.spots;
    while previous.len() > ui.elements.len() {
        commands.entity(previous.pop().unwrap().1).despawn();
    }
    for (i, e) in ui.elements.into_iter().enumerate() {
        if let Some((old, id)) = previous.get_mut(i) {
            if *old != e {
                commands.entity(*id).despawn();
                *id = spawn(&mut commands, &art, &e, i);
                *old = e;
            }
        } else {
            let id = spawn(&mut commands, &art, &e, i);
            previous.push((e, id));
        }
    }
}
