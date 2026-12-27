//! Locks before the computer sleeps, on Linux with systemd-logind (WB-11, ADR 0034).
//!
//! Writer Aid holds a logind "delay" inhibitor, so sleep waits (5 seconds by default) until
//! the vault is locked. Other desktops offer this only through unsafe calls, which this
//! workspace forbids: they lock at wake (`timers.rs`), as Linux does without logind.

#[cfg(target_os = "linux")]
pub(super) use self::logind::watch;

/// Nothing to watch here.
#[cfg(not(target_os = "linux"))]
pub(super) const fn watch(_manager: &std::sync::Arc<crate::session::SessionManager>) {}

#[cfg(target_os = "linux")]
mod logind {
    use std::cell::RefCell;
    use std::sync::Arc;
    use std::thread;

    use gio::glib::{self, ToVariant as _};
    use gio::{BusType, Cancellable, DBusCallFlags, DBusConnection, DBusSignalFlags, UnixFDList};

    use crate::session::{SessionManager, sleep};

    const NAME: &str = "org.freedesktop.login1";
    const PATH: &str = "/org/freedesktop/login1";
    const MANAGER: &str = "org.freedesktop.login1.Manager";
    /// How long logind may take to answer, in milliseconds.
    const ANSWER_MS: i32 = 5_000;

    /// Starts the thread that hears logind. Without a system bus or logind it ends, and the
    /// vault locks at wake only.
    pub(in crate::shell) fn watch(manager: &Arc<SessionManager>) {
        let manager = Arc::clone(manager);
        let started = thread::Builder::new()
            .name("wa-suspend".to_owned())
            .spawn(move || {
                if let Err(err) = listen(manager) {
                    log::info!("no warning before sleep, locking at wake instead: {err}");
                }
            });
        if let Err(err) = started {
            log::error!("a background thread could not start: {err}");
        }
    }

    /// Hears `PrepareForSleep` on this thread for as long as the app runs.
    fn listen(manager: Arc<SessionManager>) -> Result<(), glib::Error> {
        let context = glib::MainContext::new();
        let heard = context.with_thread_default(|| {
            let bus = gio::bus_get_sync(BusType::System, None::<&Cancellable>)?;
            bus.set_exit_on_close(false);
            let held = RefCell::new(Some(delay(&bus)?));
            bus.signal_subscribe(
                Some(NAME),
                Some(MANAGER),
                Some("PrepareForSleep"),
                Some(PATH),
                None,
                DBusSignalFlags::NONE,
                move |bus, _sender, _path, _interface, _signal, value| {
                    if value.get::<(bool,)>() == Some((true,)) {
                        log::info!("the computer goes to sleep: locking");
                        sleep::lock_for_sleep(&manager, sleep::GRACE);
                        held.replace(None);
                    } else {
                        held.replace(delay_again(bus));
                    }
                },
            );
            glib::MainLoop::new(Some(&context), false).run();
            Ok(())
        });
        heard.unwrap_or_else(|_busy| Ok(()))
    }

    /// A "delay" inhibitor: sleep waits until the returned list, which owns it, is dropped.
    fn delay(bus: &DBusConnection) -> Result<UnixFDList, glib::Error> {
        let why = ("sleep", "Writer Aid", "Lock the vault first", "delay");
        let (_handle, held) = bus.call_with_unix_fd_list_sync(
            Some(NAME),
            PATH,
            MANAGER,
            "Inhibit",
            Some(&why.to_variant()),
            None,
            DBusCallFlags::NONE,
            ANSWER_MS,
            None::<&UnixFDList>,
            None::<&Cancellable>,
        )?;
        Ok(held)
    }

    /// The inhibitor for the next sleep, after a wake.
    fn delay_again(bus: &DBusConnection) -> Option<UnixFDList> {
        delay(bus)
            .map_err(|err| log::warn!("the next sleep will not wait for the lock: {err}"))
            .ok()
    }
}
