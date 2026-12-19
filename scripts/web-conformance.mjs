import { execFileSync, spawn } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { createConnection } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { performance } from "node:perf_hooks";
import { pathToFileURL } from "node:url";
import assert from "node:assert/strict";
import { gzipSync } from "node:zlib";
import { setTimeout as delay } from "node:timers/promises";

const work = mkdtempSync(join(tmpdir(), "necrosis-web-"));
const watchOnly = process.argv.includes("--watch-only");
const chrome = process.env.CHROME_PATH ?? (process.platform === "darwin"
  ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
  : "google-chrome");

function build(name, source) {
  const path = join(work, name);
  writeFileSync(path, source);
  execFileSync("cargo", ["run", "--locked", "-q", "-p", "necrosis_driver", "--", "build", "--web", path]);
  return readFileSync(join(work, "target/web/index.html"), "utf8");
}

function verifyPage(html, script, options = []) {
  const file = join(work, "probe.html");
  writeFileSync(file, html + '<p id="result"></p><script>' + script + '</script>');
  const result = execFileSync(chrome, [
    "--headless", "--disable-gpu", "--virtual-time-budget=10000",
    ...options,
    `--user-data-dir=${join(work, "chrome")}`, "--dump-dom", pathToFileURL(file).href,
  ], { encoding: "utf8", timeout: 30000, stdio: ["ignore", "pipe", "ignore"] });
  assert.ok(result.includes('<p id="result">PASS</p>'), result.slice(-1600));
}

function verifyAnatomy() {
  const html = build("anatomy.nc", readFileSync("demo/phase4-anatomy.nc", "utf8"));
  writeFileSync(join(work, "anatomy.html"), html);
  for (const reduced of [false, true]) {
    verifyPage(html, `
      const form = document.querySelector("main > div");
      const first = form.querySelector('input[aria-label="Specimen name"]');
      const second = form.querySelector('input[aria-label="Location"]');
      first?.focus();
      const named = first?.placeholder === "Untitled" && second?.placeholder === "Collection site";
      const transition = getComputedStyle(form).transitionDuration === ${JSON.stringify(reduced ? "0s" : "0.16s")};
      document.querySelector("#result").textContent =
        named && document.activeElement === first && transition ? "PASS" : "wrong form or motion";
    `, reduced ? ["--force-prefers-reduced-motion"] : []);
  }
}

function buildLibrary() {
  const html = build("library.nc", `
    graft std::ui::List;
    graft std::ui::Dialog;
    graft std::ui::anatomy::Cavity;
    surface Notes {
      Cavity("Archive", "Latest entries") {
        List(ordered: true) {
          Text("Specimen ribbon")
          when width > 0px {
            Text("Preservation notes")
            Text("Collection label")
          }
        }
      }
      Dialog("Specimen", trigger: "Open specimen", dismiss: "Done") {
        Input(label: "Specimen identifier")
      }
      Dialog("Location", trigger: "Open location", dismiss: "Close location") {
        Input(label: "Collection site")
      }
      Button("Unavailable", disabled: true)
    }
  `);
  assert.doesNotMatch(html, /<script[\s/>]/i);
  writeFileSync(join(work, "library.html"), html);
}

function verifyStatic() {
  const html = build("static.nc", `
    token ink: color = #112233 { dark = #EEEEEE; }
    surface Label(value: str) { Text(value) { color: token.ink } }
    surface Page {
      Column {
        Label("Board")
        Input(label: "Recording name")
        Button("Disabled", disabled: true)
        when width > 100px && (width < 300px || width > 600px) { Text("Outside") }
      }
    }`);
  assert.doesNotMatch(html, /<script[\s/>]/i);
  const srcdoc = html.replaceAll("&", "&amp;").replaceAll('"', "&quot;");
  const frames = [100, 200, 300, 600, 700].map((w) => `<iframe width="${w}" srcdoc="${srcdoc}"></iframe>`).join("");
  verifyPage(frames, `
    window.addEventListener("load", () => {
      const docs = [...document.querySelectorAll("iframe")].map(frame => frame.contentDocument);
      const display = docs.map(doc =>
        doc.defaultView.getComputedStyle(doc.querySelector("[data-nc-branch]")).display);
      const doc = docs[1];
      const semantic = doc.querySelector("main input[aria-label='Recording name']")
        && doc.querySelector("main button:disabled")?.textContent === "Disabled"
        && doc.querySelector("main span")?.textContent === "Board";
      document.querySelector("#result").textContent =
        semantic && display.join(",") === "none,contents,none,none,contents" ? "PASS" : display.join(",");
    });
  `);
}

const counter = readFileSync(
  "crates/necrosis_syntax/tests/cases/positive/counter.nc", "utf8",
);

