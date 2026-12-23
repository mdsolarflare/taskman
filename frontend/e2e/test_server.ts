/**
 * Smoke script: start the static server and probe a few paths.
 * Run from frontend: node e2e/test_server.ts
 */

import { fileURLToPath } from "node:url";
import { serveStaticDir } from "./serve.ts";

const PUBLIC = fileURLToPath(new URL("../public/", import.meta.url));

const server = serveStaticDir(PUBLIC);
console.log("rootUrl:", server.rootUrl.pathname);
console.log("Server URL:", server.url);

for (const p of [
  "index.html",
  "dist/main.js",
  "dist/main.css",
  "dist/ichor_bg.wasm",
  "dist/cache-manifest.js",
  "sample.yaml",
  "sw.js",
  "manifest.webmanifest",
  "icons/icon-192.png",
]) {
  const res = await fetch(`${server.url}${p}`);
  console.log(
    `GET /${p} →`,
    res.status,
    `(${res.headers.get("content-type")})`,
  );
}
await server.close();
