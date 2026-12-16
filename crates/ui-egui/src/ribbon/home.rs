//! Home ribbon controls over the registered command surface.

use craft::font_manager::picker::{FontPicker, FontPickerKind, HostFontGroup, NameClick};
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, IconButton, PopupMark, SplitButton, SplitMenu, ToggleButton};
use craft::ui::contract::{Bind, Entry, Gap, PopupKind, Props, Show, ShowContainer, TooltipSpec, Trigger};
use craft::ui::controls::disclosure::DisclosureGlyph;
use craft::ui::display::Divider;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::primitives::{IconMark, IconSpec};
use craft::ui::runtime::commands::{self, CommandRef};
use craft::ui::runtime::env::{Env, Word};
use craft::ui::style::DataColor;
use craft::ui::text::{NumberField, NumberPick, PresetClick};
use egui::{Color32, Ui};
use serde_json::{Value, json};

use super::arrange::arrange_menu;
use super::galleries::{
    self, apply_fill, cref_param, effects_menu, layout_gallery, outline_menu, quick_styles, shapes_gallery,
};
use super::{fmt_state, fonts};
use crate::SlideApp;
use crate::icons::Icon;
use crate::panels::color_row::{color_menu, take_color_answer};

const HIGHLIGHT_KEY: &str = "ribbon.home.highlight";
const FONT_COLOR_KEY: &str = "ribbon.home.fontColor";
const SHAPE_FILL_KEY: &str = "ribbon.home.shapeFill";
const SHAPE_OUTLINE_KEY: &str = "ribbon.home.shapeOutline";

/// Shows a painter whose single click toggles and whose double click keeps it armed.
pub(super) fn painter_toggle(
    app: &mut SlideApp,
    ui: &mut Ui,
    (icon, arrangement): (Icon, Arrangement),
    label: &str,
    cmd: &str,
    armed: bool,
    tooltip: &str,
) {
    let output = ToggleButton::new(label.to_owned(), Bind::given(armed))
        .icon(icon.id())
        .arrangement(arrangement)
        .icon_only()
        .enabled(commands::resolve(ui.ctx(), cmd).enabled)
        .tooltip(TooltipSpec::new(tooltip.to_owned()))
        .show(ui);
    let params = match output.clicks {
        2 => json!({"sticky": true}),
        1 if armed => json!({"on": false}),
        1 => json!({}),
        _ => return,
    };
    let _ = app.run(cmd, params);
}

/// A button that shows only the three dots and opens `body` as a menu: the group's less used commands.
fn more_menu(ui: &mut Ui, name: &'static str, mut body: impl FnMut(&mut Ui)) {
    let button = IconButton::new(Icon::More.id()).label(Word::plain(tl!("More"))).popup(PopupKind::Menu).show(ui);
    Menu::new(Word::plain(tl!(name))).opened_by(&button.response, Trigger::Click).show(ui, |ui, _| body(ui));
}

fn clipboard(app: &mut SlideApp, ui: &mut Ui) {
    IconButton::command(Icon::Undo.id(), "edit.undo").label(Word::plain(tl!("Undo"))).show(ui);
    IconButton::command(Icon::Redo.id(), "edit.redo").label(Word::plain(tl!("Redo"))).show(ui);
    let entries = [
        ("edit.paste", "Paste"),
        ("edit.pasteText", "Paste and Match Formatting"),
        ("app.pasteSpecial", "Paste Special…"),
        ("edit.cut", "Cut"),
        ("edit.copy", "Copy"),
    ]
    .map(|(command, label)| Entry::new(command, Word::plain(tl!(label))).enabled(commands::resolve(ui.ctx(), command).enabled));
    let output = SplitButton::command("edit.paste", SplitMenu::Entries(&entries))
        .label(Word::plain(tl!("Paste")))
        .icon(Icon::Paste.id())
        .icon_only()
        .show(ui);
    if let Some(command) = output.chosen {
        if matches!(command, "edit.paste" | "edit.pasteText") {
            // Through the fired-command pipeline, which reads the system clipboard.
            commands::fire(ui.ctx(), command, commands::FireSource::Menu);
        } else {
            let _ = app.run(command, json!({}));
        }
    }
    let armed = app.session.painter.is_some();
    let tooltip = Env::of(ui).view().resolve(&Word::plain(tl!("Format Painter (double-click to keep it on)")).into());
    painter_toggle(app, ui, (Icon::FormatPainter, Arrangement::Inline), tl!("Format"), "format.painter", armed, tooltip.as_str());
    IconButton::command(Icon::DeleteSlide.id(), "edit.delete").label(Word::plain(tl!("Delete"))).show(ui);
}