function checkIslandBudget(html) {
  const boot = html.match(/<script type="module">([^]*?)<\/script>/)?.[1];
  assert.ok(boot);
  const modules = [...html.matchAll(/data-nc-(?:press|compute|disabled|when|motion-compute)="([\d,]+)"/g)].map(([, data]) => data);
  for (const [, records] of html.matchAll(/data-nc-styles="([^"]+)"/g)) {
    for (const record of records.split(";")) modules.push(record.split("|")[0]);
  }
  const collect = expression => {
    if (typeof expression === "string") return;
    const [kind, ...parts] = expression;
    if (kind === 2) {
      parts.forEach(collect);
      return;
    }
    modules.push(parts[0]);
    if (kind === 3) parts.slice(2).forEach(collect);
  };
  const entities = { amp: "&", lt: "<", gt: ">", quot: '"', "#39": "'" };
  for (const [, data] of html.matchAll(/data-nc-format="([^"]+)"/g)) {
    collect(JSON.parse(data.replace(/&(amp|lt|gt|quot|#39);/g, (_, entity) => entities[entity])));
  }
  assert.ok(modules.length > 0);
  for (const data of new Set(modules)) {
    const bytes = Uint8Array.from(data.split(","), Number);
    assert.ok(WebAssembly.validate(bytes));
    assert.ok(gzipSync(boot + data).length < 50_000);
    if (process.env.WASM_OPT) {
      const input = join(work, "counter.wasm");
      const output = join(work, "counter.opt.wasm");
      writeFileSync(input, bytes);
      execFileSync(process.env.WASM_OPT, [input, "--enable-multivalue", "-Oz", "-o", output]);
      const optimized = readFileSync(output);
      assert.ok(WebAssembly.validate(optimized));
      assert.ok(gzipSync(Buffer.concat([Buffer.from(boot), optimized])).length < 50_000);
    }
  }
}

function verifyIsland() {
  const html = build("counter.nc", counter);
  checkIslandBudget(html);
  verifyPage(html, `
    const original = document.querySelector("main");
    const check = setInterval(() => {
      const button = document.querySelector("[data-nc-ready]");
      const output = document.querySelector("[data-nc-pulse]");
      if (!button || output?.textContent !== "0") return;
      clearInterval(check);
      button.click();
      button.dispatchEvent(new CustomEvent("necrosis:press"));
      document.querySelector("#result").textContent =
        output.textContent === "2" && document.querySelector("main") === original ? "PASS" : "wrong patch";
    }, 20);
  `);
}

function verifyShowcase() {
  const project = join(work, "showcase");
  mkdirSync(project);
  cpSync("showcase/Necrosis.toml", join(project, "Necrosis.toml"));
  cpSync("showcase/src", join(project, "src"), { recursive: true });
  const buildProject = () => execFileSync("cargo", [
    "run", "--locked", "-q", "-p", "necrosis_driver", "--", "build", "--web", project,
  ]);
  buildProject(); // Keep compiler startup and Rust rebuilds out of the sample.
  const metadata = JSON.parse(execFileSync("cargo", ["metadata", "--locked", "--no-deps", "--format-version", "1"]));
  const cli = join(metadata.target_directory, "debug/necrosis");
  const samples = Array.from({ length: 5 }, () => {
    const start = performance.now();
    execFileSync(cli, ["build", "--web", project]);
    return performance.now() - start;
  }).sort((a, b) => a - b);
  const library = join(work, "field_notes");
  const consumer = join(work, "field-notes-consumer");
  const published = join(library, "src");
  mkdirSync(published, { recursive: true });
  mkdirSync(join(consumer, "src"), { recursive: true });
  cpSync(join(project, "src/field_notes.nc"), join(published, "lib.nc"));
  cpSync(join(project, "src/main.nc"), join(consumer, "src/main.nc"));
  cpSync(join(project, "Necrosis.toml"), join(consumer, "Necrosis.toml"));
  writeFileSync(join(library, "Necrosis.toml"), '[project]\nname = "field_notes"\nversion = "0.1.0"\n');
  const git = (...args) => execFileSync("git", ["-C", library, ...args]);
  git("init", "--quiet");
  git("add", ".");
  git("-c", "user.name=Necrosis CI", "-c", "user.email=ci@example.invalid",
    "-c", "commit.gpgsign=false", "commit", "-qm", "Publish Field Notes");
  git("-c", "tag.gpgSign=false", "tag", "v0.1.0");
  const revision = git("rev-parse", "HEAD").toString().trim();
  execFileSync(cli, ["debride", "add", "../field_notes", "--version", "^0.1"], { cwd: consumer });
  assert.ok(readFileSync(join(consumer, "Necrosis.lock"), "utf8").includes(revision));
  renameSync(library, join(work, "field_notes-offline"));
  execFileSync(cli, ["build", "--web", consumer]);
  const packaged = readFileSync(join(consumer, "target/web/index.html"), "utf8");
  assert.ok(packaged.includes("Observation log") && packaged.includes("Record flagged"));
  const html = readFileSync(join(project, "target/web/index.html"), "utf8");
  const gzipBytes = gzipSync(html).length;
  checkIslandBudget(html);
  assert.ok(gzipBytes < 50_000, "Field Notes exceeds the whole-document gzip budget");
  verifyPage(packaged, `
    const check = setInterval(() => {
      const buttons = [...document.querySelectorAll("[data-nc-ready]")];
      if (buttons.length !== 3) return;
      clearInterval(check);
      const click = label => buttons.find(button => button.textContent === label).click();
      const field = document.querySelector('input[aria-label="Session name"]');
      const text = () => document.querySelector("main").textContent;
      const review = document.querySelector("[data-nc-when]");
      const initial = text().includes("Observations: 0") && review.hidden;
      field.value = "Morning survey";
      click("Record clear");
      click("Record flagged");
      const counted = text().includes("Observations: 2") && text().includes("Flagged: 1")
        && text().includes("Clear: 1") && !review.hidden && field.value === "Morning survey";
      click("Reset tally");
      const reset = text().includes("Observations: 0") && text().includes("Flagged: 0") && review.hidden;
      document.querySelector("#result").textContent = initial && counted && reset ? "PASS" : text();
    }, 20);
  `);
  console.log(`Field Notes: ${gzipBytes} B gzip, median warm build ${samples[2].toFixed(1)} ms (5 runs)`);
}

function verifyBookCounter() {
  const html = build("book-counter.nc", readFileSync("website/src/examples/book-counter.nc", "utf8"));
  verifyPage(html, `
    const timer = setInterval(() => {
      const button = document.querySelector("button[data-nc-ready]");
      if (!button) return;
      clearInterval(timer);
      button.click();
      document.querySelector("#result").textContent =
        document.querySelector("main").textContent.includes("Recorded samples: 1") ? "PASS" : "wrong count";
    }, 20);
  `);
}

function verifyIndependentBoot() {
  const html = build("independent.nc", `
    graft std::ui;
    tissue Counter { count: pulse[int], }
    surface Fast(state: Counter) {
      Text("Fast: {state.count}")
      Button("Fast", on_press: rite() { state.count = state.count + 1 })
    }
    surface Slow(state: Counter) {
      derived scaled: int = state.count * 17;
      Text("Slow: {scaled}")
      Button("Slow", on_press: rite() { state.count = state.count + 2 })
    }
    surface Page {
      Fast(Counter { count: pulse(0) })
      Slow(Counter { count: pulse(0) })
    }
    rite main() { ui::show(Page()); }
  `);
  checkIslandBudget(html);
  const delayed = html.replace('<script type="module">', `<script>
    const originalInstantiate = WebAssembly.instantiate;
    const slowBytes = document.querySelector("[data-nc-compute]").dataset.ncCompute;
    let release;
    const waiting = new Promise(resolve => { release = resolve; });
    WebAssembly.instantiate = async bytes => {
      if (bytes.join(",") === slowBytes) await waiting;
      return originalInstantiate(bytes);
    };
  </script><script type="module">`);
  verifyPage(delayed, `
    const [fast, slow] = document.querySelectorAll("button");
    const check = setInterval(() => {
      if (!fast.hasAttribute("data-nc-ready")) return;
      clearInterval(check);
      if (slow.hasAttribute("data-nc-ready")) return;
      fast.click();
      if (!document.querySelector("main").textContent.includes("Fast: 1")) return;
      release();
      const ready = setInterval(() => {
        if (!slow.hasAttribute("data-nc-ready")) return;
        clearInterval(ready);
        slow.click();
        if (document.querySelector("main").textContent.includes("Slow: 34")) {
          document.querySelector("#result").textContent = "PASS";
        }
      }, 20);
    }, 20);
  `);
}

function verifyCapturedScalar() {
  const html = build("capture.nc", counter
    .replace('Text("Count:', 'vessel captured: int = model.count; Text("Count:')
    .replace("model.count = model.count + 1", "model.count = captured + 1"));
  verifyPage(html, `
    const check = setInterval(() => {
      const button = document.querySelector("[data-nc-ready]");
      if (!button) return;
      clearInterval(check);
      button.click();
      button.click();
      document.querySelector("#result").textContent =
        document.querySelector("[data-nc-pulse]").textContent === "1" ? "PASS" : "wrong capture";
    }, 20);
  `);
}

function verifyComputedText() {
  const html = build("computed.nc", `
    graft std::ui;
    tissue Pair { left: pulse[int], right: pulse[int], }
    surface PairView(model: Pair) {
      derived total: int = model.left + model.right;
      derived doubled: int = total * 2;
      vessel snapshot = doubled;
      vessel separate = pulse(doubled);
      Text("Total: {doubled}")
      Text("Right: {model.right}")
      Text("Snapshot: {snapshot}")
      Text("Separate: {separate}")
      Button("Left", on_press: rite() { model.left = model.left + 1 })
      Button("Right", on_press: rite() { model.right = model.right + 10 })
      Button("Separate", on_press: rite() { separate = separate + 1 })
    }
    rite main() { ui::show(PairView(Pair { left: pulse(2), right: pulse(3) })); }
  `);
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const buttons = document.querySelectorAll("[data-nc-ready]");
      if (buttons.length !== 3) return;
      clearInterval(check);
      const computed = document.querySelector("[data-nc-compute]");
      const right = document.querySelector("[data-nc-pulse]");
      const initial = computed.textContent === "10" && right.textContent === "3";
      buttons[0].click();
      const left = computed.textContent === "12" && right.textContent === "3";
      buttons[1].click();
      const updated = computed.textContent === "32" && right.textContent === "13";
      buttons[2].click();
      const independent = [...document.querySelector("main").children].map(node => node.textContent);
      const isolated = independent.includes("Snapshot: 10") && independent.includes("Separate: 11")
        && computed.textContent === "32";
      document.querySelector("#result").textContent = initial && left && updated && isolated ? "PASS" : "wrong computation";
    }, 20);
  `);
}

function verifyOrderedWrites() {
  const html = build("writes.nc", `
    graft std::ui;
    tissue Pair { left: pulse[int], right: pulse[int], }
    surface Page(model: Pair) {
      derived total: int = model.left + model.right;
      Text("{model.left} {model.right} {total}")
      Button("Change", on_press: rite() {
        model.left = model.left + 1;
        model.right = model.left * 2;
        model.left = model.right + 1;
      })
    }
    rite main() { ui::show(Page(Pair { left: pulse(1), right: pulse(0) })); }
  `);
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const button = document.querySelector("[data-nc-ready]");
      if (!button) return;
      clearInterval(check);
      const total = document.querySelector("[data-nc-compute]");
      const mutations = new MutationObserver(() => {});
      mutations.observe(total, { childList: true });
      button.click();
      const text = document.querySelector("main span").textContent;
      document.querySelector("#result").textContent =
        text === "5 4 9" && mutations.takeRecords().length === 1 ? "PASS" : text;
    }, 20);
  `);
}

