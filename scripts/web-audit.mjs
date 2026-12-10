import { spawn } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const demos = [
  { name: "static", source: "demo/phase4-static.nc", scriptFree: true },
  { name: "anatomy", source: "demo/phase4-anatomy.nc" },
  { name: "motion", source: "demo/motion/showcase.nc" },
];

function run(command, args) {
  return new Promise((done, fail) => {
    const child = spawn(command, args, { cwd: root, stdio: "inherit" });
    child.once("error", fail);
    child.once("exit", (status, signal) => {
      if (status === 0) {
        done();
      } else {
        fail(new Error(`${command} exited with ${signal ?? status}`));
      }
    });
  });
}

async function listen(server) {
  await new Promise((done, fail) => {
    server.once("error", fail);
    server.listen(0, "127.0.0.1", done);
  });
  return `http://127.0.0.1:${server.address().port}/`;
}

async function audit({ name, source, scriptFree }) {
  const reportPath = resolve(root, `target/web-lighthouse-${name}.json`);
  await rm(reportPath, { force: true });
  const workspace = await mkdtemp(join(tmpdir(), "necrosis-web-audit-"));
  let html;
  try {
    const demo = join(workspace, "demo.nc");
    await copyFile(resolve(root, source), demo);
    await run("cargo", ["run", "--locked", "-q", "-p", "necrosis_driver", "--", "build", "--web", demo]);
    html = await readFile(join(workspace, "target/web/index.html"));
  } finally {
    await rm(workspace, { recursive: true, force: true });
  }
  const server = createServer((request, response) => {
    if (request.url === "/") {
      response.writeHead(200, { "Content-Type": "text/html; charset=utf-8" }).end(html);
    } else if (request.url === "/favicon.ico") {
      response.writeHead(204).end();
    } else {
      response.writeHead(404).end();
    }
  });

  try {
    const url = await listen(server);
    await run("npx", [
      "--yes",
      "--package=lighthouse@13.5.0",
      "--",
      "lighthouse",
      url,
      "--quiet",
      "--chrome-flags=--headless",
      "--only-categories=performance,accessibility,best-practices",
      "--output=json",
      `--output-path=${reportPath}`,
    ]);
  } finally {
    server.close();
  }

  const report = JSON.parse(await readFile(reportPath, "utf8"));
  if (report.runtimeError) {
    throw new Error(report.runtimeError.message);
  }
  const budgets = { performance: 0.95, accessibility: 1, "best-practices": 1 };
  const scores = Object.entries(budgets).map(([category, minimum]) => {
    const score = report.categories[category]?.score;
    if (!Number.isFinite(score)) {
      throw new Error(`Lighthouse did not return a ${category} score`);
    }
    return { category, score, minimum };
  });
  const requests = report.audits["network-requests"]?.details?.items;
  if (!Array.isArray(requests) || requests.length === 0) {
    throw new Error("Lighthouse did not return network requests");
  }

  const display = (category) => Math.round(report.categories[category].score * 100);
  console.log(`Lighthouse (${name}): performance ${display("performance")}, accessibility ${display("accessibility")}, best practices ${display("best-practices")}`);
  console.log(`Report: ${reportPath}`);
  for (const { category, score, minimum } of scores) {
    if (score < minimum) {
      throw new Error(`Lighthouse ${category} must score at least ${minimum * 100}`);
    }
  }
  if (scriptFree && (/<script[\s/>]/i.test(html.toString()) ||
      requests.some((request) => request.resourceType === "Script"))) {
    throw new Error("The static demo must render without scripts");
  }
}

async function main() {
  await mkdir(resolve(root, "target"), { recursive: true });
  for (const demo of demos) {
    try {
      await audit(demo);
    } catch (error) {
      console.error(`${demo.name}: ${error.message}`);
      process.exitCode = 1;
    }
  }
}

main().catch((error) => {
  console.error(error.message);
  process.exitCode = 1;
});
