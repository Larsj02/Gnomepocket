// Tells the app which version is newest and where to load it. The repository is public, so no secret is needed.
const API = process.env.GITHUB_API || "https://api.github.com";
const REPO = process.env.GITHUB_REPO || "Larsj02/Gnomepocket";
const FRESH_MS = 5 * 60 * 1000;
const INSTALLER = /^Gnomepocket_(\d+\.\d+\.\d+)_x64-setup\.exe$/;

let cached = null;
let cachedAt = 0;

function github(url, accept) {
  return fetch(url, { headers: { Accept: accept, "User-Agent": "gnomepocket-releases" }, signal: AbortSignal.timeout(10_000) });
}

async function load() {
  const answer = await github(`${API}/repos/${REPO}/releases/latest`, "application/vnd.github+json");
  if (!answer.ok) throw new Error(`GitHub answered ${answer.status} for the latest release`);
  const assets = (await answer.json()).assets ?? [];
  const file = assets.find((asset) => INSTALLER.test(asset.name));
  const signed = file && assets.find((asset) => asset.name === `${file.name}.minisig`);
  if (!signed) throw new Error("The latest release has no installer with a signature");
  const signature = await github(signed.browser_download_url, "application/octet-stream");
  if (!signature.ok) throw new Error(`GitHub answered ${signature.status} for the signature`);
  return { version: INSTALLER.exec(file.name)[1], size: file.size, url: file.browser_download_url, signature: await signature.text() };
}

async function latest(error) {
  if (cached && Date.now() - cachedAt < FRESH_MS) return cached;
  try {
    cached = await load();
  } catch (problem) {
    if (!cached) throw problem;
    error(`releases: ${problem?.message ?? problem}`); // the old answer is better than none
  }
  cachedAt = Date.now();
  return cached;
}

export default async ({ req, res, error }) => {
  const plain = { "Cache-Control": "no-store", "Access-Control-Allow-Origin": "*" };
  try {
    const path = (req.path || "/").replace(/\/+$/, "") || "/";
    if (!["/", "/get", "/download"].includes(path)) return res.json({ error: "Not found" }, 404, plain);
    if (path === "/download" && req.query?.asset !== "app") return res.json({ error: "Unknown asset" }, 400, plain);
    const { version, size, url, signature } = await latest(error);
    if (path === "/") return res.json({ app: { version, size } }, 200, plain);
    if (path === "/get") return res.redirect(url, 302, plain); // the button of the homepage
    return res.json({ version, size, url, signature }, 200, plain);
  } catch (problem) {
    error(`releases: ${problem?.message ?? problem}`);
    // Someone who clicked the button still gets what they want.
    if (req.path?.startsWith("/get")) return res.redirect(`https://github.com/${REPO}/releases/latest`, 302, plain);
    return res.json({ error: "The latest version is not available right now." }, 502, plain);
  }
};