function verifyCallbackControlFlow() {
  const html = build("callback.nc", counter.replace(
    "surface CounterView(model: Counter)",
    'rite advance(count: int) -> int { return count + 1; }\nsurface Action(run: fn() -> void) { Button("Advance", on_press: run) }\nsurface CounterView(model: Counter)',
  ).replace(
    'Button("Increment", on_press: rite() { model.count = model.count + 1 })', `
    Action(rite() {
      vessel original: int = model.count;
      vessel count = model.count;
      while count < 4 {
        count = advance(count);
        if count == 2 { continue; }
        if count == 4 { break; }
      }
      if original == 0 && count == 4 { return; }
      count = -1;
    })`,
  ));
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const button = document.querySelector("[data-nc-ready]");
      if (!button) return;
      clearInterval(check);
      const count = document.querySelector("[data-nc-pulse]");
      button.click();
      const returned = count.textContent === "4";
      button.click();
      document.querySelector("#result").textContent =
        returned && count.textContent === "-1" ? "PASS" : count.textContent;
    }, 20);
  `);
}

function verifyLiveStrings() {
  const html = build("live-text.nc", "graft std::fmt;\n" + counter.replace(
    'Text("Count: {model.count}")', `
    derived positive: bool = model.count > 0;
    derived status: str = if positive { fmt::format("Changed: {}", model.count + 0) } else { "Waiting" };
    derived label: str = status ++ fmt::format(" [{}]", positive);
    Text("{label}")`,
  ));
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const button = document.querySelector("[data-nc-ready]");
      if (!button) return;
      clearInterval(check);
      const text = document.querySelector("[data-nc-format]");
      const original = text.textContent === "Waiting [false]";
      button.click();
      const changed = text.textContent === "Changed: 1 [true]";
      button.click();
      document.querySelector("#result").textContent = original && changed
        && text.textContent === "Changed: 2 [true]" ? "PASS" : text.textContent;
    }, 20);
  `);
}

