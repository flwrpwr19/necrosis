const active = new Map();
const modules = new Map();
let handlerLifetime = new AbortController();

function byField(cells) {
  const fields = new Map();
  for (const [key, value] of cells) {
    const [field] = JSON.parse(key);
    if (!fields.has(field)) fields.set(field, new Map());
    fields.get(field).set(key, value);
  }
  return fields;
}

async function mount(root, saved = new Map()) {
  handlerLifetime.abort();
  handlerLifetime = new AbortController();
  const { signal } = handlerLifetime;
  const targets = new Map();
  const occurrences = new Map();
  const cells = new Map();
  const buttons = [...root.querySelectorAll("[data-nc-press]")];
  for (const button of buttons) button.removeAttribute("data-nc-ready");
  const destinations = new Map();
  const decodeInputs = encoded => encoded ? encoded.split(",").map(input => input.split(":")) : [];
  const handlers = buttons.map(button => {
    const writes = button.dataset.ncWrites.split(",");
    const fields = button.dataset.ncFields.split(",");
    const mounts = button.dataset.ncMounts.split(",");
    const inputs = new Map(decodeInputs(button.dataset.ncInputs));
    writes.forEach((id, index) => {
      if (!destinations.has(id)) {
        const occurrence = JSON.stringify([fields[index], mounts[index]]);
        const ordinal = occurrences.get(occurrence) ?? 0;
        occurrences.set(occurrence, ordinal + 1);
        const key = JSON.stringify([fields[index], mounts[index], "int", ordinal]);
        destinations.set(id, { key, occurrence, initial: inputs.get(id) });
      }
    });
    return { button, writes };
  });
  const before = byField(saved);
  const after = byField([...destinations.values()].map(cell => [cell.key, cell]));
  const previousCounts = new Map();
  for (const key of saved.keys()) {
    const occurrence = JSON.stringify(JSON.parse(key).slice(0, 2));
    previousCounts.set(occurrence, (previousCounts.get(occurrence) ?? 0) + 1);
  }
  const reset = new Set([...before.keys()].filter(field => !after.has(field)));
  const subscribe = (id, patch) => {
    if (!targets.has(id)) targets.set(id, []);
    targets.get(id).push(patch);
  };
  active.clear();
  for (const [id, { key, occurrence, initial }] of destinations) {
    const [field, , kind] = JSON.parse(key);
    const candidates = before.get(field);
    let previous;
    if (previousCounts.get(occurrence) === occurrences.get(occurrence)) {
      previous = saved.get(key);
    }
    if (previous === undefined && candidates?.size === 1 && after.get(field).size === 1) {
      const [[oldKey, value]] = candidates;
      if (JSON.parse(oldKey)[2] === kind) previous = value;
    }
    if (previous === undefined && candidates?.size) reset.add(field);
    const cell = { value: previous ?? BigInt(initial) };
    cells.set(id, cell);
    active.set(key, cell);
  }

  async function executable(bytes, encodedInputs) {
    const inputs = decodeInputs(encodedInputs).map(([id, initial]) => {
      if (!cells.has(id)) cells.set(id, { value: BigInt(initial) });
      return id;
    });
    if (!modules.has(bytes)) {
      if (modules.size >= 512) modules.clear();
      modules.set(bytes, WebAssembly.instantiate(Uint8Array.from(bytes.split(","), Number)));
    }
    const { instance } = await modules.get(bytes);
    return { inputs, run: () => instance.exports.run(...inputs.map(id => cells.get(id).value)) };
  }

  for (const output of root.querySelectorAll("[data-nc-pulse]")) {
    const id = output.dataset.ncPulse;
    if (!cells.has(id)) continue;
    const patch = () => { output.textContent = cells.get(id).value.toString(); };
    subscribe(id, patch);
    patch();
  }
  const bindings = new Map();
  const visibility = new Map();
  const pending = [];
  function prepare(encodedInputs, initialize) {
    const task = initialize();
    pending.push(task);
    for (const [id] of decodeInputs(encodedInputs)) {
      if (!bindings.has(id)) bindings.set(id, new Set());
      bindings.get(id).add(task);
    }
    return task;
  }
  for (const output of root.querySelectorAll("[data-nc-compute]")) prepare(output.dataset.ncInputs, async () => {
    const { inputs, run } = await executable(output.dataset.ncCompute, output.dataset.ncInputs);
    const labels = output.hasAttribute("data-nc-true")
      ? [decodeURIComponent(output.dataset.ncFalse), decodeURIComponent(output.dataset.ncTrue)]
      : null;
    const patch = () => {
      const value = run();
      output.textContent = labels ? labels[value === 0n ? 0 : 1] : value.toString();
    };
    for (const id of inputs) subscribe(id, patch);
    patch();
  });
  async function textExpression(expression) {
    if (typeof expression === "string") return { inputs: [], render: () => expression };
    const [kind, ...args] = expression;
    if (kind === 2) {
      const parts = await Promise.all(args.map(textExpression));
      return {
        inputs: parts.flatMap(part => part.inputs),
        render: () => parts.map(part => part.render()).join(""),
      };
    }
    const [bytes, encodedInputs, thenText, elseText] = args;
    const { inputs, run } = await executable(bytes, encodedInputs);
    if (kind === 3) {
      const [yes, no] = await Promise.all([textExpression(thenText), textExpression(elseText)]);
      return {
        inputs: [...inputs, ...yes.inputs, ...no.inputs],
        render: () => (run() === 0n ? no : yes).render(),
      };
    }
    return { inputs, render: () => kind === 1 ? String(run() !== 0n) : run().toString() };
  }
  function textInputs(expression) {
    if (typeof expression === "string") return "";
    const [kind, ...parts] = expression;
    if (kind === 2) return parts.map(textInputs).filter(Boolean).join(",");
    const [, inputs, yes, no] = parts;
    if (kind === 3) return [inputs, textInputs(yes), textInputs(no)].filter(Boolean).join(",");
    return inputs;
  }
  for (const output of root.querySelectorAll("[data-nc-format]")) {
    const expression = JSON.parse(output.dataset.ncFormat);
    prepare(textInputs(expression), async () => {
      const { inputs, render } = await textExpression(expression);
      const patch = () => { output.textContent = render(); };
      for (const id of new Set(inputs)) subscribe(id, patch);
      patch();
    });
  }
  for (const element of root.querySelectorAll("[data-nc-disabled]")) {
    visibility.set(element, prepare(element.dataset.ncDisabledInputs, async () => {
      const { inputs, run } = await executable(element.dataset.ncDisabled, element.dataset.ncDisabledInputs);
      const patch = () => { element.disabled = run() !== 0n; };
      for (const id of inputs) subscribe(id, patch);
      patch();
    }));
  }
  for (const branch of root.querySelectorAll("[data-nc-when]")) {
    visibility.set(branch, prepare(branch.dataset.ncInputs, async () => {
      const { inputs, run } = await executable(branch.dataset.ncWhen, branch.dataset.ncInputs);
      const patch = () => {
        const visible = run() !== 0n;
        if (branch.hidden === !visible) return;
        branch.hidden = !visible;
        branch.style.display = visible ? (branch.localName === "li" ? "list-item" : "contents") : "none";
      };
      for (const id of inputs) subscribe(id, patch);
      patch();
    }));
  }
  for (const element of root.querySelectorAll("[data-nc-styles]")) {
    element.dataset.ncStyles.split(";").forEach((record, index) => {
      const [bytes, encodedInputs] = record.split("|");
      prepare(encodedInputs, async () => {
        const { inputs, run } = await executable(bytes, encodedInputs);
        const patch = () => { element.toggleAttribute(`data-nc-style-${index}`, run() !== 0n); };
        for (const id of inputs) subscribe(id, patch);
        patch();
      });
    });
  }
  for (const element of root.querySelectorAll("[data-nc-motion-compute]")) prepare(element.dataset.ncMotionInputs, async () => {
    const { inputs, run } = await executable(element.dataset.ncMotionCompute, element.dataset.ncMotionInputs);
    const patch = () => { element.dataset.ncMotionTarget = run() === 0n ? "0" : "1"; };
    for (const id of inputs) subscribe(id, patch);
    patch();
  });
  const mounted = handlers.map(async ({ button, writes }) => {
    const dependencies = new Set(writes.flatMap(id => [...(bindings.get(id) ?? [])]));
    for (let element = button; element && element !== root; element = element.parentElement) {
      if (visibility.has(element)) dependencies.add(visibility.get(element));
    }
    const [handler] = await Promise.all([
      executable(button.dataset.ncPress, button.dataset.ncInputs), ...dependencies,
    ]);
    const { run } = handler;
    button.addEventListener("necrosis:press", () => {
      if (button.disabled) return;
      if (button.closest("[data-nc-branch]") && button.getClientRects().length === 0) return;
      const result = run();
      const values = writes.length === 1 ? [result] : result;
      const patches = new Set();
      writes.forEach((id, index) => {
        const cell = cells.get(id);
        if (cell.value === values[index]) return;
        cell.value = values[index];
        for (const patch of targets.get(id) ?? []) patches.add(patch);
      });
      if (!patches.size) return;
      const before = surfaceMotion.capture(root);
      for (const patch of patches) patch();
      surfaceMotion.apply(before);
    }, { signal });
    button.addEventListener("click", () => button.dispatchEvent(new CustomEvent("necrosis:press")), { signal });
    button.dataset.ncReady = "";
  });
  await Promise.all([...pending, ...mounted]);
  return reset;
}

window.necrosisIslands = {
  mount,
  snapshot: () => new Map([...active].map(([key, cell]) => [key, cell.value])),
};
await mount(document);
