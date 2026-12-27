// Lets the installed player start without internet: the newest version if there is a connection, otherwise the saved one.
// Lectures never pass through here, the page reads them directly from the device.
const FILES = ["lrec-player.html", "web/manifest.webmanifest", "web/icon-192.png", "web/icon-512.png"];
const saved = caches.open("lrec-player");

addEventListener("install", e => e.waitUntil(saved.then(c => c.addAll(FILES))));
addEventListener("fetch", e => {
  const { url } = e.request, name = url.slice(registration.scope.length).split(/[?#]/)[0];
  if (url.startsWith(registration.scope) && FILES.includes(name)) e.respondWith(newest(e.request, name));
});

async function newest(request, name) {
  const cache = await saved;
  try {
    const answer = await fetch(request);
    if (answer.ok) await cache.put(name, answer.clone());
    return answer;
  } catch (e) {
    return await cache.match(name) ?? Response.error();
  }
}
