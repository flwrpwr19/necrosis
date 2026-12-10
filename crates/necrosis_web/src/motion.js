// Time-based spring samples match the damped oscillator used by necrosis_motion.
function sampleSpring(segment, now) {
  const elapsed = Math.max(0, now - segment.at);
  const { from, to, speed, omega, damping, duration } = segment;
  if (elapsed >= duration) return { value: to, velocity: 0, done: true };
  const time = elapsed / 1000;
  const offset = from - to;
  let position, velocity;
  if (damping < 1) {
    const rate = omega * damping;
    const frequency = omega * Math.sqrt(1 - damping * damping);
    const sin = Math.sin(frequency * time), cos = Math.cos(frequency * time);
    const decay = Math.exp(-rate * time);
    position = decay * (offset * cos + (speed + rate * offset) * sin / frequency);
    velocity = decay * (speed * cos - (rate * speed + omega * omega * offset) * sin / frequency);
  } else if (damping > 1) {
    const sum = damping + Math.sqrt(damping * damping - 1);
    const slow = -omega / sum, fast = -omega * sum;
    const weight = (slow * offset - speed) / (slow - fast);
    const major = (offset - weight) * Math.exp(slow * time);
    const minor = weight * Math.exp(fast * time);
    position = major + minor;
    velocity = slow * major + fast * minor;
  } else {
    const slope = speed + omega * offset;
    const decay = Math.exp(-omega * time);
    position = decay * (offset + slope * time);
    velocity = decay * (speed - omega * slope * time);
  }
  return { value: to + position, velocity, done: false };
}

