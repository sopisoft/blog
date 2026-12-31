FROM node:24-bookworm-slim AS build
WORKDIR /app
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY crates/cms-ui/package.json crates/cms-ui/
RUN --mount=type=cache,id=pnpm-store,target=/root/.local/share/pnpm/store \
    pnpm --filter @blog/cms-ui install --frozen-lockfile
COPY crates/cms-ui/ crates/cms-ui/
RUN pnpm --filter @blog/cms-ui build

FROM node:24-bookworm-slim AS dependencies
WORKDIR /app
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY crates/cms-ui/package.json crates/cms-ui/
RUN --mount=type=cache,id=pnpm-store,target=/root/.local/share/pnpm/store \
    pnpm --filter @blog/cms-ui install --prod --frozen-lockfile --ignore-scripts

FROM node:24-bookworm-slim
WORKDIR /app/crates/cms-ui
ENV NODE_ENV=production CMS_UI_IP=0.0.0.0
COPY --from=dependencies /app/node_modules /app/node_modules
COPY --from=dependencies /app/crates/cms-ui/node_modules ./node_modules
COPY --from=build /app/crates/cms-ui/dist ./dist
COPY crates/cms-ui/package.json crates/cms-ui/start.ts crates/cms-ui/ws-proxy.ts ./
USER node
EXPOSE 3001
CMD ["node", "start.ts"]
