export function hideSplash() {
  const el = document.getElementById("splash");
  if (!el || el.classList.contains("hide")) return;
  // No frame runs while the window is minimized: the splash would show again on restore.
  if (document.hidden) {
    el.remove();
    return;
  }
  requestAnimationFrame(() => {
    el.classList.add("hide");
    setTimeout(() => el.remove(), 300);
  });
}
