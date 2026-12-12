const steps = document.querySelector(".steps");
const buttons = [...steps.querySelectorAll("button")];
function selectStep(selected) {
  for (const button of buttons) {
    const active = button === selected;
    button.setAttribute("aria-pressed", String(active));
    document.getElementById(button.getAttribute("aria-controls")).hidden = !active;
  }
}

for (const button of buttons) {
  button.addEventListener("click", () => selectStep(button));
}
selectStep(buttons[0]);
steps.hidden = false;

const copy = document.querySelector("#copy");
const commands = document.querySelector("#commands");
copy.hidden = false;
let reset;
copy.addEventListener("click", async () => {
  clearTimeout(reset);
  try {
    await navigator.clipboard.writeText(commands.textContent);
    copy.textContent = "Copied";
  } catch {
    const range = document.createRange();
    range.selectNodeContents(commands);
    const selection = window.getSelection();
    selection.removeAllRanges();
    selection.addRange(range);
    copy.textContent = "Selected for manual copy";
  }
  reset = setTimeout(() => { copy.textContent = "Copy commands"; }, 2500);
});
