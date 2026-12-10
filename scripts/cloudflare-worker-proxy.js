/**
 * Cloudflare Worker Media Proxy for Telegram (0 MB Render Bandwidth)
 *
 * Deploy free on https://dash.cloudflare.com -> Workers & Pages -> Create Worker:
 * 1. Paste this code and click Deploy.
 * 2. Copy your Worker URL (e.g. https://mms-proxy.yourname.workers.dev).
 * 3. Set TELEGRAM_MEDIA_PROXY_URL=https://mms-proxy.yourname.workers.dev/?url= in Render.
 */

const ALLOWED_HOST_SUFFIXES = [
  "fsiblogmms.com",
  "fsiblogxx.com",
  "kamababa7.com",
  "kamababa29.com",
  "kamababa.cam",
];

function refererForHost(hostname) {
  if (hostname.includes("fsiblogxx")) return "https://www.fsiblogxx.com/";
  if (hostname.includes("kamababa7") || hostname.includes("kamababa29")) return "https://kamababa29.com/";
  if (hostname.includes("kamababa.cam")) return "https://kamababa.cam/";
  return "https://www.fsiblogmms.com/";
}

export default {
  async fetch(request) {
    const reqUrl = new URL(request.url);
    const targetParam = reqUrl.searchParams.get("url");

    if (!targetParam) {
      return new Response("OK - Provide ?url=<encoded_mp4_url>", { status: 200 });
    }

    let targetUrl;
    try {
      targetUrl = new URL(targetParam);
    } catch {
      return new Response("Invalid target URL", { status: 400 });
    }

    const hostAllowed = ALLOWED_HOST_SUFFIXES.some(
      (suffix) => targetUrl.hostname === suffix || targetUrl.hostname.endsWith(`.${suffix}`)
    );
    if (targetUrl.protocol !== "https:" || !hostAllowed) {
      return new Response("Forbidden target host", { status: 403 });
    }

    const ref = refererForHost(targetUrl.hostname);
    const upstreamHeaders = new Headers({
      "Referer": ref,
      "Origin": ref.replace(/\/$/, ""),
      "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
    });

    const range = request.headers.get("Range");
    if (range) {
      upstreamHeaders.set("Range", range);
    }

    const upstreamRes = await fetch(targetUrl.toString(), {
      method: request.method === "HEAD" ? "HEAD" : "GET",
      headers: upstreamHeaders,
    });

    const respHeaders = new Headers(upstreamRes.headers);
    respHeaders.set("Access-Control-Allow-Origin", "*");

    return new Response(upstreamRes.body, {
      status: upstreamRes.status,
      headers: respHeaders,
    });
  },
};
