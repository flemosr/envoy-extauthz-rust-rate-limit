# Envoy External Authorization Server (ext_authz) and gRPC Rate Limiter in Rust

This example extends [envoy-extauthz-rust](https://github.com/flemosr/envoy-extauthz-rust) with a
Redis-backed [gRPC rate limiter](ratelimit/src/service/mod.rs) written in Rust using
[`envoy-types`](https://crates.io/crates/envoy-types).

A gRPC rate limiter can be useful when several Envoy instances need to share a limit, or when you
want a rule that Envoy’s built-in filters don’t support. For a simple per-proxy limit, Envoy’s
local rate-limit filter is usually a better fit.

Here, we create an `envoy` service mapped to a host port, and connected through internal Docker
networks to `extauthz`  and `ratelimit` services, and to a `nginx` service that serves plain text.
Envoy is configured to check the rate limit before authorization. Once a request is admitted,
retries from the same peer IP get HTTP 429 for three seconds without reaching `extauthz` or Nginx.

## Run the Example

To run the example, install [Docker with Compose](https://docs.docker.com/get-docker/). Run the
following commands from the repository root.

### Setup Expected Environment Variables

The [`.env.template`](.env.template) file contains the example settings:

```env
DOCKER_REGISTRY=playground.local

# Optional: omit or leave empty for debug; any nonempty value builds both Rust services in release mode
RELEASE_BUILD=""

REDIS_PASSWORD=password

REDIS_PORT=8080

RATE_LIMIT_PORT=50052

EXT_AUTHZ_PORT=50051

NGINX_SERVER_PORT=8080

NGINX_SERVER_NAME=localhost

ENVOY_SERVER_PORT=10000

ENVOY_ADMIN_PORT=9901

# Port on localhost where the requests should be directed to
ENVOY_EXTERNAL_PORT=3000

```

Create a `.env` file in the repo directory with the values above.

```console
$ cp .env.template .env
```

### Run the services

Build and start Envoy and its dependencies:

```sh
docker compose up -d --build envoy
docker compose ps
```

Expect five running services: `envoy`, `extauthz`, `nginx`, `ratelimit`, and `redis`. With the
template settings, host port `3000` maps to Envoy’s HTTP listener on port `10000`.

### Send Requests to Envoy

If a request passes the rate limit check and has an `Authorization: Bearer valid-token` header,
`extauthz` lets it through to Nginx:

```console
$ curl http://localhost:3000/ -H 'Authorization: Bearer valid-token'
DATA FROM NGINX SERVER
```

If you try again from the same IP within three seconds, `ratelimit` blocks the request whether or
not you send a valid token:

```console
$ curl http://localhost:3000/ -H 'Authorization: Bearer valid-token'
TOO_MANY_REQUESTS
$ curl http://localhost:3000/
TOO_MANY_REQUESTS
```

Once the cooldown expires, a valid request reaches Nginx again and returns HTTP 200:

```console
$ curl http://localhost:3000/ -H 'Authorization: Bearer valid-token'
DATA FROM NGINX SERVER
```

If a request passes the rate limit check but the `Authorization` header is missing or invalid,
`extauthz` returns `FORBIDDEN`:

```console
$ curl http://localhost:3000/
FORBIDDEN
```

### Check Nginx Logs

Check that the `x-client-id: demo-client` header and `auth_source=ext_authz` query parameter set by
the `extauthz` service reached `nginx`.

```console
$ docker compose logs nginx
```

The valid request log should be similar to:

```log
extauthz-ratelimit.nginx     | 172.27.0.3 - - [07/Dec/2026:13:40:27 +0000] "GET /?auth_source=ext_authz HTTP/1.1" 200 22 "-" "curl/8.7.1" "172.23.0.1" "demo-client"
```

## License

This project is licensed under the [MIT License](LICENSE).

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in
this project by you, shall be licensed as MIT, without any additional terms or conditions.
