FROM rust:1.100.1-slim-trixie AS builder

WORKDIR /usr/src

# Create blank project, copy cargo files and make a dummy build to download deps
RUN cargo new app

WORKDIR /usr/src/app

COPY Cargo.toml ./

RUN cargo build

RUN rm ./src/*

RUN rm -rf ./target

# Copy actual src files and build the app
COPY src ./src/

ARG RELEASE_BUILD

# If $RELEASE_BUILD is set, set BUILD_FLAG as '--release', or leave it empty
ENV BUILD_FLAG=${RELEASE_BUILD:+"--release"}

RUN cargo build $BUILD_FLAG

# Create runtime image

FROM debian:trixie-slim AS runtime

ARG RELEASE_BUILD

# If $RELEASE_BUILD is set, set TARGET_FOLDER as 'release', or set it as 'debug'
ENV TARGET_FOLDER=${RELEASE_BUILD:+release}
ENV TARGET_FOLDER=${TARGET_FOLDER:-debug}

COPY --from=builder /usr/src/app/target/$TARGET_FOLDER/ratelimit /usr/local/bin/ratelimit

# Provided by docker-compose.yaml
ARG SERVER_PORT

EXPOSE $SERVER_PORT

CMD ["/usr/local/bin/ratelimit"]
