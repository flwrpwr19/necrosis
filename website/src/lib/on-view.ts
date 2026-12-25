export const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;

// Plays an entrance once, when the element scrolls into view. `data-armed`
// lets CSS hold the first frame until then. Without scripting, or with reduced
// motion, the element is never armed and shows its finished state.
export function onView(element: HTMLElement, play: () => void, threshold = .45) {
  if (still()) return;
  element.dataset.armed = '';
  const observer = new IntersectionObserver((entries) => {
    // A fast jump can queue "outside" and "inside" together. The last is current.
    if (!entries.at(-1)?.isIntersecting) return;
    observer.disconnect();
    delete element.dataset.armed;
    play();
  }, { threshold });
  observer.observe(element);
}
