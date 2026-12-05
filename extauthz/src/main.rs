use std::env;
use tonic::{transport::Server, Request, Response, Status};

use envoy_types::ext_authz::v3::pb::{
    Authorization, AuthorizationServer, CheckRequest, CheckResponse, HeaderAppendAction,
    HttpStatusCode,
};
use envoy_types::ext_authz::v3::{
    CheckRequestExt, CheckResponseExt, DeniedHttpResponseBuilder, OkHttpResponseBuilder,
};

struct DemoAuthorization;

#[tonic::async_trait]
impl Authorization for DemoAuthorization {
    async fn check(
        &self,
        request: Request<CheckRequest>,
    ) -> Result<Response<CheckResponse>, Status> {
        let request = request.get_ref();
        let headers = request
            .get_client_headers()
            .ok_or_else(|| Status::invalid_argument("missing HTTP request attributes"))?;

        let client_address = request.get_client_address().map_or("-", String::as_str);
        let path = headers
            .get(":path")
            .and_then(|target| target.split('?').next()) // Omit the query string from the log.
            .unwrap_or("-");
        println!("check: client_address={client_address:?} path={path:?}");

        // A fixed bearer token stands in for credential verification in this example.
        let decision = match headers.get("authorization").map(String::as_str) {
            Some("Bearer valid-token") => allowed(),
            Some(_) => denied("authorization token is not valid"),
            None => denied("authorization header not available"),
        };

        // Both allow and deny are successful Check RPCs.
        Ok(Response::new(decision))
    }
}

fn allowed() -> CheckResponse {
    let mut upstream = OkHttpResponseBuilder::new();
    upstream
        .add_header(
            "x-client-id",
            "demo-client",
            Some(HeaderAppendAction::OverwriteIfExistsOrAdd),
            false,
        )
        .set_query_parameter("auth_source", "ext_authz");

    let mut response = CheckResponse::with_status(Status::ok("request is valid"));
    response.set_http_response(upstream);
    response
}

fn denied(reason: &str) -> CheckResponse {
    let mut downstream = DeniedHttpResponseBuilder::new();
    downstream
        .set_http_status(HttpStatusCode::Forbidden)
        .add_header("downstream-header", "downstream-header-value", None, false)
        .set_body("FORBIDDEN");

    let mut response = CheckResponse::with_status(Status::unauthenticated(reason));
    response.set_http_response(downstream);
    response
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server_port = env::var("SERVER_PORT").expect("SERVER_PORT must be set");
    let addr = format!("0.0.0.0:{server_port}").parse()?;

    println!("AuthorizationServer listening on {addr}");

    Server::builder()
        .add_service(AuthorizationServer::new(DemoAuthorization))
        .serve(addr)
        .await?;

    Ok(())
}
