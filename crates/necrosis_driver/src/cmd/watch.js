import "/__necrosis/islands.js";

const status = document.querySelector("#necrosis-status");
const events = new EventSource("/__necrosis/events");
const original = document.querySelector("main").cloneNode(true);
for (const button of original.querySelectorAll("[data-nc-ready]")) {
  button.removeAttribute("data-nc-ready");
}
let baseline = original;
let sequence = Promise.resolve();

function patchStyles(css) {
  let sheet = document.querySelector("style");
  if (!sheet) {
    sheet = document.createElement("style");
    document.head.append(sheet);
  }
  if (sheet.textContent !== css) sheet.textContent = css;
}

function patchSurface(live, before, after) {
  if (before.isEqualNode(after)) return live;
  if (before.nodeType !== Node.ELEMENT_NODE || after.nodeType !== Node.ELEMENT_NODE
    || !before.cloneNode(false).isEqualNode(after.cloneNode(false))
    || live.childNodes.length !== before.childNodes.length) {
    const replacement = document.importNode(after, true);
    live.replaceWith(replacement);
    return replacement;
  }
  if (before.childNodes.length !== after.childNodes.length) {
    let start = 0;
    let oldEnd = before.childNodes.length;
    let newEnd = after.childNodes.length;
    while (start < oldEnd && start < newEnd
      && before.childNodes[start].isEqualNode(after.childNodes[start])) start++;
    while (start < oldEnd && start < newEnd
      && before.childNodes[oldEnd - 1].isEqualNode(after.childNodes[newEnd - 1])) {
      oldEnd--;
      newEnd--;
    }
    const anchor = live.childNodes[oldEnd] ?? null;
    for (let index = start; index < oldEnd; index++) live.childNodes[start].remove();
    for (let index = start; index < newEnd; index++) {
      live.insertBefore(document.importNode(after.childNodes[index], true), anchor);
    }
    return live;
  }
  for (let index = 0; index < before.childNodes.length; index++) {
    patchSurface(live.childNodes[index], before.childNodes[index], after.childNodes[index]);
  }
  return live;
}

async function refresh() {
  const response = await fetch("/__necrosis/page");
  if (!response.ok) throw new Error("Could not load the rebuilt page");
  const page = new DOMParser().parseFromString(await response.text(), "text/html");
  const main = page.querySelector("main");
  const styles = page.querySelector("style");
  if (!main || !styles) return;
  patchStyles(styles.textContent);
  document.title = page.title;
  if (baseline.isEqualNode(main)) {
    status.textContent = "";
    return;
  }

  const saved = window.necrosisIslands.snapshot();
  const currentMain = patchSurface(document.querySelector("main"), baseline, main);
  baseline = main;
  const changed = await window.necrosisIslands.mount(currentMain, saved);
  status.textContent = changed.size
    ? `Lesion: pulse state reset for ${[...changed].join(", ")}`
    : "";
}

events.addEventListener("specimen", () => {
  sequence = sequence.then(refresh).catch(error => {
    status.textContent = `Lesion: ${error.message}`;
  });
});
events.addEventListener("stylesheet", event => {
  sequence = sequence.then(() => {
    patchStyles(event.data);
    status.textContent = "";
  });
});
events.addEventListener("stylesheet-url", event => {
  sequence = sequence.then(async () => {
    const response = await fetch(event.data);
    if (!response.ok) throw new Error("Could not load the rebuilt stylesheet");
    patchStyles(await response.text());
    status.textContent = "";
  }).catch(error => {
    status.textContent = `Lesion: ${error.message}`;
  });
});
events.addEventListener("lesion", event => {
  sequence = sequence.then(() => { status.textContent = event.data; });
});
