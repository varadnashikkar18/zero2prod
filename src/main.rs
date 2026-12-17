use secrecy::ExposeSecret;
use sqlx::PgPool;
use zero2prod::telemetry::{get_subscriber, init_subscriber};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // Initialize tracing
    let subscriber = get_subscriber("zero2prod".into(), "info".into());

    init_subscriber(subscriber);

    let settings =
        zero2prod::configuration::get_configuration().expect("failed to read the configuration");

    // Establish a connection with PostgreSQL
    let connection = PgPool::connect_lazy(&settings.database.connection_string().expose_secret())
        .expect("failed to connect to Postgres pool");

    // Pass the connection to the application
    let (server, port) = zero2prod::startup::run_with_host_and_port(
        settings.application.host,
        settings.application.port,
        connection,
    )?;

    println!("Server running on http://0.0.0.0:{}", port);

    server.await
}
