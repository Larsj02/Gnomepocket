// Shows the state of the app and sends changes back.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let state = null;
let sliding = 0; // until then the slider belongs to the user

// The colors of the case, as in Core.lua of the addon. The player chooses in the game.
const COLORS = [["#e0142a", "#fff"], ["#5b35d5", "#fff"], ["#00a9b8", "#101114"], ["#8fcf2b", "#101114"], ["#d5e2ea", "#101114"]];

// Headline, line below and at most one button. The most urgent first.
function headline(s) {
  if (s.why === "disk") return ["Saving didn't work.", "Your game can't save. Is the disk full?"];
  switch (s.status) {
    case "no_wow": return ["Where is WoW?", "World of Warcraft wasn't found.", "Choose folder", chooseWow];
    case "preparing": return ["One moment.", "The files for the game are being made. That happens only once."];
    case "problem": return ["That didn't work.", s.problem, "Try again", () => run("connect")];
    case "addon_missing": return ["The addon is missing.", "Someone removed it from the game.", "Install again", () => run("connect")];
    case "no_version": return ["Which WoW?", "Turn on at least one version below."];
    case "no_game": return ["Start WoW.", "Then type /pocket there."];
    case "minimized": return ["WoW is minimized.", "Bring it back to play."];
    case "restart": return ["Restart WoW once.", "The game only finds new files when it starts."];
    case "reload": return ["Type /reload in WoW.", "Addon and app have different versions."];
    case "connected": return s.playing ? [s.playing, "You are playing in WoW."] : ["Ready.", "Choose a game in the window in WoW."];
    default: return ["Ready.", "Type /pocket in WoW. Is the window open already? Then something covers the top left corner of the game."];
  }
}

function places(all) {
  const text = JSON.stringify(all);
  if ($("places").dataset.shown === text) return false;
  $("places").dataset.shown = text;
  $("places").replaceChildren(...all.map((place) => {
    const row = document.createElement("li"), name = document.createElement("span"), remove = document.createElement("button");
    name.textContent = `\u200e${place}\u200e`; // cut at the front, the end says more
    name.title = place;
    remove.innerHTML = '<svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10"/></svg>';
    remove.setAttribute("aria-label", `Remove ${place} from the list`);
    remove.title = "Remove from the list. The files stay.";
    remove.onclick = () => run("remove_place", { place });
    row.append(name, remove);
    return row;
  }));
  return true;
}

// One switch for each version of WoW
function versions(all) {
  const text = JSON.stringify(all);
  if ($("wow").dataset.shown === text) return;
  $("wow").dataset.shown = text;
  const row = (version) => {
    const label = document.createElement("label"), name = document.createElement("span"), on = document.createElement("input");
    name.textContent = version.name;
    label.title = version.folder;
    Object.assign(on, { type: "checkbox", checked: version.on });
    on.setAttribute("role", "switch");
    on.onchange = async () => {
      on.disabled = true;
      delete $("wow").dataset.shown; // draw it again, whatever comes out
      await run("version", { folder: version.folder, on: on.checked });
    };
    label.append(name, on);
    if (!version.problem) return [label];
    const note = document.createElement("p");
    note.className = "bad";
    note.textContent = version.problem;
    return [label, note];
  };
  $("wow").hidden = !all.length;
  $("versions").replaceChildren(...all.filter((version) => !version.test).flatMap(row));
  $("test-versions").replaceChildren(...all.filter((version) => version.test).flatMap(row));
  $("tests").hidden = !all.some((version) => version.test);
}

async function count(all) {
  if (!all.length) return ($("games-note").textContent = "Delve is included. Add the folder with your own.");
  const games = await invoke("count");
  $("games-note").textContent = games === 0 ? "No games in there. They are files that end with .nds, .gb, .gbc, .gba, .gg, .sms, .nes, .md, .gen or .pce." : games === 1 ? "1 game" : `${games} games`;
}

function problem(text) {
  $("problem").textContent = text || "";
  $("problem").hidden = !text;
}

async function run(command, data) {
  problem("");
  try {
    await invoke(command, data);
  } catch (error) {
    problem(String(error));
  }
  await refresh();
}

const addFolder = () => run("add_folder");
const chooseWow = () => run("choose_wow");

async function refresh() {
  state = await invoke("view");
  const [title, text, label, act] = headline(state);
  const [color, on] = COLORS[state.color - 1] || COLORS[0];
  document.documentElement.style.setProperty("--c", color);
  document.documentElement.style.setProperty("--on", on);
  $("headline").textContent = title;
  $("subline").textContent = text;
  $("action").hidden = !label;
  $("action").textContent = label || "";
  $("action").onclick = act;
  if (places(state.places)) count(state.places);
  versions(state.versions);
  if (Date.now() > sliding) $("volume").value = state.volume;
  $("volume").style.setProperty("--part", `${$("volume").value}%`);
  $("sound-note").hidden = !state.silent;
  $("tray").checked = state.tray;
  $("autostart").checked = state.autostart;
  $("updates").checked = state.updates;
  $("newer").hidden = !state.newer;
  $("newer-title").textContent = `Version ${state.newer} is ready`;
  $("version").textContent = `Version ${state.version}`;
  if (!state.accepted && !$("notice").open) $("notice").showModal();
}

$("add").onclick = addFolder;
$("find").onclick = chooseWow;
$("volume").oninput = () => {
  sliding = Date.now() + 1000;
  run("volume", { percent: Number($("volume").value) });
};
$("tray").onchange = () => run("tray", { on: $("tray").checked });
$("autostart").onchange = () => run("autostart", { on: $("autostart").checked });
$("updates").onchange = () => run("updates", { on: $("updates").checked });
$("update").onclick = async () => {
  $("update").disabled = true;
  await run("update");
  $("update").disabled = false;
};
$("saves").onclick = () => run("open_saves");
$("about").onclick = () => $("notice").showModal();
$("accept").onclick = async () => {
  $("notice").close();
  if (!state.accepted) await run("accept");
};
$("notice").addEventListener("cancel", (event) => {
  if (!state.accepted) event.preventDefault();
});
$("minimize").onclick = () => invoke("minimize");
$("close").onclick = () => invoke("close");
window.addEventListener("focus", () => state && count(state.places));
window.addEventListener("contextmenu", (event) => event.preventDefault());
listen("changed", refresh);
refresh();
