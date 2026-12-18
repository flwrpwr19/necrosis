import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { pathToFileURL } from "node:url";
import { gzipSync } from "node:zlib";

const chrome = process.env.CHROME_PATH ?? (process.platform === "darwin"
  ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
  : "google-chrome");
const work = mkdtempSync(join(tmpdir(), "necrosis-motion-"));
const source = join(work, "showcase.nc");
const output = join(work, "target/web/index.html");
const display = process.argv.includes("--display");

async function until(check, description) {
  for (let attempt = 0; attempt < 200; attempt++) {
    const value = await check();
    if (value) return value;
    await delay(25);
  }
  throw new Error("Timed out waiting for " + description);
}

function percentile95(samples) {
  const sorted = samples.toSorted((a, b) => a - b);
  return sorted[Math.ceil(sorted.length * 0.95) - 1];
}

async function tracePresentation(call, socket) {
  const bounds = await call("Runtime.evaluate", {
    expression: 'document.querySelector("[data-nc-ready]").getBoundingClientRect().toJSON()',
    returnByValue: true,
  });
  const { x, y, width, height } = bounds.result.value;
  const starts = new Map();
  const clicks = [];
  const frames = [];
  let finish;
  const complete = new Promise(resolve => { finish = resolve; });
  const collect = ({ data }) => {
    const message = JSON.parse(data);
    if (message.method === "Tracing.tracingComplete") finish();
    if (message.method !== "Tracing.dataCollected") return;
    for (const event of message.params.value) {
      if (event.name === "Display::FrameDisplayed") frames.push(event.ts);
      if (event.name !== "EventLatency") continue;
      const id = `${event.pid}:${event.id2?.local}`;
      if (event.ph === "b" && event.args?.event_latency?.event_type === "MOUSE_RELEASED") {
        starts.set(id, event.ts);
      } else if (event.ph === "e" && starts.has(id)) {
        clicks.push({ start: starts.get(id), end: event.ts });
        starts.delete(id);
      }
    }
  };
  socket.addEventListener("message", collect);
  try {
    await call("Tracing.start", { categories: "benchmark,input,cc,viz" });
    for (let index = 0; index < 25; index++) {
      for (const type of ["mousePressed", "mouseReleased"]) {
        await call("Input.dispatchMouseEvent", {
          type, button: "left", clickCount: 1, x: x + width / 2, y: y + height / 2,
        });
      }
      await delay(160);
    }
    await call("Tracing.end");
    await complete;
  } finally {
    socket.removeEventListener("message", collect);
  }
  assert.equal(clicks.length, 25, "Chromium must report presentation for every button release");
  const first = Math.min(...clicks.map(click => click.start));
  const last = Math.max(...clicks.map(click => click.end));
  const displayed = frames.sort((a, b) => a - b).reduce((sample, frame) => {
    if (frame >= first && frame <= last && frame - (sample.at(-1) ?? 0) > 2000) {
      sample.push(frame);
    }
    return sample;
  }, []);
  assert.ok(displayed.length > 1, "Chromium must report display presentations");
  const presentedFps = 1e6 * (displayed.length - 1) / (displayed.at(-1) - displayed[0]);
  const presentationP95 = percentile95(clicks.map(click => (click.end - click.start) / 1000));
  return { presentedFps, presentationP95, inputs: clicks.length };
}

