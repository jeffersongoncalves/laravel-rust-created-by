![Laravel Rust Created By](banners/laravel-rust-created-by.png)

# Laravel Rust Created By

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-created-by?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-created-by/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-created-by/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-created-by/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-created-by?style=flat-square)](LICENSE.md)

Tracks which user created, updated, deleted or restored a model in [Laravel for Rust](https://laravel.com/rust).

Rust port of [jeffersongoncalves/laravel-created-by](https://github.com/jeffersongoncalves/laravel-created-by).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## How it works

A package can't add hooks to your models, so the work is split:

- **This crate** knows *who* is acting. The `Blame` middleware stores the logged-in user's id for the rest of the request.
- **Your model hooks** decide *which column* gets that id. They call `stamp(..)` or `actor()`.

## Installation

```toml
[dependencies]
laravel-rust-created-by = { git = "https://github.com/jeffersongoncalves/laravel-rust-created-by" }
```

```rust
use laravel_rust_created_by::CreatedByServiceProvider;

.with_providers(|providers| {
    providers.add(CreatedByServiceProvider::<User>::new());
})
```

The provider appends `Blame<User>` to the `web` group. For other routes, attach `Blame::<User>::new()` yourself.

## Usage

To add the columns in a migration:

```rust
use laravel_rust_created_by::BlameColumns;

table.created_by();  // nullable foreign id
table.updated_by();
table.deleted_by();
table.restored_by();
table.restored_at(); // nullable timestamp
```

To fill them, use the model hooks:

```rust
use laravel::model::{Changes, Draft, Hooks, model};
use laravel_rust_created_by::{actor, stamp};

#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub title: String,
    pub created_by: Option<i64>,
    pub updated_by: Option<i64>,
}

impl Hooks for Post {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        stamp(draft, Post::created_by);
        stamp(draft, Post::updated_by);
        Ok(())
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        self.updated_by = actor();
        Ok(())
    }
}
```

To record who deleted or restored a soft-deleted model, set the column in the same `update!` that changes `deleted_at`:

```rust
update!(post {
    deleted_at: Some(Timestamp::now()),
    deleted_by: actor(),
}).await?;
```

Outside a request (jobs, commands, seeders, tests), there is no actor. Set one with `acting_as`:

```rust
acting_as(Some(user.id), async {
    create!(Post { title: "Imported" }).await
}).await?;
```

To query by actor, use a plain filter, for example `Post::query().filter(Post::created_by.eq(Some(id)))`. For relations, use a `belongs_to` on your model.

## Limits

- The actor lives in a task-local. Work started with `tokio::spawn` or `laravel::task::spawn` doesn't see it, so wrap that work in `acting_as`.
- Mass writes through a query (`Post::query().update()`) run no hooks, so they stamp nothing. Laravel behaves the same way.

## Differences from the PHP package

- Model hooks are written by the app, not added by traits.
- Column names are fixed. There is no `guard` option: `Blame<U>` reads the request's user for `U`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
