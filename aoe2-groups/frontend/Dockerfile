# syntax=docker/dockerfile:1
# Serves the site, which is built outside the image: `pnpm build`, then `docker build aoe2-groups/frontend`.
FROM docker.io/library/caddy:2-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY dist /srv
EXPOSE 80
