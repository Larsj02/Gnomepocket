import assert from "node:assert/strict";
import http from "node:http";
import { test } from "node:test";

const NAME = "Gnomepocket_0.2.0_x64-setup.exe";
let release, seen = [];
const server = http.createServer((req, res) => {
  seen.push(req.url);
  if (req.url === "/repos/Larsj02/Gnomepocket/releases/latest") return release ? res.end(JSON.stringify(release)) : res.writeHead(403).end("{}");
  if (req.url === "/file/" + NAME + ".minisig") return res.end("untrusted comment: x\nsignature");
  res.writeHead(404).end();
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const base = `http://127.0.0.1:${server.address().port}`;
process.env.GITHUB_API = base;
test.after(() => server.close());

let copy = 0;
async function call(path, query = {}, fresh = true) {
  if (fresh) copy++; // a new module has an empty cache
  const { default: main } = await import(`../src/main.js?${copy}`);
  const errors = [];
  const res = { json: (body, status = 200) => ({ body, status }), redirect: (to, status) => ({ to, status }) };
  return { ...(await main({ req: { path, query }, res, error: (text) => errors.push(text) })), errors };
}
const asset = (name) => ({ name, size: 5, browser_download_url: `${base}/file/${name}` });
const good = { assets: [asset("notes.txt"), asset(NAME + ".minisig"), asset(NAME)] };

test("version, link and signature of the newest release", async () => {
  release = good;
  seen = [];
  assert.deepEqual((await call("/")).body, { app: { version: "0.2.0", size: 5 } });
  assert.deepEqual((await call("/download", { asset: "app" }, false)).body, { version: "0.2.0", size: 5, url: `${base}/file/${NAME}`, signature: "untrusted comment: x\nsignature" });
  assert.equal((await call("/get", {}, false)).to, `${base}/file/${NAME}`);
  assert.equal(seen.length, 2, "GitHub is asked only once");
});

test("nothing else is handed out", async () => {
  release = good;
  assert.equal((await call("/other")).status, 404);
  for (const query of [{}, { asset: "x" }, { asset: "constructor" }]) assert.equal((await call("/download", query)).status, 400);
});

test("a release without a signature does not count", async () => {
  release = { assets: [asset(NAME)] };
  const answer = await call("/");
  assert.equal(answer.status, 502);
  assert.match(answer.errors[0], /signature/);
});

test("when GitHub has a problem, the button leads to GitHub and the last answer stays", async () => {
  release = null;
  assert.equal((await call("/get")).to, "https://github.com/Larsj02/Gnomepocket/releases/latest");
  release = good;
  await call("/");
  release = null;
  const now = Date.now;
  Date.now = () => now() + 6 * 60 * 1000;
  assert.equal((await call("/", {}, false)).body.app.version, "0.2.0");
  Date.now = now;
});
