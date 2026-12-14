"use strict";

document.getElementById("footer-year").textContent = String(new Date().getFullYear());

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
