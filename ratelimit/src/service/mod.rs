//! This service accepts one `remote_address` descriptor in the `ingress` domain.
//! The first request from each IP starts a three-second cooldown.

use std::net::IpAddr;

use envoy_types::pb::envoy::service::ratelimit::v3::{
    RateLimitRequest, RateLimitResponse,
    rate_limit_response::{Code, DescriptorStatus},
    rate_limit_service_server::RateLimitService,
};
use redis::aio::ConnectionManager;
use tonic::{Request, Response, Status};

const DOMAIN: &str = "ingress";
const COOLDOWN_SECONDS: u64 = 3;

pub struct IpRateLimiter {
    redis: ConnectionManager,
}

impl IpRateLimiter {
    pub fn new(redis: ConnectionManager) -> Self {
        Self { redis }
    }
}

#[tonic::async_trait]
impl RateLimitService for IpRateLimiter {
    async fn should_rate_limit(
        &self,
        request: Request<RateLimitRequest>,
    ) -> Result<Response<RateLimitResponse>, Status> {
        let ip = client_ip(request.get_ref())?;
        let key = format!("ratelimit:{DOMAIN}:{ip}");
        let mut redis = self.redis.clone(); // Shares the existing connection.

        // SET key 1 NX EX 3: create the key only if absent, with its expiry.
        // Redis returns OK (true) on creation, or nil (false) without extending it.
        let admitted: bool = redis::cmd("SET")
            .arg(key)
            .arg(1)
            .arg("NX")
            .arg("EX")
            .arg(COOLDOWN_SECONDS)
            .query_async(&mut redis)
            .await
            .map_err(|_| Status::unavailable("rate-limit storage unavailable"))?;

        let code = if admitted { Code::Ok } else { Code::OverLimit };

        Ok(Response::new(decision_response(code)))
    }
}

fn decision_response(code: Code) -> RateLimitResponse {
    // We received one descriptor, so its status is also the overall decision.
    let mut status = DescriptorStatus::default();
    status.set_code(code);

    let mut response = RateLimitResponse::default();
    response.set_overall_code(code);
    response.statuses.push(status);
    if code == Code::OverLimit {
        response.raw_body = b"TOO_MANY_REQUESTS".to_vec();
    }

    response
}

fn client_ip(request: &RateLimitRequest) -> Result<IpAddr, Status> {
    if request.domain != DOMAIN {
        return Err(Status::invalid_argument(
            "expected rate-limit domain 'ingress'",
        ));
    }
    let [descriptor] = request.descriptors.as_slice() else {
        return Err(Status::invalid_argument("expected one descriptor"));
    };

    // This policy counts one attempt. An unset request-level hits_addend (0)
    // means one hit in the v3 API; per-descriptor overrides are not supported.
    if request.hits_addend > 1
        || descriptor.hits_addend.is_some()
        || descriptor.limit.is_some()
        || descriptor.is_negative_hits
    {
        return Err(Status::invalid_argument(
            "only one hit without overrides is supported",
        ));
    }

    let [entry] = descriptor.entries.as_slice() else {
        return Err(Status::invalid_argument("expected one descriptor entry"));
    };
    if entry.key != "remote_address" {
        return Err(Status::invalid_argument("expected a remote_address entry"));
    }
    let ip: IpAddr = entry
        .value
        .parse()
        .map_err(|_| Status::invalid_argument("remote_address must be an IP address"))?;

    Ok(ip.to_canonical()) // An IPv4-mapped IPv6 address shares its IPv4 cooldown.
}

#[cfg(test)]
mod tests;
