# The runtime image only: the binary is built outside it (by CI, or `just image-backend` locally).
# The build context is a directory holding `aoe2-groups-backend`, built on a glibc no newer than this
# image's (Debian 13: 2.41).
# Debian 13 with only glibc, libgcc and CA certificates: no shell. Runs as a non-root user.
FROM gcr.io/distroless/cc-debian13:nonroot

# --chmod: a binary passed through a CI artifact loses its execute bit.
COPY --chmod=755 aoe2-groups-backend /usr/local/bin/aoe2-groups-backend

WORKDIR /app
# tournaments.toml and sheet-ids.toml are mounted at runtime (TOURNAMENTS_PATH,
# SHEET_IDS_PATH); nothing tournament-specific is baked into the image.
ENV RUST_LOG=info
CMD ["/usr/local/bin/aoe2-groups-backend"]
