//! JSON admin API for [`toggles`].
//!
//! ```
//! use toggles::Toggles;
//! use toggles_admin::{Admin, Auth};
//!
//! let toggles = Toggles::default();
//! let app = Admin::new(toggles, Auth::Bearer("secret".to_owned())).router();
//! # let _ = app;
//! ```
//!
//! Mount the router on any axum app. Every route answers JSON and needs
//! `Authorization: Bearer <token>`, unless the host chose [`Auth::Open`] on
//! purpose.
//!
//! | Method | Path | Answer |
//! |---|---|---|
//! | GET | `/toggles` | every flag with its gates |
//! | GET | `/toggles/{flag}` | one flag with its gates |
//! | PUT | `/toggles/{flag}` | replace every gate of one flag |
//! | DELETE | `/toggles/{flag}` | remove one flag |
//!
//! An unknown flag answers `404 {"error":"unknown flag"}`. A bad percentage
//! answers `422`. A missing or wrong token answers `401`.

mod auth;
mod routes;

use axum::Router;
use toggles::{Store, Toggles};

pub use auth::Auth;

/// The admin router over one set of flags.
///
/// The router is stateless once built, so it mounts beside any other axum
/// routes, including iron's.
pub struct Admin<S> {
    pub(crate) toggles: Toggles<S>,
    pub(crate) auth: Auth,
}

impl<S: Store + 'static> Admin<S> {
    /// Serve `toggles` behind `auth`.
    ///
    /// [`Auth::Open`] logs one warning here, at construction, so an open admin
    /// API is never an accident of the router.
    pub fn new(toggles: Toggles<S>, auth: Auth) -> Self {
        if matches!(auth, Auth::Open) {
            tracing::warn!("toggles-admin: Auth::Open serves every flag without a token");
        }

        Self { toggles, auth }
    }

    /// The admin routes, ready to mount on any axum app.
    pub fn router(self) -> Router {
        routes::router(self)
    }
}
