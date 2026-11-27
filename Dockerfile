# SPDX-License-Identifier: MIT
# Copyright (c) 2025 WU GUOHAI

# ============================================
# Stage 1: Build (static musl binary)
# ============================================
FROM rust:1-alpine AS builder

RUN apk add --no-cache musl-dev git

WORKDIR /src
COPY Cargo.toml Cargo.lock build.rs ./
COPY src ./src

ARG VERSION=dev
ARG BUILD_DATE=unknown
ENV IPCK_VERSION=${VERSION} \
    IPCK_UPDATE_TIME=${BUILD_DATE}
RUN cargo build --release --locked --target x86_64-unknown-linux-musl \
    && cp target/x86_64-unknown-linux-musl/release/ipck /out-ipck

# ============================================
# Stage 2: Runtime
# ============================================
FROM alpine:3.20

RUN apk add --no-cache ca-certificates tzdata

COPY --from=builder /out-ipck /usr/local/bin/ipck

ENTRYPOINT ["/usr/local/bin/ipck"]
CMD ["-h"]
