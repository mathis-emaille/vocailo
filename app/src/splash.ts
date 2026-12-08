export function hideSplash() {
  const el = document.getElementById("splash");
  if (!el || el.classList.contains("hide")) return;
  requestAnimationFrame(() => {
    el.classList.add("hide");
    setTimeout(() => el.remove(), 300);
  });
}
