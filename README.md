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

<details>
<summary>Request Flow Diagram</summary>

```mermaid
sequenceDiagram
    participant C as Client
    participant E as Envoy
    participant R as ratelimit
    participant D as Redis
    participant A as extauthz
    participant N as Nginx

    C->>E: HTTP request
    E->>R: ShouldRateLimit (gRPC, remote_address)
    R->>D: Set a 3-second cooldown for this IP if absent
    D-->>R: Key created or already present
    alt Cooldown already active
        R-->>E: OVER_LIMIT
        E-->>C: 429 TOO_MANY_REQUESTS
    else New cooldown started
        R-->>E: OK
        E->>A: Check (gRPC)
        alt Missing or invalid token
            A-->>E: Deny
            E-->>C: 403 FORBIDDEN
        else Valid token
            A-->>E: Allow with header and query updates
            E->>N: Forward HTTP request
            N-->>E: 200 OK
            E-->>C: 200 OK
        end
    end
```

</details>

## Run the Example

To run the example, install [Docker with Compose](https://docs.docker.com/get-docker/). Run the
following commands from the repository root.

### Set Up the Environment Variables

Copy [`.env.template`](.env.template) to `.env` to use the example settings with Docker Compose:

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