/// The height the New Slide menu's actions take under its layout gallery.
const NEW_SLIDE_ACTIONS_HEIGHT: f32 = 160.0;

fn slides(app: &mut SlideApp, ui: &mut Ui) {
    SplitButton::<()>::command(
        "slide.new",
        SplitMenu::Body(Box::new(|ui, cx| {
            layout_gallery(app, ui, cx, "slide.new", NEW_SLIDE_ACTIONS_HEIGHT);
            Divider::horizontal().show(ui);
            MenuItem::command("slide.duplicate").label(Word::plain(tl!("Duplicate Selected Slides"))).show(ui);
            if MenuItem::new(Word::plain(tl!("Slides from Outline…"))).show(ui).ran {
                app.open_dialog("outline", json!({}));
            }
            let desktop = app.host.files().can_pick();
            let reuse =
                [Entry::new(false, Word::plain(tl!("Reuse Slides…"))), Entry::new(true, Word::plain(tl!("Reuse Slides (Keep Source Formatting)…")))]
                    .map(|entry| {
                        if desktop {
                            entry
                        } else {
                            entry.disabled_reason(Word::plain(tl!("Choosing a presentation to reuse needs the desktop app")))
                        }
                    });
            if let Some(keep) = Menu::inline(Word::plain(tl!("Reuse Slides"))).pick(ui, &reuse).picked {
                let _ = app.run("app.reuseSlidesDialog", json!({"keepFormatting": keep}));
            }
        })),
    )
    .label(Word::plain(tl!("New Slide")))
    .icon(Icon::NewSlide.id())
    .arrangement(Arrangement::Inline)
    .show(ui);
    let layout = IconButton::new(Icon::Layout.id())
        .label(Word::plain(tl!("Layout")))
        .popup(PopupKind::Menu)
        .popup_mark(PopupMark::Menu)
        .enabled(commands::resolve(ui.ctx(), "slide.layout").enabled)
        .show(ui);
    Menu::new(Word::plain(tl!("Layout"))).opened_by(&layout.response, Trigger::Click).show(ui, |ui, cx| layout_gallery(app, ui, cx, "slide.layout", 0.0));
    ToggleButton::command(CommandRef::new("slide.hide")).label(Word::plain(tl!("Hide Slide"))).icon(Icon::HideSlide.id()).icon_only().show(ui);
    more_menu(ui, "Slides", |ui| {
        MenuItem::command("slide.reset").label(Word::plain(tl!("Reset"))).show(ui);
        MenuItem::command("section.add").label(Word::plain(tl!("Add Section"))).show(ui);
        MenuItem::command("section.removeAll").label(Word::plain(tl!("Remove All Sections"))).show(ui);
    });
}

