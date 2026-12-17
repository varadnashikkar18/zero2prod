use actix_web::{web, App, HttpServer};
use crate::routes::{health_check, subscribe};
use tracing_actix_web::TracingLogger;
use sqlx::PgPool;

// Start with a random port (used by tests)
pub fn run(pool: PgPool) -> std::io::Result<(actix_web::dev::Server, u16)> {
    run_with_port(0, pool)
}

// Start with a specified port
pub fn run_with_port(
    port: u16,
    pool: PgPool,
) -> std::io::Result<(actix_web::dev::Server, u16)> {
    run_with_host_and_port("0.0.0.0".to_string(), port, pool)
}

// Start with a specified host and port
pub fn run_with_host_and_port(
    host: String,
    port: u16,
    pool: PgPool,
) -> std::io::Result<(actix_web::dev::Server, u16)> {

    let connection = web::Data::new(pool);

    let server = HttpServer::new(move || {
        App::new()
            .wrap(TracingLogger::default())
            .route("/health_check", web::get().to(health_check))
            .route("/subscriptions", web::post().to(subscribe))
            .app_data(connection.clone())
    })
    .bind((host.as_str(), port))?;

    let actual_port = server.addrs()[0].port();
    let servers = server.run();

    Ok((servers, actual_port))
}