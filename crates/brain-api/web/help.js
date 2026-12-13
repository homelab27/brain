"use strict";

const helpIndex = document.getElementById("help-index");
if (matchMedia("(max-width: 760px)").matches) {
  helpIndex.open = false;
  helpIndex.addEventListener("click", (event) => {
    if (event.target.closest("a")) helpIndex.open = false;
  });
}

function addCopyButton(block) {
  const panel = document.createElement("div");
  panel.className = "code-panel";
  const bar = document.createElement("div");
  bar.className = "code-bar";
  const label = document.createElement("span");
  const language = block.querySelector("code")?.className.replace("language-", "");
  label.textContent = language === "bash" ? "Terminal" : (language || "Texto");
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = "Copiar";
  button.setAttribute("aria-label", "Copiar bloque de código");
  const feedback = document.createElement("span");
  feedback.className = "copy-feedback";
  feedback.setAttribute("role", "status");
  bar.append(label, feedback, button);
  block.before(panel);
  panel.append(bar, block);

  let timer;
  button.addEventListener("click", async () => {
    clearTimeout(timer);
    try {
      await navigator.clipboard.writeText(block.textContent.trimEnd());
      feedback.textContent = "Copiado";
    } catch {
      const selection = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(block);
      selection.removeAllRanges();
      selection.addRange(range);
      feedback.textContent = "Seleccionado. Usa ⌘C o Ctrl+C.";
    }
    timer = setTimeout(() => { feedback.textContent = ""; }, 3000);
  });
}

document.querySelectorAll(".help-content pre").forEach(addCopyButton);

async function loadCommandReference() {
  const filter = document.getElementById("command-filter");
  const select = document.getElementById("command-select");
  const output = document.getElementById("command-help");
  const state = document.getElementById("command-status");
  try {
    const response = await fetch("/data/help/commands");
    if (!response.ok) throw new Error();
    const commands = await response.json();
    if (!commands.length) throw new Error();

    const updateHelp = () => {
      const match = commands.find(({ command }) => command === select.value);
      output.textContent = match?.help || "";
    };
    const updateOptions = () => {
      const previous = select.value;
      const term = filter.value.trim().toLowerCase();
      const matches = commands.filter(({ command }) => command.includes(term));
      select.replaceChildren(...matches.map(({ command }) => new Option(command, command)));
      select.disabled = !matches.length;
      if (matches.some(({ command }) => command === previous)) select.value = previous;
      state.textContent = matches.length ? "" : "Sin comandos para este filtro.";
      updateHelp();
    };

    filter.disabled = false;
    filter.addEventListener("input", updateOptions);
    select.addEventListener("change", updateHelp);
    updateOptions();
  } catch {
    select.replaceChildren(new Option("Referencia no disponible"));
    state.textContent = "Puedes consultar la ayuda en la terminal con brain --help.";
  }
}

loadCommandReference();