fn font(app: &mut SlideApp, ui: &mut Ui, state: &Value) {
    Row::new().gap(Gap::Tight).show(ui, |ui, _| {
            let family = state["font"].as_str().unwrap_or_default().to_owned();
            let theme = fonts::theme_font_rows(app);
            let groups = [HostFontGroup::new(None, &theme)];
            let actions = [Word::plain(tl!("Rescan Installed Fonts")).into()];
            let picked = ui
                .allocate_ui_with_layout(egui::vec2(125.0, ui.available_height()), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    super::compact(ui, |ui| FontPicker::new(Word::plain(tl!("Font")), Bind::given(family), fonts::catalog())
                .kind(FontPickerKind::Plain)
                .name_click(NameClick::OpensList)
                .host(&groups)
                .actions(&actions)
                .enabled(commands::resolve(ui.ctx(), "format.font").enabled)
                .show(ui))
                })
                .inner;
            if let Some(family) = picked.host_picked.as_ref().or(picked.picked.as_ref()).or_else(|| picked.edit.events.committed()) {
                let _ = app.run("format.font", json!({"family": family}));
            }
            // Actions have their own index: action 0 is Rescan even with two theme faces and many families.
            if picked.action == Some(0) {
                let _ = app.run("font.rescan", json!({}));
            }
            let presets: Vec<_> =
                deckcraft_engine::cmd::format::SIZES.iter().map(|size| Entry::new(NumberPick::Number(*size), size.to_string())).collect();
            let size = ui.allocate_ui_with_layout(egui::vec2(70.0, ui.available_height()), egui::Layout::left_to_right(egui::Align::Center), |ui| super::compact(ui, |ui| NumberField::new(Word::plain(tl!("Font size")), Bind::given(state["size"].as_f64()))
                .presets(&presets)
                .preset_click(PresetClick::OpensList)
                .enabled(commands::resolve(ui.ctx(), "format.size").enabled)
                .show(ui))).inner;
            if let Some(Some(size)) = size.events.committed() {
                let _ = app.run("format.size", json!({"size": size}));
            }
            for (command, label, icon) in [("format.grow", "Increase Font Size", Icon::FontGrow), ("format.shrink", "Decrease Font Size", Icon::FontShrink)] {
                IconButton::command(icon.id(), command).label(Word::plain(tl!(label))).show(ui);
            }
            for (command, label, icon) in [("format.bold", "Bold", Icon::Bold), ("format.italic", "Italic", Icon::Italic), ("format.underline", "Underline", Icon::Underline)] {
                ToggleButton::command(CommandRef::new(command)).label(Word::plain(tl!(label))).icon(icon.id()).icon_only().show(ui);
            }
            text_color(app, ui, TextColor::Highlight);
            text_color(app, ui, TextColor::Font);
            more_menu(ui, "Font", |ui| {
                for (command, label) in [
                    ("format.strikethrough", "Strikethrough"),
                    ("format.superscript", "Superscript"),
                    ("format.subscript", "Subscript"),
                    ("format.clear", "Clear All Formatting"),
                ] {
                    MenuItem::command(command).label(Word::plain(tl!(label))).show(ui);
                }
                for (label, mode) in [("Sentence case.", "sentence"), ("lowercase", "lower"), ("UPPERCASE", "upper"), ("Capitalize Each Word", "title"), ("tOGGLE cASE", "toggle")] {
                    MenuItem::command(CommandRef::with_params("format.case", json!({"mode": mode}))).label(Word::plain(tl!(label))).show(ui);
                }
                for (label, pt) in [("Very Tight", -3.0), ("Tight", -1.5), ("Normal", 0.0), ("Loose", 3.0), ("Very Loose", 6.0)] {
                    MenuItem::command(CommandRef::with_params("format.spacing", json!({"pt": pt}))).label(Word::plain(tl!(label))).show(ui);
                }
                MenuItem::command("format.fontDialog").label(Word::plain(tl!("Font…"))).show(ui);
            });
        });
    }

#[derive(Clone, Copy)]
enum TextColor {
    Highlight,
    Font,
}

impl TextColor {
    fn apply(self, app: &mut SlideApp, pick: Option<deckcraft_model::ColorRef>) {
        let command = match self {
            Self::Highlight => "format.highlight",
            Self::Font => "format.color",
        };
        let _ = app.run(command, json!({"color": pick.as_ref().map(cref_param)}));
    }
}

