FROM node:24-bookworm-slim AS build
RUN corepack enable && corepack prepare pnpm@10.33.4 --activate
WORKDIR /app
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY . .
# Build version baked into the bundle and emitted as version.json (see
# vite.config.ts). CI passes the git SHA via --build-arg; without it the
# build timestamp is used.
ARG VITE_APP_VERSION
ENV VITE_APP_VERSION=${VITE_APP_VERSION}
RUN pnpm build

FROM docker.io/nginx:stable
COPY --from=build /app/dist/static /usr/share/nginx/html
COPY nginx.conf /etc/nginx/conf.d/default.conf
EXPOSE 80
