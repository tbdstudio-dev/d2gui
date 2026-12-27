export async function onRequestGet({ request }) {
  const url = new URL(request.url);
  const path = url.pathname.replace(/^\/d2-icons\//, "");
  if (!path) {
    return new Response("Not Found", { status: 404 });
  }

  const upstream = `https://icons.d2lang.com/${path}${url.search}`;
  const res = await fetch(upstream);
  const headers = new Headers(res.headers);
  if (res.ok) {
    headers.set("Cache-Control", "public, max-age=86400");
  }
  return new Response(res.body, { status: res.status, headers });
}