fn text_color(app: &mut SlideApp, ui: &mut Ui, target: TextColor) {
    let (key, label, command, icon, color, none) = match target {
        TextColor::Highlight => (HIGHLIGHT_KEY, "Text Highlight Color", "format.highlight", Icon::Highlight, Color32::YELLOW, Some(tl!("No Color"))),
        TextColor::Font => (FONT_COLOR_KEY, "Font Color", "format.color", Icon::FontColor, Color32::from_rgb(0xC0, 0, 0), None),
    };
    let hex = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
    SplitButton::<()>::command(
        CommandRef::with_params(command, json!({"color": hex})),
        SplitMenu::Body(Box::new(|ui, cx| {
            if let Some(pick) = color_menu(app, ui, cx, key, none) {
                target.apply(app, pick);
            }
        })),
    )
    .label(Word::plain(tl!(label)))
    .icon(IconSpec::from(icon.id()).with_mark(IconMark::bar(DataColor::new(color))))
    .icon_only()
    .show(ui);
}

fn paragraph(app: &mut SlideApp, ui: &mut Ui) {
    Row::new().gap(Gap::Tight).show(ui, |ui, _| {
            for (command, label, icon, tab) in
                [("format.bullets", "Bullets", Icon::Bullets, "bulleted"), ("format.numbering", "Numbering", Icon::Numbering, "numbered")]
            {
                SplitButton::<()>::command(
                    command,
                    SplitMenu::Body(Box::new(|ui, cx| {
                        MenuItem::command(CommandRef::with_params(command, json!({"on": false}))).label(Word::plain(tl!("None"))).show(ui);
                        if tab == "bulleted" {
                            let bullet = cx.env.resolve(&Word::plain(tl!("Bullet")).into());
                            for ch in ["•", "○", "■", "□", "◆", "➢", "✓", "–", "★"] {
                                MenuItem::command(CommandRef::with_params(command, json!({"on": true, "char": ch})))
                                    .label(format!("{ch}  {}", bullet.as_str()))
                                    .show(ui);
                            }
                        } else {
                            for (label, scheme) in [
                                ("1. 2. 3.", "arabicPeriod"),
                                ("1) 2) 3)", "arabicParenR"),
                                ("I. II. III.", "romanUcPeriod"),
                                ("i. ii. iii.", "romanLcPeriod"),
                                ("A. B. C.", "alphaUcPeriod"),
                                ("a) b) c)", "alphaLcParenR"),
                                ("a. b. c.", "alphaLcPeriod"),
                            ] {
                                MenuItem::command(CommandRef::with_params(command, json!({"on": true, "scheme": scheme}))).label(label).show(ui);
                            }
                        }
                        Divider::horizontal().show(ui);
                        if MenuItem::new(Word::plain(tl!("Bullets and Numbering…"))).show(ui).ran {
                            app.open_dialog("bullets", json!({"tab": tab}));
                        }
                    })),
                )
                .label(Word::plain(tl!(label)))
                .icon(icon.id())
                .icon_only()
                .show(ui);
            }
            let align = IconButton::new(Icon::AlignLeft.id())
                .label(Word::plain(tl!("Align")))
                .popup(PopupKind::Menu)
                .popup_mark(PopupMark::Menu)
                .show(ui);
            Menu::new(Word::plain(tl!("Align"))).opened_by(&align.response, Trigger::Click).show(ui, |ui, _| {
                for (command, label) in [
                    ("format.alignLeft", "Align Left"),
                    ("format.alignCenter", "Center"),
                    ("format.alignRight", "Align Right"),
                    ("format.justify", "Justify"),
                ] {
                    MenuItem::command(command).label(Word::plain(tl!(label))).show(ui);
                }
            });
            more_menu(ui, "Paragraph", |ui| {
                MenuItem::command(CommandRef::with_params("format.numbering", json!({"on": true, "scheme": "arabicPeriod"})))
                    .label(Word::plain(tl!("Numbering")))
                    .show(ui);
                MenuItem::command("format.outdent").label(Word::plain(tl!("Decrease List Level"))).show(ui);
                MenuItem::command("format.indent").label(Word::plain(tl!("Increase List Level"))).show(ui);
                Divider::horizontal().show(ui);
                for lines in [1.0, 1.5, 2.0, 2.5, 3.0] {
                    MenuItem::command(CommandRef::with_params("format.lineSpacing", json!({"lines": lines})))
                        .label(format!("{} {lines:.1}", crate::i18n::t_flat("Line Spacing")))
                        .show(ui);
                }
                MenuItem::command("format.paragraphDialog").label(Word::plain(tl!("Paragraph…"))).show(ui);
                if MenuItem::new(Word::plain(tl!("Tabs…"))).show(ui).ran {
                    app.open_dialog("tabs", json!({}));
                }
                Divider::horizontal().show(ui);
                for (count, label) in [(1, "1 Column"), (2, "2 Columns"), (3, "3 Columns")] {
                    MenuItem::command(CommandRef::with_params("format.columns", json!({"count": count, "spacing": 18})))
                        .label(Word::plain(tl!(label)))
                        .show(ui);
                }
                MenuItem::command("format.columns").label(Word::plain(tl!("More Columns…"))).show(ui);
                Divider::horizontal().show(ui);
                for (label, dir) in
                    [("Horizontal", "horizontal"), ("Rotate all text 90°", "rotate90"), ("Rotate all text 270°", "rotate270"), ("Stacked", "stacked")]
                {
                    MenuItem::command(CommandRef::with_params("format.direction", json!({"dir": dir}))).label(Word::plain(tl!(label))).show(ui);
                }
                for (label, anchor) in [("Top", "top"), ("Middle", "middle"), ("Bottom", "bottom")] {
                    MenuItem::command(CommandRef::with_params("format.anchor", json!({"anchor": anchor}))).label(Word::plain(tl!(label))).show(ui);
                }
            });
    });
}