function verifyParityLabel() {
  const html = build("parity.nc", counter.replace(
    'Text("Count: {model.count}")', `
    derived doubled: int = model.count * 2;
    derived even: bool = model.count % 2 == 0;
    derived parity: str = if even { "even" } else { "odd" };
    derived quoted: str = if even { "" } else { "<odd>" };
    derived control: str = if even { "a\\rb" } else { "x\\0y%" };
    derived label: str = parity;
    Text("{model.count} → {doubled} ({label}) {even} {quoted} [{control}]")`,
  ));
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const button = document.querySelector("[data-nc-ready]");
      if (!button) return;
      clearInterval(check);
      const label = document.querySelector("main span");
      const initiallyEven = label.textContent === "0 → 0 (even) true  [a" + String.fromCharCode(13) + "b]";
      button.click();
      const odd = label.textContent === "1 → 2 (odd) false <odd> [x" + String.fromCharCode(0) + "y%]"
        && !label.querySelector("odd");
      button.click();
      const evenAgain = label.textContent === "2 → 4 (even) true  [a" + String.fromCharCode(13) + "b]";
      document.querySelector("#result").textContent =
        initiallyEven && odd && evenAgain ? "PASS" : label.textContent;
    }, 20);
  `);
}

function verifyBookCapacity() {
  const html = build("capacity.nc", readFileSync("website/src/examples/book-capacity.nc", "utf8"));
  verifyPage(html, `
    const check = setInterval(() => {
      const [add, empty] = document.querySelectorAll("[data-nc-ready]");
      if (!empty) return;
      clearInterval(check);
      const page = document.querySelector("main");
      function matches(slots) {
        return page.innerText.includes("Open slots: " + slots)
          && page.innerText.includes("The tray is full.") === (slots === 0)
          && add.disabled === (slots === 0) && empty.disabled === (slots === 3);
      }
      let valid = matches(3);
      for (const slots of [2, 1, 0, 0]) {
        add.click();
        valid = matches(slots) && valid;
      }
      empty.click();
      document.querySelector("#result").textContent = valid && matches(3) ? "PASS" : page.innerText;
    }, 20);
  `);
}

function verifyReactiveDisabled() {
  const html = build("disabled.nc", counter.replace(
    'Button("Increment", on_press: rite() { model.count = model.count + 1 })', `
    derived locked: bool = model.count > 0;
    Input(label: "Name", disabled: locked)
    Button("Increment", disabled: locked, padding: token.space.md, on_press: rite() { model.count = model.count + 1 })
    Button("Reset", on_press: rite() { model.count = 0 }) { disabled: !locked; }`,
  ));
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const [increment, reset] = document.querySelectorAll("[data-nc-ready]");
      if (!reset) return;
      clearInterval(check);
      const input = document.querySelector("input");
      const count = document.querySelector("[data-nc-pulse]");
      const initial = !input.disabled && !increment.disabled && reset.disabled;
      input.value = "preserve me";
      increment.click();
      const locked = input.disabled && increment.disabled && !reset.disabled;
      increment.dispatchEvent(new CustomEvent("necrosis:press"));
      const ignored = count.textContent === "1";
      reset.click();
      const unlocked = !input.disabled && !increment.disabled && reset.disabled
        && count.textContent === "0" && input.value === "preserve me"
        && input === document.querySelector("input");
      document.querySelector("#result").textContent =
        initial && locked && ignored && unlocked ? "PASS" : "wrong disabled state";
    }, 20);
  `);
}

