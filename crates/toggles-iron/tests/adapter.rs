//! The process handle and one real iron route.
//!
//! One test binary installs once. A second install in the same process must
//! fail, so the install check and the route check share one test.

use iron::prelude::*;
use toggles::Toggles;
use toggles_iron::InstallError;

/// One controller for two routes. iron actions are trait methods, so `index`
/// asks for `beta` and `show` asks for a flag that was never enabled.
struct Flags {
    ctx: Context,
}

#[iron::controller]
impl Flags {
    async fn index(&mut self) -> Result<Response> {
        answer(&self.ctx, "beta").await
    }

    async fn show(&mut self) -> Result<Response> {
        answer(&self.ctx, "missing").await
    }
}

async fn answer(ctx: &Context, flag: &str) -> Result<Response> {
    let on = toggles_iron::enabled(ctx, flag)
        .await
        .map_err(|error| Error::internal(error.to_string()))?;

    Ok(Response::text(if on { "on" } else { "off" }))
}

#[tokio::test]
async fn the_handle_serves_an_iron_route() {
    let toggles = Toggles::default();
    toggles.enable("beta").await.unwrap();

    assert!(toggles_iron::install(toggles).is_ok());
    assert_eq!(
        toggles_iron::install(Toggles::default()),
        Err(InstallError::AlreadyInstalled)
    );

    let flags = toggles_iron::source().expect("a source is installed");
    assert!(flags.enabled("beta", None).await.unwrap());
    assert!(!flags.enabled("missing", None).await.unwrap());

    let mut app = Application::new("toggles-iron");
    app.get::<Flags>("/beta", "index");
    app.get::<Flags>("/missing", "show");

    let response = app.call(Request::get("/beta")).await;
    assert_eq!(response.status, Status::OK);
    assert_eq!(response.body_string(), "on");

    let response = app.call(Request::get("/missing")).await;
    assert_eq!(response.body_string(), "off");
}

#[tokio::test]
async fn mount_admin_serves_its_routes() {
    let mut app = Application::new("toggles-iron");
    let admin = toggles_admin::Admin::new(Toggles::default(), toggles_admin::Auth::Open);

    toggles_iron::mount_admin(&mut app, admin);

    let response = app.call(Request::get("/toggles")).await;
    assert_eq!(response.status, Status::OK);
    assert!(response.body_string().contains("flags"));
}