fn drawing(app: &mut SlideApp, ui: &mut Ui) {
    let shapes = Button::new(Word::plain(tl!("Shapes")))
        .icon(Icon::Shapes.id())
        .arrangement(Arrangement::Inline)
        .trailing_icon(DisclosureGlyph::menu_button())
        .popup(PopupKind::Menu)
        .enabled(commands::resolve(ui.ctx(), "shape.insert").enabled)
        .show(ui);
    Menu::new(Word::plain(tl!("Shapes"))).opened_by(&shapes.response, Trigger::Click).show(ui, |ui, cx| {
        if let Some(preset) = shapes_gallery(ui, cx) {
            let _ = app.run("tool.set", json!({"kind": "shape", "preset": preset}));
        }
    });
    let last = app.last_fill.clone();
    SplitButton::<()>::command(
        CommandRef::with_params("shape.fill", json!({"color": last})),
        SplitMenu::Body(Box::new(|ui, cx| {
            if let Some(pick) = color_menu(app, ui, cx, SHAPE_FILL_KEY, Some(tl!("No Fill"))) {
                apply_fill(app, pick);
            }
        })),
    )
    .label(Word::plain(tl!("Shape Fill")))
    .arrow_label(crate::i18n::fmt(tl!("{name} options"), &[("name", tl!("Shape Fill"))]))
    .icon(Icon::ShapeFill.id())
    .icon_only()
    .show(ui);
    let last = app.last_outline.clone();
    SplitButton::<()>::command(
        CommandRef::with_params("shape.line", json!({"color": last})),
        SplitMenu::Body(Box::new(|ui, cx| outline_menu(app, ui, cx, SHAPE_OUTLINE_KEY))),
    )
    .label(Word::plain(tl!("Shape Outline")))
    .arrow_label(crate::i18n::fmt(tl!("{name} options"), &[("name", tl!("Shape Outline"))]))
    .icon(Icon::ShapeOutline.id())
    .icon_only()
    .show(ui);
    let effects = IconButton::new(Icon::ShapeEffects.id())
        .label(Word::plain(tl!("Shape Effects")))
        .popup(PopupKind::Menu)
        .popup_mark(PopupMark::Menu)
        .enabled(commands::resolve(ui.ctx(), "shape.fill").enabled)
        .show(ui);
    Menu::new(Word::plain(tl!("Shape Effects"))).opened_by(&effects.response, Trigger::Click).show(ui, |ui, cx| effects_menu(app, ui, cx));
    let styles = IconButton::new(Icon::QuickStyles.id())
        .label(Word::plain(tl!("Quick Styles")))
        .popup(PopupKind::Menu)
        .popup_mark(PopupMark::Menu)
        .enabled(commands::resolve(ui.ctx(), "shape.fill").enabled)
        .show(ui);
    Menu::new(Word::plain(tl!("Quick Styles"))).opened_by(&styles.response, Trigger::Click).show(ui, |ui, cx| quick_styles(app, ui, cx));
    let arrange = IconButton::new(Icon::Arrange.id())
        .label(Word::plain(tl!("Arrange")))
        .popup(PopupKind::Menu)
        .popup_mark(PopupMark::Menu)
        .enabled(commands::resolve(ui.ctx(), "shape.fill").enabled)
        .show(ui);
    Menu::new(Word::plain(tl!("Arrange"))).opened_by(&arrange.response, Trigger::Click).show(ui, |ui, cx| arrange_menu(app, ui, cx));
}

