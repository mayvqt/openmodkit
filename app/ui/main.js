const { invoke } = window.__TAURI__.core;

async function showGames() {
  const list = document.getElementById("games");
  for (const game of await invoke("games")) {
    const item = document.createElement("li");
    item.textContent = game.name;
    list.append(item);
  }
}

showGames().catch((reason) => {
  const error = document.getElementById("error");
  error.textContent = `Could not load the game list: ${reason}`;
  error.hidden = false;
});
