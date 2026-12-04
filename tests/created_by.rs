use laravel::auth::{Authenticatable, RememberToken};
use laravel::config::Env;
use laravel::hash::PasswordHash;
use laravel::model::{self, Changes, Draft, Hooks, create, model, update};
use laravel::testing::prelude::*;
use laravel_rust_created_by::{BlameColumns, CreatedByServiceProvider, acting_as, actor, stamp};

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub email: String,
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
}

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

async fn store() -> laravel::Result<String> {
    let post = create!(Post {
        title: "From a form"
    })
    .await?;
    Ok(format!("{:?}", post.created_by))
}

fn app(db: &str) -> Application {
    Application::configure()
        .replace_env(Env::from_iter([
            ("APP_ENV", "testing"),
            (
                "APP_KEY",
                "base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
            ),
            ("SESSION_DRIVER", "memory"),
            ("DB_CONNECTION", "primary"),
            (
                "DATABASE_URL",
                &format!("sqlite://target/created-by-{db}.sqlite?mode=rwc"),
            ),
        ]))
        .with_providers(|providers| {
            providers.add(CreatedByServiceProvider::<User>::new());
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|route, _| {
            route.web(|route| {
                route.get("/store", store);
            });
        })
        .refresh_database()
        .create()
}

async fn tables(app: &Application) -> laravel::Result<User> {
    app.scope(async || {
        let connection = laravel::db::default_connection()?;
        connection
            .schema()
            .create("users", |table| {
                table.id();
                table.string("email");
                table.string("password").nullable();
                table.remember_token();
            })
            .await?;
        connection
            .schema()
            .create("posts", |table| {
                table.id();
                table.string("title");
                table.created_by();
                table.updated_by();
            })
            .await?;
        create!(User {
            email: "ada@acme.com"
        })
        .await
    })
    .await
}

#[tokio::test]
async fn hooks_stamp_the_actor() -> laravel::Result<()> {
    let app = app("hooks");
    tables(&app).await?;
    app.scope(async || {
        let mut post = acting_as(Some(7), async { create!(Post { title: "Hi" }).await }).await?;
        assert_eq!((post.created_by, post.updated_by), (Some(7), Some(7)));

        acting_as(Some(9), async { update!(post { title: "Edited" }).await }).await?;
        assert_eq!((post.created_by, post.updated_by), (Some(7), Some(9)));

        let anonymous = create!(Post { title: "Seeder" }).await?;
        assert_eq!(anonymous.created_by, None);
        assert_eq!(actor::<i64>(), None);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn the_middleware_blames_the_logged_in_user() -> laravel::Result<()> {
    let app = app("middleware");
    let ada = tables(&app).await?;

    let response = app.get("/store").acting_as(&ada).await;
    response.assert_ok();
    assert_eq!(response.text(), format!("Some({})", ada.id));

    let guest = app.get("/store").await;
    guest.assert_ok();
    assert_eq!(guest.text(), "None");
    Ok(())
}

#[test]
fn outside_any_scope_there_is_no_actor() {
    assert_eq!(actor::<i64>(), None);
}
