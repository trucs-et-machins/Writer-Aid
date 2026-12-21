//! The DOCX side of the manuscript dialog: the writer's details, kept on this device, and Save.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set,
    WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{CompileManuscript, SaveManuscript};
use wa_domain::{
    LooseEndKind, ManuscriptFont, ManuscriptStyle, PageId, loose_ends, manuscript_file_name,
};

use crate::components::{Button, ButtonStyle, FieldKind, Icon, Segmented, Switch, TextField};
use crate::state::{AppState, use_app};

/// The fields, filled from this device's settings.
#[derive(Clone, Copy, Debug)]
struct Fields {
    name: RwSignal<String>,
    contact: RwSignal<String>,
    byline: RwSignal<String>,
    font: RwSignal<ManuscriptFont>,
    underline: RwSignal<bool>,
}

impl Fields {
    fn new(saved: ManuscriptStyle) -> Self {
        Self {
            name: RwSignal::new(saved.name),
            contact: RwSignal::new(saved.contact),
            byline: RwSignal::new(saved.byline),
            font: RwSignal::new(saved.font),
            underline: RwSignal::new(saved.underline_italics),
        }
    }

    fn style(self) -> ManuscriptStyle {
        ManuscriptStyle {
            name: self.name.get_untracked().trim().to_owned(),
            contact: self.contact.get_untracked().trim().to_owned(),
            byline: self.byline.get_untracked().trim().to_owned(),
            font: self.font.get_untracked(),
            underline_italics: self.underline.get_untracked(),
        }
    }
}

/// Name, contact, byline, font and italics; Save asks where to put the file.
#[component]
pub fn DocxForm(
    /// The book, part or chapter to save.
    root: RwSignal<Option<PageId>>,
    /// The dialog, closed on Save or Cancel.
    open: RwSignal<bool>,
) -> impl IntoView {
    let app = use_app();
    let fields = Fields::new(app.settings.with_untracked(|s| s.manuscript.clone()));
    let tks = RwSignal::new(0_usize);
    Effect::new(move |_| {
        if let Some(id) = root.get() {
            count_tks(app, id, tks);
        }
    });
    let on_save = move |_| {
        if let Some(id) = root.get_untracked() {
            open.set(false);
            save(app, id, fields.style());
        }
    };
    view! {
        <p class="wa-dialog__body">
            "12 pt, double-spaced, chapters on new pages, your details on the first page: the format agents and publishers expect."
        </p>
        <div class="wa-manuscript__fields">
            <TextField label="Your name" value=fields.name autocomplete="off" />
            <TextField label="Contact" value=fields.contact kind=FieldKind::Multiline support="Address, email, phone: one per line." />
            <TextField label="Byline (optional)" value=fields.byline support="The name under the title; your name when empty." />
        </div>
        <Look fields=fields />
        <p class="wa-dialog__body wa-manuscript__note">
            "Your name, contact and these choices are kept on this device only, in its settings file, which is not encrypted."
        </p>
        {move || (tks.get() > 0).then(|| view! {
            <p class="wa-dialog__body wa-backup__warning">
                <Icon name="edit_note" />
                <span>{tk_warning(tks.get())}</span>
            </p>
        })}
        <p class="wa-dialog__body wa-backup__warning">
            <Icon name="visibility" />
            <span>"The .docx file is not encrypted: anyone who can open it can read it."</span>
        </p>
        <div class="wa-dialog__actions">
            <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
            <Button variant=ButtonStyle::Text on:click=on_save>"Save…"</Button>
        </div>
    }
}

/// The typeface and the italics switch.
#[component]
fn Look(fields: Fields) -> impl IntoView {
    let fonts = vec![
        (ManuscriptFont::Times, "Times New Roman"),
        (ManuscriptFont::Courier, "Courier New"),
    ];
    let underline = fields.underline;
    view! {
        <div class="wa-manuscript__format">
            <Segmented label="Typeface" options=fonts selected=fields.font on_select=move |chosen| fields.font.set(chosen) />
        </div>
        <label class="wa-manuscript__switch">
            <span>"Underline instead of italics (the typewriter convention)"</span>
            <Switch checked=move || underline.get() on_toggle=move |on| underline.set(on) />
        </label>
    }
}

/// Counts the `TK`s left in the manuscript under `root` into `tks`.
fn count_tks(app: AppState, root: PageId, tks: RwSignal<usize>) {
    spawn_local(async move {
        if let Ok(text) = app.call(&CompileManuscript { root }).await {
            let found = loose_ends(&text)
                .iter()
                .filter(|found| found.kind == LooseEndKind::Tk)
                .count();
            tks.set(found);
        }
    });
}

/// The warning for `count` placeholders left in the manuscript.
fn tk_warning(count: usize) -> String {
    if count == 1 {
        "This manuscript still has 1 TK placeholder; it's highlighted in the file.".to_owned()
    } else {
        format!(
            "This manuscript still has {count} TK placeholders; they're highlighted in the file."
        )
    }
}

/// Remembers the details on this device, then asks where to save and writes the file.
fn save(app: AppState, root: PageId, style: ManuscriptStyle) {
    app.edit_settings(|settings| settings.manuscript = style.clone());
    let title = app.titles.with_untracked(|titles| {
        titles
            .iter()
            .find(|entry| entry.id == root)
            .map(|entry| entry.title.clone())
    });
    let name = manuscript_file_name(&title.unwrap_or_default(), &style);
    spawn_local(async move {
        let call = SaveManuscript {
            root,
            style,
            path: String::new(),
            name,
        };
        match app.call(&call).await {
            Ok(()) => app
                .toasts
                .show("Manuscript saved as a .docx file, not encrypted."),
            Err(error) => app.toasts.error(&error),
        }
    });
}
