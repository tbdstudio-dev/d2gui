const MAX_IMAGE_BYTES = 5 * 1024 * 1024;

function isBlockedHost(hostname) {
  const host = hostname.toLowerCase();
  if (
    host === "localhost" ||
    host === "0.0.0.0" ||
    host === "::1" ||
    host === "[::1]" ||
    host.endsWith(".local") ||
    host.endsWith(".internal")
  ) {
    return true;
  }
  const m = host.match(/^(\d+)\.(\d+)\.(\d+)\.(\d+)$/);
  if (!m) return false;
  const [a, b] = [Number(m[1]), Number(m[2])];
  return (
    a === 10 ||
    a === 127 ||
    a === 0 ||
    (a === 169 && b === 254) ||
    (a === 192 && b === 168) ||
    (a === 172 && b >= 16 && b <= 31)
  );
}

export async function onRequestGet({ request }) {
  const url = new URL(request.url);
  const targetParam = url.searchParams.get("url");

  let upstream;
  let isExternalProxy = false;

  if (targetParam) {
    let parsed;
    try {
      parsed = new URL(targetParam);
    } catch {
      return new Response("Invalid url parameter", { status: 400 });
    }
    if (parsed.protocol !== "https:" && parsed.protocol !== "http:") {
      return new Response("Unsupported protocol", { status: 400 });
    }
    if (isBlockedHost(parsed.hostname)) {
      return new Response("Blocked host", { status: 403 });
    }
    upstream = parsed.toString();
    isExternalProxy = true;
  } else {
    const path = url.pathname.replace(/^\/d2-icons\/?/, "");
    if (!path) {
      return new Response("Not Found", { status: 404 });
    }
    upstream = `https://icons.d2lang.com/${path}${url.search}`;
  }

  const res = await fetch(upstream);
  if (!res.ok) {
    return new Response(res.body, { status: res.status });
  }

  const contentType = (res.headers.get("content-type") || "").toLowerCase();
  if (isExternalProxy && !contentType.startsWith("image/")) {
    return new Response("Upstream is not an image", { status: 415 });
  }

  const contentLength = Number(res.headers.get("content-length") || "0");
  if (contentLength > MAX_IMAGE_BYTES) {
    return new Response("Image too large", { status: 413 });
  }

  const headers = new Headers(res.headers);
  headers.set("Cache-Control", "public, max-age=86400");
  return new Response(res.body, { status: res.status, headers });
}
