use std::{
    env,
    net::{Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use envoy_types::pb::envoy::extensions::common::ratelimit::v3::{
    RateLimitDescriptor, rate_limit_descriptor::Entry,
};

use super::*;

fn request(ip: &str) -> RateLimitRequest {
    let mut entry = Entry::default();
    entry.key = "remote_address".into();
    entry.value = ip.into();
    let mut descriptor = RateLimitDescriptor::default();
    descriptor.entries.push(entry);
    let mut request = RateLimitRequest::default();
    request.domain = "ingress".into();
    request.descriptors.push(descriptor);
    request
}

#[test]
fn rejects_an_invalid_remote_address() {
    let error = client_ip(&request("not-an-ip")).unwrap_err();
    assert_eq!(error.code(), tonic::Code::InvalidArgument);
}

async fn decide(service: &IpRateLimiter, ip: &str) -> Code {
    service
        .should_rate_limit(Request::new(request(ip)))
        .await
        .unwrap()
        .into_inner()
        .overall_code()
}

#[tokio::test]
#[ignore = "requires TEST_REDIS_URL pointing at a disposable Redis instance"]
async fn enforces_one_cooldown_per_ip() {
    let client = redis::Client::open(env::var("TEST_REDIS_URL").unwrap()).unwrap();
    let service = IpRateLimiter::new(client.get_connection_manager().await.unwrap());
    // Separate keys between test processes without deleting anything in Redis.
    let pid = std::process::id();
    let ip = Ipv4Addr::from(pid).to_string();
    let other_ip = Ipv6Addr::from(u128::from(pid)).to_string();

    let (a, b) = tokio::join!(decide(&service, &ip), decide(&service, &ip));
    assert!([a, b].contains(&Code::Ok));
    assert!([a, b].contains(&Code::OverLimit));
    assert_eq!(decide(&service, &other_ip).await, Code::Ok);

    // A retry two seconds in must not restart the three-second cooldown.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(decide(&service, &ip).await, Code::OverLimit);
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert_eq!(decide(&service, &ip).await, Code::Ok);
}
