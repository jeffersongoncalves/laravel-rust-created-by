//! Track which user created, updated, deleted or restored a model in Laravel for Rust.
//!
//! [`Blame`] (appended to the `web` group by [`CreatedByServiceProvider`]) remembers the
//! logged-in user's id for the rest of the request. Model hooks read it with [`actor`] or
//! [`stamp`]. Jobs, commands and tests set it with [`acting_as`]. [`BlameColumns`] adds the
//! nullable columns to a migration.

use std::future::Future;
use std::marker::PhantomData;

use laravel::auth::Authenticatable;
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::db::IntoExpr;
use laravel::db::schema::Blueprint;
use laravel::foundation::ServiceProvider;
use laravel::http::{Middleware, Next, Request, Response};
use laravel::model::{Column, Draft};
use serde::de::DeserializeOwned;
use serde_json::Value;

tokio::task_local! {
    static ACTOR: Option<Value>;
}

/// The current actor's id (`None` for a guest, or outside [`Blame`] / [`acting_as`]).
#[must_use]
pub fn actor<T: DeserializeOwned>() -> Option<T> {
    ACTOR
        .try_with(|actor| actor.clone())
        .ok()
        .flatten()
        .and_then(|id| serde_json::from_value(id).ok())
}

/// Run `future` with `id` as the actor (jobs, commands, tests). `None` = nobody.
pub async fn acting_as<F: Future>(id: Option<impl serde::Serialize>, future: F) -> F::Output {
    let id = id.and_then(|id| serde_json::to_value(id).ok());
    ACTOR.scope(id, future).await
}

/// Set `column` to the current actor, in a `creating` hook.
pub fn stamp<M, T>(draft: &mut Draft<M>, column: Column<M, Option<T>>)
where
    T: DeserializeOwned,
    Option<T>: IntoExpr + Clone + Send + Sync + 'static,
{
    draft.set(column, actor::<T>());
}

/// Nullable blame columns for a migration: `table.created_by();`.
pub trait BlameColumns {
    fn created_by(&mut self);
    fn updated_by(&mut self);
    fn deleted_by(&mut self);
    fn restored_by(&mut self);
    fn restored_at(&mut self);
}

impl BlameColumns for Blueprint {
    fn created_by(&mut self) {
        self.foreign_id("created_by").nullable();
    }
    fn updated_by(&mut self) {
        self.foreign_id("updated_by").nullable();
    }
    fn deleted_by(&mut self) {
        self.foreign_id("deleted_by").nullable();
    }
    fn restored_by(&mut self) {
        self.foreign_id("restored_by").nullable();
    }
    fn restored_at(&mut self) {
        self.timestamp("restored_at").nullable();
    }
}

/// Remembers the logged-in `U`'s id for the rest of the request.
pub struct Blame<U>(PhantomData<fn() -> U>);

impl<U> Blame<U> {
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U> Default for Blame<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U> Clone for Blame<U> {
    fn clone(&self) -> Self {
        Self::new()
    }
}

impl<U: Authenticatable> Middleware for Blame<U> {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        let id = request.user::<U>().await?.map(|user| user.auth_id());
        Ok(acting_as(id, next.run(request)).await)
    }
}

/// Appends [`Blame`] for the app's user type to the `web` group.
pub struct CreatedByServiceProvider<U>(PhantomData<fn() -> U>);

impl<U> CreatedByServiceProvider<U> {
    #[must_use]
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<U> Default for CreatedByServiceProvider<U> {
    fn default() -> Self {
        Self::new()
    }
}

impl<U: Authenticatable> ServiceProvider for CreatedByServiceProvider<U> {
    fn config(&self, _config: &mut Config, _env: &Env) {}

    fn register(&self, app: &mut Registrar) {
        app.middleware().web(|web| {
            web.append(Blame::<U>::new());
        });
    }
}