function verifyReactiveWhen() {
  const html = build("guard.nc", counter.replace(
    'Text("Count: {model.count}") style type.heading', `
    Text("Count: {model.count}")
    derived visible: bool = model.count % 2 != 0;
    when visible {
      Input(label: "Details")
      Button("Hidden action", on_press: rite() { model.count = 100 })
      Column {
        when width < 100px { Button("Narrow action", on_press: rite() { model.count = 200 }) }
      }
    }
    List {
      Text("Overview")
      when visible {
        Text("Notes")
        Text("Results")
      }
    }`,
  ));
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const [hiddenAction, narrowAction, increment] = document.querySelectorAll("[data-nc-ready]");
      if (!increment) return;
      clearInterval(check);
      const branch = document.querySelector("[data-nc-when]");
      const field = branch.querySelector("input");
      const count = document.querySelector("[data-nc-pulse]");
      const display = () => getComputedStyle(branch).display;
      const list = [...document.querySelectorAll("ul > li")];
      const displayedItems = () => list.filter(item => getComputedStyle(item).display === "list-item").length;
      const initiallyHidden = branch.hidden && display() === "none" && list.length === 3 && displayedItems() === 1;
      hiddenAction.dispatchEvent(new CustomEvent("necrosis:press"));
      const ignored = count.textContent === "0";
      increment.click();
      field.value = "keep this";
      const revealed = !branch.hidden && display() === "contents" && displayedItems() === 3;
      narrowAction.dispatchEvent(new CustomEvent("necrosis:press"));
      const ignoredNarrow = count.textContent === "1";
      increment.click();
      const rehidden = branch.hidden && display() === "none" && displayedItems() === 1;
      increment.click();
      const preserved = !branch.hidden && branch.querySelector("input") === field
        && field.value === "keep this" && count.textContent === "3";
      document.querySelector("#result").textContent =
        initiallyHidden && ignored && revealed && ignoredNarrow && rehidden && preserved ? "PASS" : "wrong branch state";
    }, 20);
  `);
}

function verifyReactiveStyles() {
  const html = build("reactive-style.nc", counter.replace(
    "spacing: token.space.md) {",
    "spacing: token.space.md) {\n        color: #112233;\n        when model.count % 2 != 0 { color: #445566; }",
  ));
  checkIslandBudget(html);
  verifyPage(html, `
    const check = setInterval(() => {
      const button = document.querySelector("[data-nc-ready]");
      if (!button) return;
      clearInterval(check);
      const column = document.querySelector("[data-nc-styles]");
      const color = () => getComputedStyle(column).color;
      const initial = color() === "rgb(17, 34, 51)";
      button.click();
      const changed = color() === "rgb(68, 85, 102)";
      button.click();
      document.querySelector("#result").textContent =
        initial && changed && color() === "rgb(17, 34, 51)" ? "PASS" : color();
    }, 20);
  `);
}

async function until(check, description) {
  const end = Date.now() + 8000;
  while (Date.now() < end) {
    try {
      const value = await check();
      if (value) return value;
    } catch {
      // Chromium or the server may still be starting.
    }
    await delay(40);
  }
  throw new Error(`Timed out waiting for ${description}`);
}

async function verifyUi(call, evaluate) {
  const key = async (key, code, windowsVirtualKeyCode, modifiers = 0) => {
    for (const type of ["keyDown", "keyUp"]) {
      const text = type === "keyDown" && key === "Enter" ? "\r" : undefined;
      await call("Input.dispatchKeyEvent", { type, key, code, windowsVirtualKeyCode, modifiers, text });
    }
  };
  await call("Page.navigate", { url: pathToFileURL(join(work, "anatomy.html")).href });
  await until(() => evaluate('document.querySelector("input")?.getAttribute("aria-label") === "Specimen name"'), "anatomy form");
  for (const label of ["Specimen name", "Location"]) {
    await key("Tab", "Tab", 9);
    assert.equal(await evaluate('document.activeElement.getAttribute("aria-label")'), label);
  }

  await until(() => evaluate('document.querySelector("button")?.hasAttribute("data-nc-ready")'), "Clamp callback");
  await key("Tab", "Tab", 9);
  assert.equal(await evaluate('document.activeElement.textContent'), "Count entry");
  await key("Enter", "Enter", 13);
  assert.equal(await evaluate('document.querySelector("[data-nc-pulse]").textContent'), "1");
  await key("Tab", "Tab", 9);
  assert.equal(await evaluate('document.activeElement.textContent'), "Read handling notes");
  await key("Enter", "Enter", 13);
  assert.equal(await evaluate('document.activeElement.textContent'), "Return to field notes");
  await key("Escape", "Escape", 27);
  assert.equal(await evaluate('document.activeElement.textContent'), "Read handling notes");

  await call("Page.navigate", { url: pathToFileURL(join(work, "library.html")).href });
  await until(() => evaluate('document.querySelectorAll("dialog").length === 2'), "library components");
  const accessible = async () => (await call("Accessibility.getFullAXTree")).nodes
    .filter(node => !node.ignored);
  const has = (nodes, role, name) => nodes.some(node =>
    node.role?.value === role && (name === undefined || node.name?.value === name));
  const before = await accessible();
  assert.ok(has(before, "list"));
  assert.equal(before.filter(node => node.role?.value === "listitem").length, 3);
  const unavailable = before.find(node => node.role?.value === "button" && node.name?.value === "Unavailable");
  assert.ok(unavailable?.properties.some(property => property.name === "disabled" && property.value.value === true));
  assert.ok(!has(before, "dialog"));
  assert.ok(!has(before, "textbox", "Specimen identifier"));
  assert.equal(await evaluate('document.querySelectorAll("ol > li").length'), 3);
  await key("Tab", "Tab", 9);
  assert.equal(await evaluate('document.activeElement.textContent'), "Open specimen");
  await key("Enter", "Enter", 13);
  assert.equal(await evaluate('document.activeElement.getAttribute("aria-label")'), "Specimen identifier");
  const during = await accessible();
  const dialog = during.find(node => node.role?.value === "dialog" && node.name?.value === "Specimen");
  assert.ok(dialog?.properties.some(property => property.name === "modal" && property.value.value === true));
  assert.ok(has(during, "textbox", "Specimen identifier"));
  assert.ok(!has(during, "button", "Open location"));
  await key("Tab", "Tab", 9);
  assert.equal(await evaluate('document.activeElement.textContent'), "Done");
  await key("Tab", "Tab", 9, 8);
  assert.equal(await evaluate('document.activeElement.getAttribute("aria-label")'), "Specimen identifier");
  await key("Escape", "Escape", 27);
  assert.equal(await evaluate('document.activeElement.textContent'), "Open specimen");
  await key("Enter", "Enter", 13);
  await key("Tab", "Tab", 9);
  await key("Enter", "Enter", 13);
  assert.equal(await evaluate('document.activeElement.textContent'), "Open specimen");
  assert.equal(await evaluate('document.querySelectorAll("dialog:modal").length'), 0);
  await key("Tab", "Tab", 9);
  assert.equal(await evaluate('document.activeElement.textContent'), "Open location");
  await key("Enter", "Enter", 13);
  assert.ok(has(await accessible(), "dialog", "Location"));
  await key("Escape", "Escape", 27);
  assert.equal(await evaluate('document.activeElement.textContent'), "Open location");

  const [x, y] = await evaluate(`(() => {
    const { x, y, width, height } = document.querySelector('[command="show-modal"]').getBoundingClientRect();
    return [x + width / 2, y + height / 2];
  })()`);
  for (const type of ["mousePressed", "mouseReleased"]) {
    await call("Input.dispatchMouseEvent", { type, x, y, button: "left", clickCount: 1 });
  }
  assert.equal(await evaluate('document.activeElement.getAttribute("aria-label")'), "Specimen identifier");
  await key("Escape", "Escape", 27);
  assert.equal(await evaluate('document.activeElement.textContent'), "Open specimen");
}

async function verifyWatch() {
  const source = join(work, "watched.nc");
  const original = counter.replace("graft std::ui;", "graft std::ui;\ntoken ink: color = #112233;")
    .replace("padding: token.space.lg;", "padding: 18px; color: token.ink;")
    .replace('Button("Increment",', 'Input(label: "Draft")\n        Button("Increment",');
  writeFileSync(source, original);
  const opened = join(work, "opened-url");
  const opener = join(work, process.platform === "darwin" ? "open" : "xdg-open");
  writeFileSync(opener, '#!/bin/sh\nprintf "%s\\n" "$1" > "$NECROSIS_TEST_OPENED"\n', { mode: 0o755 });
  const watch = spawn("cargo", ["run", "--locked", "-q", "-p", "necrosis_driver", "--",
    "preview", "--web", "--port", "0", source], {
    env: { ...process.env, PATH: `${work}:${process.env.PATH}`, NECROSIS_TEST_OPENED: opened },
  });
  const browser = spawn(chrome, ["--headless", "--disable-gpu", "--remote-debugging-port=0",
    `--user-data-dir=${join(work, "watch-chrome")}`, "about:blank"], { stdio: "ignore" });
  let stdout = "";
  let stderr = "";
  watch.stdout.on("data", data => { stdout += data; });
  watch.stderr.on("data", data => { stderr += data; });
  let socket;
  let idle;
  try {
    const url = await until(() => stdout.match(/http:\/\/127\.0\.0\.1:\d+/)?.[0], "watch URL");
    assert.equal(await until(() => readFileSync(opened, "utf8").trim(), "browser launch"), url);
    for (let index = 0; index < 35; index++) {
      const response = await fetch(url + "/__necrosis/events");
      assert.equal(response.status, 200);
      await response.body.cancel();
    }
    const port = await until(() =>
      readFileSync(join(work, "watch-chrome", "DevToolsActivePort"), "utf8").split("\n")[0],
    "Chromium devtools port");
    const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
    socket = new WebSocket(targets.find(target => target.type === "page").webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      socket.addEventListener("open", resolve, { once: true });
      socket.addEventListener("error", reject, { once: true });
    });
    let id = 0;
    const call = (method, params) => new Promise((resolve, reject) => {
      const request = ++id;
      const handle = event => {
        const data = JSON.parse(event.data);
        if (data.id !== request) return;
        socket.removeEventListener("message", handle);
        if (data.error) reject(new Error(JSON.stringify(data.error)));
        else resolve(data.result);
      };
      socket.addEventListener("message", handle);
      socket.send(JSON.stringify({ id: request, method, params }));
    });
    const evaluate = async expression => (await call("Runtime.evaluate", {
      expression, returnByValue: true,
    })).result.value;
    await call("Page.navigate", { url });
    await until(() => evaluate('!!document.querySelector("[data-nc-ready]")'), "island boot");
    const fetches = 'performance.getEntriesByName(new URL("/__necrosis/page", location.href).href).length';
    const initialFetches = await until(() => evaluate(fetches), "initial synchronization");
    await evaluate('window.before = document.querySelector("main"); window.draft = document.querySelector("input"); window.draft.value = "Sample notes"; document.querySelector("button").click()');
    const reloadTimes = [];
    for (let trial = 0; trial < 8; trial++) {
      const first = trial % 2 === 0;
      const next = first ? original.replace("#112233", "#334455").replace("18px", "21.5px") : original;
      const expected = first ? ["rgb(51, 68, 85)", "21.5px"] : ["rgb(17, 34, 51)", "18px"];
      await evaluate(`window.stylesApplied = new Promise(resolve => {
        const expected = ${JSON.stringify(expected)};
        const observer = new MutationObserver(() => {
          const { color, paddingTop } = getComputedStyle(document.querySelector("main"));
          if (color === expected[0] && paddingTop === expected[1]) {
            observer.disconnect();
            clearTimeout(timer);
            resolve(true);
          }
        });
        observer.observe(document.querySelector("style"), { childList: true, subtree: true });
        const timer = setTimeout(() => { observer.disconnect(); resolve(false); }, 3000);
      }); true`);
      if (trial === 0) {
        const endpoint = new URL(url);
        idle = createConnection({ host: endpoint.hostname, port: Number(endpoint.port) });
        await new Promise((resolve, reject) => {
          idle.once("connect", resolve);
          idle.once("error", reject);
        });
        await delay(30);
      }
      const started = performance.now();
      writeFileSync(source, next);
      const applied = await call("Runtime.evaluate", {
        expression: "window.stylesApplied", awaitPromise: true, returnByValue: true,
      });
      assert.equal(applied.result.value, true, `style edit ${trial + 1} did not reach Chromium`);
      reloadTimes.push(performance.now() - started);
    }
    assert.ok(Math.max(...reloadTimes) < 100,
      `Stylesheet reload exceeded 100 ms: ${reloadTimes.map(time => time.toFixed(1)).join(", ")}`);
    console.log(`Stylesheet reload (${reloadTimes.length} edits) max ${Math.max(...reloadTimes).toFixed(1)} ms`);
    assert.equal(await evaluate('window.before === document.querySelector("main")'), true);
    assert.equal(await evaluate('window.draft === document.querySelector("input") && window.draft.value === "Sample notes"'), true);
    assert.equal(await evaluate('document.querySelector("[data-nc-pulse]").textContent'), "1");
    assert.equal(await evaluate(fetches), initialFetches);
    writeFileSync(source, original + `
      token type.heading: text_style = { size: 28px, weight: 600, font: "Long-${"a".repeat(36_000)}-end" };
    `);
    await until(
      () => evaluate('performance.getEntriesByName(new URL("/__necrosis/style", location.href).href).length'),
      "large stylesheet download",
    );
    await until(() => evaluate('document.querySelector("style")?.textContent.includes("-end")'), "large style patch");
    assert.equal(await evaluate('window.before === document.querySelector("main")'), true);
    assert.equal(await evaluate(fetches), initialFetches);

    const renamed = original.replaceAll("model", "renamed").replace("Increment", "Add one");
    writeFileSync(source, renamed);
    await until(() => evaluate('document.querySelector("button")?.textContent === "Add one" && document.querySelector("button").hasAttribute("data-nc-ready")'), "surface swap");
    assert.equal(await evaluate('document.querySelector("[data-nc-pulse]").textContent'), "1");
    assert.equal(await evaluate('window.before === document.querySelector("main")'), true);
    assert.equal(await evaluate('window.draft === document.querySelector("input") && window.draft.value === "Sample notes"'), true);
    await evaluate('document.querySelector("button").click()');
    assert.equal(await evaluate('document.querySelector("[data-nc-pulse]").textContent'), "2");

    await evaluate('window.draft.focus()');
    const inserted = renamed.replace('Input(label: "Draft")', 'Text("Added sibling") Input(label: "Draft")');
    writeFileSync(source, inserted);
    await until(() => evaluate('document.querySelector("main").textContent.includes("Added sibling") && !!document.querySelector("[data-nc-ready]")'), "sibling insertion");
    assert.equal(await evaluate('window.draft === document.activeElement && window.draft.value === "Sample notes"'), true);
    assert.equal(await evaluate('document.querySelector("[data-nc-pulse]").textContent'), "2");

    writeFileSync(source, "surface Broken {");
    await until(() => evaluate('document.querySelector("#necrosis-status")?.textContent.includes("Build failed")'), "failed build lesion");
    assert.equal(await evaluate('document.querySelector("[data-nc-pulse]").textContent'), "2");
    writeFileSync(source, `
      tissue Counter { count: pulse[bool], }
      surface Screen(model: Counter) { Text("Count: {model.count}") }
      graft std::ui;
      rite main() { ui::show(Screen(Counter { count: pulse(false) })); }`);
    await until(() => evaluate('document.querySelector("#necrosis-status")?.textContent.includes("Counter.count")'), "state-reset lesion");
    assert.equal(await evaluate('document.querySelector("main span").textContent'), "Count: false");

    const views = original.slice(0, original.indexOf("rite main")) + `
      surface Page {
        CounterView(Counter { count: pulse(0) })
        CounterView(Counter { count: pulse(10) })
      }
      rite main() { ui::show(Page); }`;
    writeFileSync(source, views);
    await until(() => evaluate('document.querySelectorAll("[data-nc-ready]").length === 2'), "two counter instances");
    await evaluate('document.querySelector("button").click()');
    await evaluate('document.querySelectorAll("button")[1].click()');
    const first = "CounterView(Counter { count: pulse(0) })";
    const second = "CounterView(Counter { count: pulse(10) })";
    const reordered = views.replace(`${first}\n        ${second}`, `${second}\n        ${first}`)
      .replace("Increment", "Reordered");
    writeFileSync(source, reordered);
    await until(() => evaluate('document.querySelector("[data-nc-ready]")?.textContent === "Reordered"'), "counter reorder");
    const pulseValues = '[...document.querySelectorAll("[data-nc-pulse]")].map(node => node.textContent)';
    assert.deepEqual(await evaluate(pulseValues), ["11", "1"]);
    writeFileSync(source, reordered.replace(first, ""));
    await until(() => evaluate('document.querySelectorAll("[data-nc-ready]").length === 1'), "counter removal");
    assert.deepEqual(await evaluate(pulseValues), ["11"]);
    if (!watchOnly) await verifyUi(call, evaluate);
  } catch (error) {
    throw new Error(`${error.message}\n${stdout}\n${stderr}`, { cause: error });
  } finally {
    idle?.destroy();
    socket?.close();
    const stop = child => child.exitCode === null && child.signalCode === null
      ? new Promise(resolve => { child.once("exit", resolve); child.kill(); })
      : Promise.resolve();
    await Promise.all([stop(watch), stop(browser)]);
  }
}

try {
  if (!watchOnly) {
    verifyStatic();
    verifyAnatomy();
    buildLibrary();
    verifyIsland();
    verifyShowcase();
    verifyBookCounter();
    verifyBookCapacity();
    verifyIndependentBoot();
    verifyCapturedScalar();
    verifyComputedText();
    verifyOrderedWrites();
    verifyCallbackControlFlow();
    verifyLiveStrings();
    verifyParityLabel();
    verifyReactiveDisabled();
    verifyReactiveWhen();
    verifyReactiveStyles();
  }
  await verifyWatch();
  console.log(watchOnly ? "Transfusion conformance passed in Chromium"
    : "Static web, WASM island, and transfusion conformance passed in Chromium");
} finally {
  rmSync(work, { recursive: true, force: true });
}
