import { invoke } from "@tauri-apps/api/core";

/** A supported game and where it is installed, if it is. */
export interface Game {
  id: string;
  name: string;
  engine: string;
  steam_app_id: number;
  install_dir: string | null;
}

export function loadGames(): Promise<Game[]> {
  return invoke("games");
}
