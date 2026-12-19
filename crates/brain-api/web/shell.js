"use strict";

const footerYear = document.getElementById("footer-year");
if (footerYear) footerYear.textContent = String(new Date().getFullYear());

const launch = document.getElementById("launch");
launch?.querySelector(".launch-x")?.addEventListener("click", () => launch.remove());

const navSearchInput = document.querySelector(".nav-search input");
document.addEventListener("keydown", (event) => {
  if (event.key !== "/" || event.metaKey || event.ctrlKey || event.altKey) return;
  const target = event.target;
  if (target instanceof HTMLElement && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName))) return;
  const input = navSearchInput && navSearchInput.offsetParent !== null ? navSearchInput : document.getElementById("query");
  if (!input) return;
  event.preventDefault();
  input.focus();
});

const theme = document.getElementById("theme");

function setTheme(dark) {
  document.documentElement.dataset.theme = dark ? "dark" : "light";
  const label = dark ? "Activar modo claro" : "Activar modo oscuro";
  theme.setAttribute("aria-label", label);
  theme.setAttribute("title", label);
  theme.setAttribute("aria-pressed", String(dark));
}

const preferredTheme = matchMedia("(prefers-color-scheme: dark)");
function savedTheme() {
  try {
    return localStorage.getItem("brain-theme");
  } catch {
    return null;
  }
}
const initialTheme = savedTheme();
setTheme(initialTheme === "dark" || (!initialTheme && preferredTheme.matches));
preferredTheme.addEventListener("change", ({ matches }) => {
  if (!savedTheme()) setTheme(matches);
});
theme.addEventListener("click", () => {
  const dark = document.documentElement.dataset.theme !== "dark";
  setTheme(dark);
  try {
    localStorage.setItem("brain-theme", dark ? "dark" : "light");
  } catch {
    // El tema sigue activo en la página actual.
  }
});
