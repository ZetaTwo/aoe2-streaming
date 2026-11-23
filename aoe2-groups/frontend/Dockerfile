# syntax=docker/dockerfile:1
FROM docker.io/library/node:26-alpine AS build
WORKDIR /src
# Node 25+ no longer bundles corepack; it provides the pnpm pinned in
# package.json's packageManager.
RUN npm install -g corepack && corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
RUN pnpm build

FROM docker.io/library/caddy:2-alpine
COPY Caddyfile /etc/caddy/Caddyfile
COPY --from=build /src/dist /srv
EXPOSE 80