function motionScenario(reduced, display) {
  return (async () => {
    const assert = (condition, message) => { if (!condition) throw new Error(message); };
    const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
    async function waitFor(check) {
      for (let index = 0; index < 120; index++) {
        if (check()) return;
        await frame();
      }
      throw new Error("Motion failed to reach the expected state");
    }
    await waitFor(() => document.querySelector("[data-nc-ready]"));
    const toggle = document.querySelector("button");
    const input = document.querySelector("input[aria-label='Specimen name']");
    const spring = document.querySelector("[data-nc-motion-spring]");
    const tail = [...document.querySelectorAll("span")].find(e => e.textContent === "End of tray");
    const branch = document.querySelector("[data-nc-when]");
    const slides = [...branch.querySelectorAll("[data-nc-motion-keyframes]")];
    const translate = () => parseFloat(getComputedStyle(spring).translate) || 0;
    const animation = (element, kind) => element.getAnimations().find(a => a.id === "necrosis-" + kind);
    assert(matchMedia("(prefers-reduced-motion: reduce)").matches === reduced, "Media preference");
    assert(toggle && input && spring && tail && branch && slides.length === 3, "Showcase markup");
    assert(branch.hidden && translate() === 0, "Initial static state");
    input.focus();
    assert(document.activeElement === input, "Named input takes focus");

    let completed = 0;
    spring.addEventListener("necrosis:motionend", event => {
      if (event.detail.kind === "spring") completed++;
    });
    const frameTimes = [];
    if (reduced) {
      toggle.click();
      assert(!branch.hidden && document.activeElement === input, "Tray opens and retains unrelated focus");
      assert(translate() === 64 && completed === 1, "Reduced spring jumps to its destination");
      assert(document.getAnimations().length === 0, "Reduced motion starts no animations");
      assert(slides.every(element => getComputedStyle(element).opacity === "1"), "Reduced reveal is immediate");
      toggle.click();
      assert(branch.hidden && translate() === 0 && completed === 2, "Reduced closing completes synchronously");
      assert(!document.querySelector("[data-nc-motion-ghost]"), "Reduced layout has no exit ghost");
      return { reduced };
    }

    // The spring can reverse before the next display refresh. Sample the
    // retarget at a fixed 1 ms interval, then test real frames below.
    const browserFrame = window.requestAnimationFrame;
    const browserNow = performance.now;
    let now = performance.now();
    let pendingFrame;
    window.requestAnimationFrame = callback => {
      pendingFrame = callback;
      return 1;
    };
    performance.now = () => now;
    function advance(ms) {
      now += ms;
      const callback = pendingFrame;
      pendingFrame = undefined;
      assert(callback, "The spring requests another frame");
      callback(now);
    }
    try {
      toggle.click();
      assert(!branch.hidden && document.activeElement === input, "Tray opens and retains unrelated focus");
      const delays = slides.map(element => animation(element, "keyframes")?.effect.getTiming().delay);
      assert(delays.join(",") === "0,375,750", "Sequential clips use duration plus stagger: " + delays);
      assert(animation(slides[0], "keyframes").effect.getKeyframes().length === 3, "Reveal has three frames");
      assert(animation(tail, "layout"), "Layout siblings animate to their new positions");

      advance(30);
      const turning = translate();
      assert(turning > 5, "The opening spring has moved");
      toggle.click();
      assert(branch.hidden && Math.abs(translate() - turning) < 0.05, "Spring retarget begins at the rendered position");
      const ghost = document.querySelector("[data-nc-motion-ghost]");
      assert(ghost?.inert && ghost.getAttribute("aria-hidden") === "true", "Exiting view uses an inert paint copy");
      advance(1);
      assert(translate() > turning, "Spring continues in its existing direction immediately after retarget");
      advance(560);
      assert(completed === 1 && translate() === 0 && !spring.style.translate,
        "Spring stops at target and relinquishes its inline style");
    } finally {
      window.requestAnimationFrame = browserFrame;
      performance.now = browserNow;
    }
    await waitFor(() => !document.querySelector("[data-nc-motion-ghost]"));

    // Frame intervals from an active spring; headless Chromium is display-refresh limited.
    toggle.click();
    let previous = await frame();
    for (let index = 0; index < 20; index++) {
      const now = await frame();
      frameTimes.push(now - previous);
      previous = now;
    }
    await waitFor(() => completed === 2 && document.getAnimations().length === 0);
    assert(translate() === 64, "The final position persists after the spring finishes");
    if (display) {
      assert(document.visibilityState === "visible", "Display sampling requires a visible tab");
      let last = await frame();
      let nextToggle = last;
      const end = last + 3000;
      frameTimes.length = 0;
      while (last < end) {
        if (last >= nextToggle) {
          toggle.click();
          nextToggle += 160;
        }
        const now = await frame();
        frameTimes.push(now - last);
        last = now;
      }
    }
    return { reduced, frameTimes };
  })();
}

