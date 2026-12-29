//! Connecting with an app password: Koofr, another WebDAV service, or Nextcloud without its
//! browser sign-in.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, AnyView, ClassAttribute, ElementChild, Get, IntoAny, IntoView, OnAttribute, Signal,
    component, view,
};
use wa_api::RemoteKind;

use super::attempt::AttemptError;
use super::choose::{BackToList, Entry, forget_on_leaving};
use crate::components::{Button, ButtonStyle, FieldKind, TextField};
use crate::state::connecting::{ADDRESS, PASSWORD, USER};
use crate::state::{use_app, use_connecting};

/// The id of the form's error (one connect form shows at a time).
pub const ERROR: &str = "wa-connect-error";

/// The address (not for Koofr), user name and app password of `service`, and Connect.
#[component]
pub fn WebDavForm(
    /// Nextcloud, Koofr or another WebDAV service.
    service: RemoteKind,
    /// How the writer came here.
    way: Entry,
) -> impl IntoView {
    let app = use_app();
    let connecting = use_connecting();
    let busy = connecting.attempt.busy;
    forget_on_leaving();
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        connecting.connect(app, service);
    };
    let other_way = (service == RemoteKind::Nextcloud).then(|| {
        let browser = move |_| connecting.use_password(false);
        view! {
            <Button variant=ButtonStyle::Text on:click=browser attr:disabled=move || busy.get()>
                "Sign in with the browser instead"
            </Button>
        }
    });
    view! {
        <form class="wa-connect__form" on:submit=submit>
            {steps(service)}
            {fields(service, way.focuses())}
            <AttemptError attempt=connecting.attempt id=ERROR />
            <div class="wa-connect__actions">
                <Button submit=true attr:disabled=move || busy.get()>
                    {move || if busy.get() { "Connecting…" } else { "Connect" }}
                </Button>
                {way.has_back().then(|| view! { <BackToList /> })}
            </div>
            {other_way}
        </form>
    }
}

/// The fields `service` needs; the first takes the focus with `autofocus`.
fn fields(service: RemoteKind, autofocus: bool) -> impl IntoView {
    let connecting = use_connecting();
    let refused = Signal::derive(move || connecting.refused.get());
    let described =
        Signal::derive(move || connecting.attempt.error.get().map(|_why| ERROR.to_owned()));
    let address = address_label(service);
    let first = address.is_none();
    view! {
        {address.map(|label| view! {
            <TextField label=label value=connecting.address kind=FieldKind::Exact autocomplete="off"
                autofocus=autofocus class=ADDRESS error=refused described_by=described />
        })}
        <TextField label=user_label(service) value=connecting.user kind=FieldKind::Exact autocomplete="off"
            autofocus=autofocus && first class=USER error=refused described_by=described />
        <TextField label="App password" value=connecting.password kind=FieldKind::Password autocomplete="off"
            class=PASSWORD error=refused described_by=described />
    }
}

/// The label of the address field; Koofr has one address, which the app knows.
pub const fn address_label(service: RemoteKind) -> Option<&'static str> {
    match service {
        RemoteKind::Nextcloud => Some("Address of your Nextcloud"),
        RemoteKind::WebDav => Some("Address"),
        RemoteKind::Koofr | RemoteKind::Dropbox | RemoteKind::Folder | RemoteKind::None => None,
    }
}

/// The label of the user name field.
pub const fn user_label(service: RemoteKind) -> &'static str {
    match service {
        RemoteKind::Koofr => "E-mail of your Koofr account",
        RemoteKind::Nextcloud
        | RemoteKind::WebDav
        | RemoteKind::Dropbox
        | RemoteKind::Folder
        | RemoteKind::None => "User name",
    }
}

/// Where to make the app password.
fn steps(service: RemoteKind) -> AnyView {
    match service {
        RemoteKind::Koofr => view! {
            <ol class="wa-steps">
                <li>"In Koofr on the web, open "<strong>"Preferences"</strong>", then "<strong>"Password"</strong>"."</li>
                <li>"Under "<strong>"App passwords"</strong>", make one named “Writer Aid”."</li>
                <li>"Copy it and paste it here. Not the password you sign in with."</li>
            </ol>
        }
        .into_any(),
        RemoteKind::Nextcloud => view! {
            <ol class="wa-steps">
                <li>"In Nextcloud on the web, open "<strong>"Settings"</strong>", then "<strong>"Security"</strong>"."</li>
                <li>"Under "<strong>"Devices & sessions"</strong>", make an app password named “Writer Aid”."</li>
                <li>"Copy the user name and the app password it shows, and paste them here."</li>
            </ol>
        }
        .into_any(),
        RemoteKind::WebDav => view! {
            <p class="wa-connect__text">
                "Look in the settings or the help of your service for its WebDAV address. If it can make an app password, use one here, not the password you sign in with."
            </p>
        }
        .into_any(),
        RemoteKind::Dropbox | RemoteKind::Folder | RemoteKind::None => ().into_any(),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::RemoteKind;

    use super::{address_label, user_label};

    #[test]
    fn only_koofr_needs_no_address() {
        assert_eq!(address_label(RemoteKind::Koofr), None);
        assert!(user_label(RemoteKind::Koofr).contains("E-mail"));
        for service in [RemoteKind::Nextcloud, RemoteKind::WebDav] {
            assert!(address_label(service).is_some(), "{service:?}");
            assert_eq!(user_label(service), "User name", "{service:?}");
        }
    }
}
