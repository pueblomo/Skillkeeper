# syntax=docker/dockerfile:1
FROM node:24.24.0-alpine AS frontend-build
WORKDIR /build/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --ignore-scripts --no-fund
COPY frontend/ ./
RUN npm run build

FROM rust:1.100.1-alpine AS backend-build
RUN apk add --no-cache musl-dev
WORKDIR /build/backend
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/src/ ./src/
COPY backend/migrations/ ./migrations/
RUN cargo build --locked --release --bin skillkeeper

FROM alpine:3.25 AS runtime
RUN apk upgrade --no-cache && \
    addgroup -S -g 10001 skillkeeper && \
    adduser -S -D -H -u 10001 -G skillkeeper skillkeeper && \
    mkdir -p /app/static /data && \
    chown 10001:10001 /data
WORKDIR /app
COPY --from=backend-build /build/backend/target/release/skillkeeper /app/skillkeeper
COPY --from=frontend-build /build/frontend/dist/ /app/static/
ENV SKILLKEEPER_BIND_ADDR=0.0.0.0:8080 \
    SKILLKEEPER_STATIC_DIR=/app/static \
    SKILLKEEPER_DATA_DIR=/data \
    SKILLKEEPER_AI_ENABLED=false
EXPOSE 8080
USER 10001:10001
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 CMD ["wget", "-q", "--spider", "http://127.0.0.1:8080/health"]
ENTRYPOINT ["/app/skillkeeper"]
