use std::env;

use envoy_types::pb::envoy::service::ratelimit::v3::rate_limit_service_server::RateLimitServiceServer;
use redis::{IntoConnectionInfo, RedisConnectionInfo};
use tonic::transport::Server;

mod service;
use service::IpRateLimiter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Connecting to cache...");

    let redis_host = env::var("REDIS_HOST").expect("REDIS_HOST must be set");
    let redis_password = env::var("REDIS_PASSWORD").expect("REDIS_PASSWORD must be set");

    let connection = format!("redis://{redis_host}/")
        .into_connection_info()?
        .set_redis_settings(RedisConnectionInfo::default().set_password(redis_password));
    let redis = redis::Client::open(connection)?
        .get_connection_manager()
        .await?;

    println!("Connected.");

    let server_port = env::var("SERVER_PORT").expect("SERVER_PORT must be set");
    let addr = format!("0.0.0.0:{server_port}").parse()?;

    let limiter = IpRateLimiter::new(redis);

    println!("RateLimitService listening on {addr}");

    Server::builder()
        .add_service(RateLimitServiceServer::new(limiter))
        .serve(addr)
        .await?;

    Ok(())
}