/// Opens the Home tab's groups in document-editing order.
pub(crate) fn home(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    // Answers are taken outside group bodies because those bodies also run for measurement.
    for (key, target) in [(HIGHLIGHT_KEY, TextColor::Highlight), (FONT_COLOR_KEY, TextColor::Font)] {
        if let Some(pick) = take_color_answer(app, key) {
            target.apply(app, pick);
        }
    }
    let state = fmt_state(app);
    row.group(RibbonGroup::new("home.clipboard", Word::plain(tl!("Clipboard")), Icon::Paste.id().into()).inline(), |ui| clipboard(app, ui));
    row.group(RibbonGroup::new("home.slides", Word::plain(tl!("Slides")), Icon::NewSlide.id().into()).inline(), |ui| slides(app, ui));
    row.group(RibbonGroup::new("home.font", Word::plain(tl!("Font")), Icon::Fonts.id().into()).inline(), |ui| font(app, ui, &state));
    row.group(RibbonGroup::new("home.paragraph", Word::plain(tl!("Paragraph")), Icon::AlignLeft.id().into()).inline(), |ui| paragraph(app, ui));
    if let Some(pick) = take_color_answer(app, SHAPE_FILL_KEY) {
        apply_fill(app, pick);
    }
    galleries::apply_line_answer(app, SHAPE_OUTLINE_KEY);
    row.group(RibbonGroup::new("home.drawing", Word::plain(tl!("Drawing")), Icon::Shapes.id().into()).inline(), |ui| drawing(app, ui));
    row.group(RibbonGroup::new("home.editing", Word::plain(tl!("Editing")), Icon::Search.id().into()).inline(), |ui| {
        Button::command("app.find").label(Word::plain(tl!("Find"))).icon(Icon::Search.id()).arrangement(Arrangement::Inline).show(ui);
        more_menu(ui, "Editing", |ui| {
            MenuItem::command("app.replace").label(Word::plain(tl!("Replace"))).show(ui);
            if MenuItem::new(Word::plain(tl!("Replace Fonts…"))).enabled(commands::resolve(ui.ctx(), "font.replace").enabled).show(ui).ran {
                app.open_dialog("replaceFonts", json!({}));
            }
            MenuItem::command(CommandRef::with_params("view.pane", json!({"pane": "selection"})))
                .label(crate::i18n::t_flat("Selection Pane"))
                .show(ui);
        });
    });
    row.group(RibbonGroup::new("home.designer", Word::plain(tl!("Design Ideas")), Icon::DesignIdeas.id().into()).inline(), |ui| {
        Button::command(CommandRef::with_params("view.pane", json!({"pane": "designer"})))
            .label(Word::plain(tl!("Design Ideas")))
            .icon(Icon::DesignIdeas.id())
            .arrangement(Arrangement::Inline)
            .show(ui);
    });
}