async function browser(reduced) {
  const profile = join(work, reduced ? "chrome-reduced" : "chrome-full");
  const process = spawn(chrome, [
    ...(display && !reduced ? [
      "--no-first-run", "--no-default-browser-check", "--new-window",
      "--window-size=1024,800",
    ] : ["--headless"]),
    "--remote-debugging-port=0",
    "--disable-background-timer-throttling", "--disable-renderer-backgrounding",
    `--user-data-dir=${profile}`, pathToFileURL(output).href,
    ...(reduced ? ["--force-prefers-reduced-motion"] : []),
  ], { stdio: "ignore" });
  let socket;
  try {
    const portFile = join(profile, "DevToolsActivePort");
    const url = await until(async () => {
      if (process.exitCode !== null || process.signalCode !== null) {
        throw new Error(`Chromium exited before exposing DevTools (${process.signalCode ?? process.exitCode})`);
      }
      let contents;
      try {
        contents = readFileSync(portFile, "utf8");
      } catch (error) {
        if (error.code === "ENOENT") return;
        throw error;
      }
      // Chrome can create the file before writing its selected port.
      const port = Number(contents.match(/^([1-9]\d{0,4})\r?\n/)?.[1]);
      if (!Number.isInteger(port) || port > 65_535) return;
      let response;
      try {
        response = await fetch(`http://127.0.0.1:${port}/json/list`, {
          signal: AbortSignal.timeout(500),
        });
      } catch (error) {
        if (error.cause?.code === "ECONNREFUSED" || error.name === "TimeoutError") return;
        throw error;
      }
      if (!response.ok) throw new Error(`Chromium DevTools returned HTTP ${response.status}`);
      const targets = await response.json();
      return targets.find(target => target.url === pathToFileURL(output).href)?.webSocketDebuggerUrl;
    }, "showcase tab");
    socket = new WebSocket(url);
    await new Promise((resolve, reject) => {
      socket.addEventListener("open", resolve, { once: true });
      socket.addEventListener("error", reject, { once: true });
    });
    let sequence = 0;
    const call = (method, params = {}) => new Promise((resolve, reject) => {
      const id = ++sequence;
      const receive = event => {
        const message = JSON.parse(event.data);
        if (message.id !== id) return;
        socket.removeEventListener("message", receive);
        if (message.error) reject(new Error(message.error.message));
        else resolve(message.result);
      };
      socket.addEventListener("message", receive);
      socket.send(JSON.stringify({ id, method, params }));
    });
    // The target can advertise the final URL before navigation has replaced
    // its initial execution context. Start the scenario only in the ready page.
    const pageUrl = JSON.stringify(pathToFileURL(output).href);
    await until(async () => {
      try {
        const reply = await call("Runtime.evaluate", {
          expression: `location.href === ${pageUrl} && document.readyState === "complete" && !!document.querySelector("[data-nc-ready]")`,
          returnByValue: true,
        });
        return reply.result.value === true;
      } catch (error) {
        if (/Execution context was destroyed|Cannot find context/.test(error.message)) return false;
        throw error;
      }
    }, "showcase document");
    const reply = await call("Runtime.evaluate", {
      expression: `(${motionScenario.toString()})(${reduced}, ${display})`,
      awaitPromise: true, returnByValue: true, timeout: 15_000,
    });
    assert.ok(!reply.exceptionDetails,
      reply.exceptionDetails?.exception?.description ?? reply.exceptionDetails?.text);
    const result = reply.result.value;
    if (display && !reduced) result.presentation = await tracePresentation(call, socket);
    return result;
  } finally {
    socket?.close();
    if (process.exitCode === null && process.signalCode === null) {
      const exited = new Promise(resolve => process.once("exit", resolve));
      process.kill();
      await exited;
    }
  }
}

try {
  writeFileSync(source, readFileSync("demo/motion/showcase.nc", "utf8"));
  execFileSync("cargo", ["run", "--locked", "-q", "-p", "necrosis_driver", "--", "build", "--web", source]);
  const html = readFileSync(output, "utf8");
  const payload = gzipSync(html).length;
  assert.ok(payload < 50_000, `Compressed page and runtime exceed 50 KB: ${payload}`);
  const full = await browser(false);
  await browser(true);
  const warmFrames = display ? full.frameTimes : full.frameTimes.slice(1);
  const p95 = percentile95(warmFrames);
  const fps = 1000 * warmFrames.length / warmFrames.reduce((total, sample) => total + sample, 0);
  console.log(`Motion showcase passed in full and reduced motion. Gzipped document: ${payload} bytes.`);
  console.log(`${display ? "Visible" : "Headless"} Chromium rAF: ${fps.toFixed(1)} frames/s, p95 frame interval ${p95.toFixed(1)} ms.`);
  if (full.presentation) {
    const { presentedFps, presentationP95, inputs } = full.presentation;
    console.log(`Chromium compositor: ${presentedFps.toFixed(1)} presentations/s, p95 button release to presentation ${presentationP95.toFixed(1)} ms (${inputs} inputs).`);
    console.log("Compositor timestamps measure synthetic browser inputs. Physical input and native cold start require separate measurements.");
  } else {
    console.log("Frame intervals measure browser callback cadence. Display presentation, input-to-pixels, and cold start require separate measurements.");
  }
} finally {
  rmSync(work, { recursive: true, force: true });
}
