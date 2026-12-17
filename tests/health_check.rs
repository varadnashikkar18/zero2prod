use sqlx::{Executor, PgPool};
use std::sync::LazyLock;
use secrecy::ExposeSecret;
use uuid::Uuid;
use zero2prod::configuration::{DatabaseSettings, get_configuration};
use zero2prod::telemetry::{get_subscriber, init_subscriber};

pub struct TestApp {
    pub address: String,
    pub db_pool: PgPool,
}

pub async fn configure_database(config: &DatabaseSettings) -> PgPool {
    let maintenance_settings = DatabaseSettings {
        database_name: "postgres".to_string(),
        ..config.clone()
    };

    let maintenance_pool = PgPool::connect(&maintenance_settings.connection_string().expose_secret())
        .await
        .expect("Failed to connect to Postgres");

    // Create a new test database
    maintenance_pool
        .execute(format!("CREATE DATABASE \"{}\"", config.database_name).as_str())
        .await
        .expect("Failed to create database");

    // Connect to the newly created test database
    let test_pool = PgPool::connect(&config.connection_string().expose_secret())
        .await
        .expect("Failed to connect to test database");

    // Run migrations
    sqlx::migrate!("./migrations")
        .run(&test_pool)
        .await
        .expect("Failed to run migrations");

    test_pool
}

static TRACING: LazyLock<()> = LazyLock::new(|| {
    let subscriber = get_subscriber("test".into(), "debug".into());
    init_subscriber(subscriber);
});

async fn spawn_app() -> TestApp {
    LazyLock::force(&TRACING);
    //means because of this other test use the same subscriber which is global one instead of
    // creating new every time

    let mut settings = get_configuration().expect("Failed to read configuration");

    let database_name = format!("newsletter_test_{}", Uuid::new_v4());

    settings.database.database_name = database_name;

    let connection_pool = configure_database(&settings.database).await;

    let (server, port) =
        zero2prod::startup::run(connection_pool.clone()).expect("Failed to start server");

    tokio::spawn(server);

    TestApp {
        address: format!("http://127.0.0.1:{}", port),
        db_pool: connection_pool,
    }
}

#[tokio::test]
async fn health_check() {
    let app = spawn_app().await;
    let client = reqwest::Client::new();

    let response = client
        .get(format!("{}/health_check", app.address))
        .send()
        .await
        .expect("Failed to execute request.");

    assert_eq!(response.status(), 200);
}

#[tokio::test]
async fn postgres_connection_works() {
    let settings = get_configuration().expect("Failed to read configuration");

    let connection_string = settings.database.connection_string();

    PgPool::connect(&connection_string.expose_secret())
        .await
        .expect("Failed to connect to Postgres");
}

#[tokio::test]
async fn subscribe_returns_a_200_for_valid_form_data() {
    let app = spawn_app().await;
    let client = reqwest::Client::new();

    let body = "name=le%20guin&email=ursula_le_guin%40gmail.com";

    
    let response = client
        .post(format!("{}/subscriptions", app.address))
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(body)
        .send()
        .await
        .expect("Failed to execute request.");

    assert_eq!(200, response.status().as_u16());

    let saved = sqlx::query!("SELECT email, name FROM subscriptions")
        .fetch_one(&app.db_pool)
        .await
        .expect("Failed to fetch subscription details");

    assert_eq!(saved.email, "ursula_le_guin@gmail.com");
    assert_eq!(saved.name, "le guin");
}

#[tokio::test]
async fn subscribe_returns_a_400_when_data_is_missing() {
    let app = spawn_app().await;
    let client = reqwest::Client::new();

    let test_cases = vec![
        ("name=le%20guin", "missing the email"),
        ("email=ursula_le_guin%40gmail.com", "missing the name"),
        ("", "missing both name and email"),
    ];

    for (invalid_body, error_message) in test_cases {
        let response = client
            .post(format!("{}/subscriptions", app.address))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(invalid_body)
            .send()
            .await
            .expect("Failed to execute request.");

        assert_eq!(
            400,
            response.status().as_u16(),
            "The API did not fail with 400 Bad Request when the payload was {}.",
            error_message
        );
    }
}
