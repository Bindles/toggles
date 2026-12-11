//! iron adapter for [`toggles`].
//!
//! iron's `Application` keeps fixed fields and has no extension map, so the
//! adapter holds one process-wide flag source. Install it once at startup:
//!
//! ```ignore
//! use toggles::Toggles;
//!
//! toggles_iron::install(Toggles::default()).unwrap();
//! ```
//!
//! The actor comes from the request's session: [`actor`] awaits
//! `Context::current_user` and uses the user id. An anonymous request has no
//! actor, so a percentage gate does not apply to it.

use std::sync::{Arc, OnceLock};

use toggles::{FlagSource, Store, Toggles};

/// Why an install failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallError {
    /// Another `Toggles` handle is already installed in this process.
    AlreadyInstalled,
}

impl std::fmt::Display for InstallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyInstalled => write!(f, "a toggles source is already installed"),
        }
    }
}

impl std::error::Error for InstallError {}

static SOURCE: OnceLock<Arc<dyn FlagSource>> = OnceLock::new();

/// Install `toggles` as the flag source for this process.
///
/// The second call returns [`InstallError::AlreadyInstalled`]; the first wins.
pub fn install<S: Store + 'static>(toggles: Toggles<S>) -> Result<(), InstallError> {
    SOURCE
        .set(Arc::new(toggles))
        .map_err(|_| InstallError::AlreadyInstalled)
}

/// The installed flag source, if one exists.
pub fn source() -> Option<&'static dyn FlagSource> {
    SOURCE.get().map(|source| source.as_ref())
}

/// Is `flag` on for the user of this request?
///
/// No installed source means `false`, so a missing install hides features
/// instead of showing them.
pub async fn enabled(ctx: &iron::controller::Context, flag: &str) -> Result<bool, toggles::Error> {
    let Some(source) = source() else {
        return Ok(false);
    };

    source.enabled(flag, actor(ctx).await.as_deref()).await
}

/// The id of the request's user, or `None` for an anonymous request.
///
/// A failed session lookup counts as anonymous: the flag is still checked
/// against the boolean gate, and no percentage gate applies.
pub async fn actor(ctx: &iron::controller::Context) -> Option<String> {
    ctx.current_user()
        .await
        .ok()
        .flatten()
        .map(|user| user.id.to_string())
}

/// Mount the JSON admin router on an iron application.
///
/// The router is a plain axum router, so iron serves it beside its own routes.
pub fn mount_admin<S: Store + 'static>(
    app: &mut iron::Application,
    admin: toggles_admin::Admin<S>,
) {
    app.mount(admin.router());
}