const surfaceMotion = (() => {
  const preference = matchMedia("(prefers-reduced-motion: reduce)");
  const actor = "[data-nc-motion-spring], [data-nc-motion-keyframes]";
  const stage = "[data-nc-motion-stagger], [data-nc-motion-sequence='1']";
  const layout = "[data-nc-motion-layout]";
  const springs = new Map(), effects = new Map(), exits = new Map();
  let frame = 0;

  function select(root, selector) {
    const descendants = [...root.querySelectorAll(selector)];
    if (root.matches?.(selector)) descendants.unshift(root);
    return descendants.filter(element => !element.closest("[data-nc-motion-ghost]"));
  }

  function numeric(style, property, fallback = 0) {
    const value = parseFloat(style.getPropertyValue("--nc-motion-" + property));
    return Number.isFinite(value) ? value : fallback;
  }

  function complete(element, kind) {
    element.dispatchEvent(new CustomEvent("necrosis:motionend", { detail: { kind } }));
  }

  function tick(now) {
    frame = 0;
    for (const [element, segment] of springs) {
      const state = sampleSpring(segment, now);
      if (!state.done && element.isConnected && !preference.matches) {
        segment.renderedVelocity = state.velocity;
        element.style.translate = `${state.value}px 0px`;
      } else {
        finishSpring(element);
      }
    }
    if (springs.size) frame = requestAnimationFrame(tick);
  }

  function finishSpring(element) {
    springs.delete(element);
    element.style.removeProperty("translate");
    if (element.isConnected) complete(element, "spring");
  }

  function retarget(element, previous, now) {
    const style = getComputedStyle(element);
    const to = element.dataset.ncMotionTarget === "1" ? numeric(style, "distance", 48) : 0;
    const duration = numeric(style, "spring");
    if (!duration || preference.matches || !element.getClientRects().length) {
      finishSpring(element);
      return;
    }
    const from = previous.translate;
    const speed = springs.get(element)?.renderedVelocity ?? 0;
    if (from === to && !speed) {
      finishSpring(element);
      return;
    }
    springs.set(element, {
      from, to, speed, at: now, duration, renderedVelocity: speed,
      omega: 2 * Math.PI * numeric(style, "frequency", 3),
      damping: numeric(style, "damping", 0.55),
    });
    element.style.translate = `${from}px 0px`;
    if (!frame) frame = requestAnimationFrame(tick);
  }

  function stopEffect(element, kind) {
    const current = effects.get(element);
    current?.get(kind)?.cancel();
    current?.delete(kind);
    if (!current?.size) effects.delete(element);
  }

  function play(element, kind, frames, duration, delay = 0) {
    stopEffect(element, kind);
    if (!duration || preference.matches) {
      complete(element, kind);
      return;
    }
    const animation = element.animate(frames, { duration, delay, fill: "backwards" });
    animation.id = "necrosis-" + kind;
    if (!effects.has(element)) effects.set(element, new Map());
    effects.get(element).set(kind, animation);
    animation.onfinish = () => {
      if (effects.get(element)?.get(kind) !== animation) return;
      stopEffect(element, kind);
      complete(element, kind);
    };
  }

  preference.addEventListener("change", event => {
    if (!event.matches) return;
    if (frame) cancelAnimationFrame(frame);
    frame = 0;
    for (const element of springs.keys()) finishSpring(element);
    for (const [element, current] of effects) {
      for (const kind of current.keys()) {
        stopEffect(element, kind);
        complete(element, kind);
      }
    }
    for (const { ghost, animation } of exits.values()) {
      animation.cancel();
      ghost.remove();
    }
    exits.clear();
  });

  function children(group) {
    return [...group.children].flatMap(child => child.matches("[data-nc-branch]")
      ? children(child) : [child]);
  }

  function position(element) {
    // Offset coordinates describe the destination layout without animations.
    let x = 0, y = 0;
    for (let box = element; box; box = box.offsetParent) {
      x += box.offsetLeft;
      y += box.offsetTop;
    }
    return { x, y };
  }

  function move(element, before, duration) {
    const after = position(element);
    if (before.x === after.x && before.y === after.y) return;
    const transform = getComputedStyle(element).transform;
    const current = transform === "none" ? null : new DOMMatrixReadOnly(transform);
    const dx = before.x - after.x + (current?.m41 ?? 0);
    const dy = before.y - after.y + (current?.m42 ?? 0);
    play(element, "layout", [
      { transform: `translate(${dx}px, ${dy}px)`, easing: "ease-out" },
      { transform: "translate(0, 0)" },
    ], duration);
  }

  function removeExit(element) {
    const exit = exits.get(element);
    if (!exit) return;
    exits.delete(element);
    exit.animation.cancel();
    exit.ghost.remove();
  }

  function exit(element, rect, duration) {
    removeExit(element);
    if (!duration || preference.matches || exits.size >= 32 || !rect.width || !rect.height) {
      complete(element, "layout");
      return;
    }
    // The real subtree is already hidden. Keep a temporary inert copy for paint.
    const ghost = element.cloneNode(true);
    for (const node of [ghost, ...ghost.querySelectorAll("[id]")]) node.removeAttribute("id");
    ghost.setAttribute("data-nc-motion-ghost", "");
    ghost.setAttribute("aria-hidden", "true");
    ghost.inert = true;
    Object.assign(ghost.style, {
      position: "fixed", pointerEvents: "none", margin: "0", transform: "none", translate: "none",
      left: rect.left + "px", top: rect.top + "px", width: rect.width + "px", height: rect.height + "px",
    });
    document.body.append(ghost);
    const animation = ghost.animate([{ opacity: 1 }, { opacity: 0 }], duration);
    exits.set(element, { ghost, animation });
    animation.onfinish = () => {
      if (exits.get(element)?.animation !== animation) return;
      removeExit(element);
      complete(element, "layout");
    };
  }

  function capture(root) {
    const actors = new Map();
    for (const element of select(root, actor)) {
      const shown = element.getClientRects().length > 0;
      actors.set(element, {
        shown, target: element.dataset.ncMotionTarget,
        translate: shown ? parseFloat(getComputedStyle(element).translate) || 0 : 0,
      });
    }
    const layouts = select(root, layout).map(group => [group, new Map(
      children(group).filter(child => child.getClientRects().length)
        .map(child => [child, { ...position(child), rect: child.getBoundingClientRect() }]),
    )]);
    return { actors, layouts };
  }

  function apply({ actors, layouts }) {
    const now = performance.now();
    const schedules = new Map();
    for (const [element, before] of actors) {
      const shown = element.getClientRects().length > 0;
      const changed = before.target !== element.dataset.ncMotionTarget;
      if (changed && element.hasAttribute("data-nc-motion-spring")) retarget(element, before, now);
      if (!shown) {
        stopEffect(element, "keyframes");
      } else if ((!before.shown || changed) && element.hasAttribute("data-nc-motion-keyframes")) {
        stopEffect(element, "keyframes");
        const style = getComputedStyle(element);
        const opacity = Number(style.opacity);
        const duration = numeric(style, "keyframes");
        const group = element.parentElement?.closest(stage);
        let delay = 0;
        if (group) {
          delay = schedules.get(group) ?? 0;
          const gap = numeric(getComputedStyle(group), "stagger");
          schedules.set(group, delay + gap + (group.dataset.ncMotionSequence === "1" ? duration : 0));
        }
        const frames = element.dataset.ncMotionKeyframes.split(",").map((frame, index) => {
          const [offset, alpha, clip] = frame.split(":").map(Number);
          return {
            offset: offset / 100, opacity: opacity * alpha / 100, clipPath: `inset(0 ${clip}% 0 0)`,
            easing: index === 1 ? "cubic-bezier(0.333333, 0, 0.666667, 1)" : "linear",
          };
        });
        play(element, "keyframes", frames, duration, delay);
      }
    }
    for (const [group, before] of layouts) {
      const duration = numeric(getComputedStyle(group), "layout");
      for (const element of children(group)) {
        const old = before.get(element);
        if (!element.getClientRects().length) {
          if (old) exit(element, old.rect, duration);
        } else if (!old) {
          removeExit(element);
          play(element, "layout", [{ opacity: 0 }, { opacity: 1 }], duration);
        } else {
          move(element, old, duration);
        }
      }
    }
  }

  return { capture, apply };
})();
